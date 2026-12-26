//! Looking after the bots: pausing, hiding and retiring them, holding a mission, and changing
//! several at once.

use std::sync::Arc;

use anarchy_store::{
    Agent, AgentId, Autonomy, FlowRunId, ItemId, NextCard, PausedTurns, PersonId, ProjectId, Tools,
};
use serde::{Deserialize, Serialize};

use crate::{
    Core, CoreError, Event, Inner,
    adjusting::{Of, Setting},
    log, now,
};

/// Who could keep the routines of a bot that is retired.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Heir {
    pub agent_id: AgentId,
    /// What the one retired may do and this one may not, which it does not inherit.
    pub lacks: Vec<&'static str>,
}

/// What retiring a bot would take along.
#[derive(Debug, Serialize)]
pub struct Retiring {
    pub routines: u32,
    pub heirs: Vec<Heir>,
}

/// One thing to change of one bot, only while it still is as `from` says, so that undoing never
/// writes over what somebody else changed since.
#[derive(Debug, Deserialize)]
#[serde(
    tag = "what",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Change {
    Autonomy {
        agent_id: AgentId,
        from: Autonomy,
        to: Autonomy,
    },
    /// The hour of a routine of the bot.
    Time {
        agent_id: AgentId,
        routine_id: String,
        from: String,
        to: String,
    },
}

impl Change {
    pub fn agent_id_mut(&mut self) -> &mut AgentId {
        match self {
            Self::Autonomy { agent_id, .. } | Self::Time { agent_id, .. } => agent_id,
        }
    }

    fn loosens(&self) -> bool {
        matches!(self, Self::Autonomy { from, to, .. } if to > from)
    }
}

impl Core {
    /// Holds bots back until `until`, or lets them go on without one. What one was doing stops
    /// as when the person says so, and goes on from there after.
    ///
    /// # Errors
    ///
    /// Fails when one of them is not there, or the hour is past.
    pub async fn pause(&self, agents: Vec<AgentId>, until: Option<i64>) -> Result<(), CoreError> {
        if until.is_some_and(|until| until <= now()) {
            return Err(CoreError::Invalid("that hour is past"));
        }
        let held = self.inner.store.pause(agents, until).await?;
        self.inner.carry_out(held).await;
        self.inner.rescheduled.notify_one();
        Ok(())
    }

    /// Holds a mission where it is, or lets it go on.
    ///
    /// # Errors
    ///
    /// Fails when it is not going on.
    pub async fn pause_run(&self, run: FlowRunId, paused: bool) -> Result<(), CoreError> {
        let held = self.inner.store.pause_run(run, paused, now()).await?;
        self.inner.carry_out(held).await;
        Ok(())
    }

    /// Takes bots out of the lists of a person, or puts them back.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn hide(
        &self,
        person: PersonId,
        agents: Vec<AgentId>,
        hidden: bool,
    ) -> Result<(), CoreError> {
        let _arranging = self.inner.arranging.lock().await;
        let store = &self.inner.store;
        store.hide(person.clone(), agents, hidden).await?;
        self.tell_arranged(person, true).await
    }

    /// What `person` is shown of retiring a bot: their routines, and the bots they use.
    ///
    /// # Errors
    ///
    /// Fails when there is no such bot.
    pub async fn retiring(&self, person: PersonId, id: AgentId) -> Result<Retiring, CoreError> {
        let inner = &self.inner;
        let agent = inner.store.agent(id.clone()).await?;
        let (agents, routines) = tokio::try_join!(
            inner.team_of(Some(person.clone())),
            inner.store.routines_kept(id.clone(), person)
        )?;
        let heirs = agents
            .iter()
            .filter(|one| !one.removed && one.id != id)
            .map(|one| Heir {
                agent_id: one.id.clone(),
                lacks: lacks(&agent, one),
            })
            .collect();
        Ok(Retiring { routines, heirs })
    }

    /// Retires a bot. Its conversations stay, and `heir` keeps its routines; without one they
    /// are turned off.
    ///
    /// # Errors
    ///
    /// Fails when it is the main assistant of someone, or one of the two is not at work.
    pub async fn retire(&self, id: AgentId, heir: Option<AgentId>) -> Result<(), CoreError> {
        let inner = &self.inner;
        if inner.is_main(&id).await? {
            return Err(CoreError::Invalid("the main assistant cannot be retired"));
        }
        if heir.as_ref() == Some(&id) {
            return Err(CoreError::Invalid("another one has to keep them"));
        }
        let retired = inner.store.retire(id.clone(), heir, now()).await?;
        inner.hang_up(|_, agent_id| *agent_id == id).await;
        for turn in retired.removal.running {
            inner.signals(turn).await.stop.cancel();
        }
        inner.turns_ended();
        for conversation_id in &retired.missions {
            inner.after_step(conversation_id).await;
        }
        for conversation_id in retired.removal.left_line.iter().chain(&retired.missions) {
            inner.tell_activities(conversation_id, None).await;
        }
        for event in [Event::Routines, Event::Automations, Event::Flows] {
            inner.tell(event);
        }
        inner.wake.notify_one();
        inner.tell(Event::Workspace);
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when it is not retired.
    pub async fn unretire(&self, id: AgentId) -> Result<(), CoreError> {
        self.inner.store.unretire(id).await?;
        self.inner.tell(Event::Workspace);
        Ok(())
    }

    /// Changes several bots, each only while it is as the change found it, and returns the ones
    /// left as they were. What gives a bot more is asked bot by bot.
    ///
    /// # Errors
    ///
    /// Fails when more than one change comes with one that loosens, or a bot is not there.
    pub async fn change_bots(
        &self,
        person: PersonId,
        project: ProjectId,
        changes: Vec<Change>,
    ) -> Result<Vec<AgentId>, CoreError> {
        if changes.len() > 1 && changes.iter().any(Change::loosens) {
            return Err(CoreError::Invalid("giving a bot more is asked one by one"));
        }
        let inner = &self.inner;
        let mut left = Vec::new();
        for change in changes {
            match change {
                Change::Autonomy { agent_id, from, to } => {
                    let agent = inner.store.agent(agent_id.clone()).await?;
                    if agent.removed || agent.profile.autonomy != from {
                        left.push(agent_id);
                        continue;
                    }
                    let mut profile = agent.profile;
                    profile.autonomy = to;
                    self.update_agent(agent_id, profile).await?;
                }
                Change::Time {
                    agent_id,
                    routine_id,
                    from,
                    to,
                } => {
                    let of = Of {
                        person: person.clone(),
                        project: project.clone(),
                        browser: None,
                    };
                    let target = Some(routine_id.as_str());
                    let its_own = inner
                        .routine_of(&of, target)
                        .await?
                        .is_some_and(|routine| routine.plan.agent_id == agent_id);
                    let found = inner.current(Setting::RoutineTime, &of, target).await?;
                    if !its_own || found.value != from {
                        left.push(agent_id);
                        continue;
                    }
                    inner
                        .set(Setting::RoutineTime, &of, target, &to, None)
                        .await?;
                }
            }
        }
        Ok(left)
    }
}

impl Core {
    /// Has these cards of the board begin one after the other, the first now, and stops at the
    /// first that does not end well. None empties the line.
    ///
    /// # Errors
    ///
    /// Fails when one of them is not a task given to a bot.
    pub async fn line_up(
        &self,
        person: PersonId,
        project: ProjectId,
        items: Vec<ItemId>,
    ) -> Result<(), CoreError> {
        self.inner.store.line_up(person, project, items).await?;
        self.inner.advance_line().await;
        self.inner.items_changed();
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn board_line(&self, person: PersonId) -> Result<Vec<ItemId>, CoreError> {
        Ok(self.inner.store.board_line(person).await?)
    }
}

impl Inner {
    /// Begins the next card of each line whose turn has come, and the parts that may.
    pub(crate) async fn advance_line(self: &Arc<Self>) {
        match self.store.next_cards().await {
            Ok(cards) => {
                for card in cards {
                    let (person, project) = (card.person.clone(), card.project.clone());
                    // What cannot begin stops the line, as what does not end well does.
                    if !self.begin_card(card).await
                        && let Err(error) = self.store.line_up(person, project, Vec::new()).await
                    {
                        log("could not empty the line of the board", &error);
                    }
                }
            }
            Err(error) => log("could not read the line of the board", &error),
        }
        self.advance_parts().await;
    }

    /// Begins the parts of the tasks under way that wait for nothing.
    pub(crate) async fn advance_parts(self: &Arc<Self>) {
        let parts = match self.store.ready_parts().await {
            Ok(parts) => parts,
            Err(error) => return log("could not read the parts to begin", &error),
        };
        for part in parts {
            let item = part.item.clone();
            // One that cannot begin is left undone, not tried again on its own.
            if !self.begin_card(part).await
                && let Err(error) = self.store.leave_part(item, now()).await
            {
                log("could not leave the part undone", &error);
            }
        }
    }

    async fn begin_card(self: &Arc<Self>, card: NextCard) -> bool {
        let core = self.as_core();
        let started = core.begin_item(card.project, card.person, card.item).await;
        if let Err(error) = &started {
            log("could not begin the next task", error);
        }
        started.is_ok()
    }

    /// Stops what a pause or a held mission found running, and tells what changed.
    pub(crate) async fn carry_out(self: &Arc<Self>, held: PausedTurns) {
        for turn in held.running {
            self.signals(turn).await.stop.cancel();
        }
        // Not listened to any more, its turn ends as when nobody answered in time: the request
        // stays, and answering it later takes the work up again.
        for id in held.asking {
            self.listeners().remove(&id);
        }
        self.turns_ended();
        for conversation_id in held.conversations {
            self.tell_activities(&conversation_id, None).await;
        }
        self.wake.notify_one();
        self.tell(Event::Workspace);
    }

    /// Lets go on what waited for the end of a pause.
    pub(crate) async fn end_pauses(&self) {
        match self.store.end_pauses(now()).await {
            Ok(false) => {}
            Ok(true) => {
                // Its routines count again.
                self.rescheduled.notify_one();
                self.tell(Event::Workspace);
            }
            Err(error) => log("could not end a pause", &error),
        }
    }

    pub(crate) async fn is_main(&self, id: &AgentId) -> Result<bool, CoreError> {
        let modes = self.store.modes().await?;
        Ok(modes
            .iter()
            .any(|mode| mode.assistant_id.as_ref() == Some(id)))
    }
}

/// What `one` may do that `other` may not.
fn lacks(one: &Agent, other: &Agent) -> Vec<&'static str> {
    let (mine, theirs) = (&one.profile, &other.profile);
    let may = |tools: &Tools| {
        [
            ("files", tools.files),
            ("commands", tools.commands),
            ("web", tools.web),
            ("browser", tools.browser),
            ("calendar", tools.calendar),
            ("mail", tools.mail),
        ]
    };
    let mut lacks: Vec<_> = may(&mine.tools)
        .into_iter()
        .zip(may(&theirs.tools))
        .filter_map(|((name, has), (_, too))| (has && !too).then_some(name))
        .collect();
    let connectors = &mine.tools.connectors;
    if connectors
        .iter()
        .any(|one| !theirs.tools.connectors.contains(one))
    {
        lacks.push("connectors");
    }
    if mine.autonomy > theirs.autonomy {
        lacks.push("alone");
    }
    lacks
}
