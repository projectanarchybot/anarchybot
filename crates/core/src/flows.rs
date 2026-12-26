//! Flows of work: who does what, and which way it goes. The database decides what comes next, in
//! the transaction that ends each turn; here the requests of the person come in and the news go
//! out.

pub(crate) mod each;
pub(crate) mod form;
pub(crate) mod tools;

use std::sync::{Arc, atomic::Ordering};

use anarchy_store::{
    Agent, AgentId, ApprovalId, Asked, Askers, Batch, BatchState, ConversationId, Flow, FlowId,
    FlowRun, FlowRunId, FlowStep, FlowVersion, Late, MOST_AT_ONCE, May, Mend, Message, Named,
    OnFail, Overdue, PathStep, PersonId, ProjectId, Sight, Starting, Stopping, Way, chooses,
    leading_to, next_in_line,
};

use crate::{
    Core, CoreError, Event, Inner, LONGEST_TASK, Request, accepted, log, named,
    notices::{FlowNews, Happened},
    now,
    prompt::one_line,
    title,
};

const MOST_STEPS: usize = 12;
const MOST_WAYS: usize = 3;
const LONGEST_IF: usize = 120;
/// Times a step may send back, at most.
const MOST_BACK: u32 = 5;
/// Times a step that failed is tried again by itself, at most.
const MOST_RETRIES: u32 = 2;
/// For how long a list that ended is still shown: a day.
const LISTS_KEPT_SHOWN: i64 = 24 * 60 * 60 * 1000;
/// The longest a step may be given: a week.
const LONGEST_DEADLINE: u32 = 7 * 24 * 60;

impl Core {
    /// The flows of a project, by name.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn flows(&self, project_id: ProjectId) -> Result<Vec<Flow>, CoreError> {
        Ok(self.inner.store.flows(project_id).await?)
    }

    /// The flows of a project that `person` is shown: a flow says what its bots are asked, and
    /// who does not use one of them is not shown it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn flows_shown(
        &self,
        project_id: ProjectId,
        person: &PersonId,
    ) -> Result<Vec<Flow>, CoreError> {
        let mut flows = self.flows(project_id).await?;
        let unused = self.bot_limits(person).await?.unused;
        flows.retain(|flow| {
            !flow
                .steps
                .iter()
                .any(|step| step.agent_id.as_ref().is_some_and(|id| unused.contains(id)))
        });
        Ok(flows)
    }

    /// The runs the conversations of a project show.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn flow_runs(
        &self,
        project_id: ProjectId,
        sight: Sight,
    ) -> Result<Vec<FlowRun>, CoreError> {
        Ok(self.inner.store.flow_runs(project_id, sight).await?)
    }

    /// The lists a person is doing with a flow of the project, and those that ended today.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn flow_batches(
        &self,
        project_id: ProjectId,
        person: PersonId,
    ) -> Result<Vec<Batch>, CoreError> {
        let since = now().saturating_sub(LISTS_KEPT_SHOWN);
        Ok(self.inner.store.batches(project_id, person, since).await?)
    }

    /// The versions of a flow, the latest first, as `person` sees them.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn flow_versions(
        &self,
        id: FlowId,
        person: PersonId,
    ) -> Result<Vec<FlowVersion>, CoreError> {
        Ok(self.inner.store.flow_versions(id, person).await?)
    }

    /// Saves again what a version of a flow held, which makes a new one.
    ///
    /// # Errors
    ///
    /// Fails when there is no such version, or a bot of it is gone or not the person's to use.
    pub async fn restore_flow(
        &self,
        project_id: ProjectId,
        id: FlowId,
        number: u32,
        by: PersonId,
    ) -> Result<(), CoreError> {
        let store = &self.inner.store;
        let versions = store.flow_versions(id.clone(), by.clone()).await?;
        let plan = versions
            .into_iter()
            .find(|version| version.number == number)
            .ok_or(CoreError::Invalid("there is no such version"))?
            .plan;
        let bots = plan.steps.iter().filter_map(|step| step.agent_id.clone());
        let may = store
            .may(by.clone(), bots.map(Named::Agent).collect())
            .await?;
        if may.contains(&May::Nothing) {
            return Err(CoreError::Invalid("choose an agent for each step"));
        }
        self.save_flow(project_id, id, &plan.name, plan.steps, plan.on_fail, by)
            .await
    }

    /// Creates a flow in a project, or changes it.
    ///
    /// # Errors
    ///
    /// Fails when the name, a step or the path is not valid, or there is no such agent.
    pub async fn save_flow(
        &self,
        project_id: ProjectId,
        id: FlowId,
        name: &str,
        steps: impl IntoIterator<Item = impl Into<PathStep>>,
        on_fail: OnFail,
        by: PersonId,
    ) -> Result<(), CoreError> {
        if on_fail.retries > MOST_RETRIES {
            return Err(CoreError::Invalid("a step is tried again at most 2 times"));
        }
        let mut steps: Vec<PathStep> = steps.into_iter().map(Into::into).collect();
        let name = named(name)?;
        self.inner.check_path(&mut steps).await?;
        // Whoever saves it accepts it, if a bot proposed it.
        let flow = Flow {
            id,
            project_id,
            name,
            steps,
            on_fail,
            proposed: false,
            paused: false,
        };
        self.inner.store.put_flow(flow, by, now()).await?;
        self.inner.tell(Event::Flows);
        Ok(())
    }

    /// Accepts a flow a bot proposed, which may then run.
    ///
    /// # Errors
    ///
    /// Fails when there is no such flow.
    pub async fn accept_flow(&self, id: FlowId, by: PersonId) -> Result<(), CoreError> {
        self.inner.store.accept_flow(id, by, now()).await?;
        self.inner.tell(Event::Flows);
        Ok(())
    }

    /// Has a flow wait, so that nothing begins it by itself, or go on.
    ///
    /// # Errors
    ///
    /// Fails when there is no such flow.
    pub async fn pause_flow(&self, id: FlowId, paused: bool) -> Result<(), CoreError> {
        self.inner.store.pause_flow(id, paused).await?;
        self.inner.tell(Event::Flows);
        // The routines that run it say so.
        self.inner.tell(Event::Routines);
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_flow(&self, id: FlowId, by: PersonId) -> Result<(), CoreError> {
        self.inner.store.remove_flow(id, by).await?;
        self.inner.tell(Event::Flows);
        self.inner.tell(Event::Routines);
        Ok(())
    }

    /// Keeps what the person adds to the step of a flow before letting it go on.
    ///
    /// # Errors
    ///
    /// Fails when it is too long, or cannot be saved.
    pub async fn add_to_step(&self, id: ApprovalId, added: &str) -> Result<(), CoreError> {
        let added = added.trim();
        if added.len() > LONGEST_TASK {
            return Err(CoreError::Invalid("the message is too long"));
        }
        if !added.is_empty() {
            self.inner.store.add_to_step(id, added.to_owned()).await?;
        }
        Ok(())
    }

    /// Keeps the way the person chooses with the answer to a step of theirs, or to which way a
    /// bot did not say.
    ///
    /// # Errors
    ///
    /// Fails when the step does not lead there.
    pub async fn choose_way(&self, id: ApprovalId, to: u32) -> Result<(), CoreError> {
        Ok(self.inner.store.choose_way(id, to).await?)
    }

    /// Runs a flow with what the person asks, in the conversation of that id, made when there is
    /// none.
    ///
    /// # Errors
    ///
    /// Fails when the request is not valid, or the flow, the conversation or an agent is gone.
    pub async fn run_flow(
        &self,
        flow_id: FlowId,
        conversation_id: ConversationId,
        request: Request,
    ) -> Result<(), CoreError> {
        let message = accepted(request)?;
        let inner = &self.inner;
        let starting = Starting {
            run_id: FlowRunId::random(),
            flow_id,
            conversation_id: conversation_id.clone(),
            title: title(&message.text),
            message,
        };
        inner.store.start_flow(starting).await?;
        inner.after_step(&conversation_id).await;
        inner.follow_up(&conversation_id).await;
        Ok(())
    }

    /// Ends a run where it is, stopping whoever is on its step. Stopping one that already ended
    /// is harmless.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn stop_flow(&self, id: FlowRunId) -> Result<(), CoreError> {
        let stopping = self.inner.store.stop_flow(id, now()).await?;
        self.inner.runs_moved(stopping).await;
        Ok(())
    }

    /// Mends a step that failed or is late, as the person says.
    ///
    /// # Errors
    ///
    /// Fails when the step is neither, or the bot is not the person's to use.
    pub async fn mend_step(
        &self,
        id: FlowRunId,
        step: u32,
        mend: Mend,
        by: PersonId,
    ) -> Result<(), CoreError> {
        let stopping = self
            .inner
            .store
            .mend_step(id, step, mend, by, now())
            .await?;
        self.inner.runs_moved(stopping).await;
        Ok(())
    }
}

impl Inner {
    /// The steps of an automation, as they are kept.
    pub(crate) async fn check_steps(&self, steps: &mut [FlowStep]) -> Result<(), CoreError> {
        checked_steps(steps)?;
        let agents = self.store.agents().await?;
        for step in steps {
            check_bot(&agents, &step.agent_id)?;
        }
        Ok(())
    }

    /// The steps of a flow and the ways between them, as they are kept.
    pub(crate) async fn check_path(&self, steps: &mut [PathStep]) -> Result<(), CoreError> {
        counted(steps.len())?;
        if steps.first().is_some_and(|step| step.agent_id.is_none()) {
            return Err(CoreError::Invalid("the first step is done by a bot"));
        }
        let agents = self.store.agents().await?;
        for step in &mut *steps {
            checked_task(&mut step.task)?;
            match &step.agent_id {
                Some(agent_id) => check_bot(&agents, agent_id)?,
                // Doing it is the person's yes.
                None => step.wait = false,
            }
            step.title = match step.title.as_deref().map(str::trim) {
                Some("") | None => None,
                Some(title) => Some(named(title)?),
            };
        }
        lay_out(steps)
    }

    /// Tells what a step brought along: who joined the conversation, and what a flow now asks
    /// before going on.
    pub(crate) async fn after_step(&self, conversation_id: &ConversationId) {
        match self.store.conversation(conversation_id.clone()).await {
            Ok(conversation) => self.tell(Event::Team {
                conversation_id: conversation.id,
                agent_ids: conversation.agent_ids,
            }),
            Err(error) => log("could not read who is in the conversation", &error),
        }
        self.tell_step_requests().await;
        self.tell_list_news().await;
    }

    /// Stops what a run or a list no longer wants, puts what it now wants in line and tells.
    pub(crate) async fn runs_moved(&self, stopping: Stopping) {
        for asked in stopping.cancelled {
            self.tell_approval(asked).await;
        }
        for (turn, conversation_id, agent_id) in stopping.running {
            self.signals(turn).await.stop.cancel();
            self.withdraw(Askers::Agent(conversation_id, agent_id))
                .await;
        }
        self.turns_ended();
        self.wake.notify_one();
        self.tell_step_requests().await;
        self.tell_list_news().await;
        self.tell(Event::Workspace);
    }

    async fn tell_list_news(&self) {
        let news = match self.store.take_batch_news().await {
            Ok(news) => news,
            Err(error) => return log("could not read how the lists stand", &error),
        };
        for one in news {
            self.notices.happened(Happened::Flow {
                news: if one.state == BatchState::Shown {
                    FlowNews::FirstReady
                } else {
                    FlowNews::ListDone
                },
                name: one.name,
                about: format!("{}/{}", one.done, one.total),
                conversation_id: one.conversation_id,
                person: one.person,
            });
        }
    }

    /// Does what each step past its deadline asks for.
    pub(crate) async fn overdue(self: &Arc<Self>) {
        let late = match self.store.take_overdue(now()).await {
            Ok(late) => late,
            Err(error) => return log("could not read which steps are late", &error),
        };
        if late.is_empty() {
            return;
        }
        for Overdue {
            then,
            conversation_id,
            agent_id,
            person,
            flow,
            step,
            turn,
        } in late
        {
            match (then, turn) {
                (Late::Remind, Some(turn)) => {
                    let signals = self.signals(turn).await;
                    signals.late.store(true, Ordering::Release);
                    signals.said.notify_one();
                }
                // One still in line is told when it begins.
                (Late::Remind, None) => {}
                (Late::Hand, turn) => {
                    if let Some(turn) = turn {
                        self.signals(turn).await.stop.cancel();
                        self.withdraw(Askers::Agent(conversation_id.clone(), agent_id))
                            .await;
                    }
                    self.after_step(&conversation_id).await;
                }
                (Late::Tell, _) => self.notices.happened(Happened::Flow {
                    news: FlowNews::StepLate,
                    name: flow,
                    about: step,
                    conversation_id: Some(conversation_id),
                    person,
                }),
            }
        }
        self.wake.notify_one();
        self.tell(Event::Workspace);
    }

    async fn tell_step_requests(&self) {
        match self.store.take_step_requests().await {
            Ok(requests) => {
                for asked in requests {
                    self.tell_step_request(asked).await;
                }
            }
            Err(error) => log("could not read what a flow asks", &error),
        }
    }

    /// A request to go on comes on a message of its own, which no turn announced.
    async fn tell_step_request(&self, asked: Asked) {
        self.tell(Event::Message {
            conversation_id: asked.conversation_id.clone(),
            message: Box::new(Message {
                approval: Some(asked.approval.clone()),
                ..Message::plain(
                    asked.message_id.clone(),
                    Some(asked.agent_id.clone()),
                    asked.at,
                    String::new(),
                )
            }),
        });
        self.tell_approval(asked).await;
    }
}

/// Everything of the steps but their bots, which may not be there yet.
pub(crate) fn checked_steps(steps: &mut [FlowStep]) -> Result<(), CoreError> {
    counted(steps.len())?;
    steps
        .iter_mut()
        .try_for_each(|step| checked_task(&mut step.task))
}

fn counted(steps: usize) -> Result<(), CoreError> {
    if !(1..=MOST_STEPS).contains(&steps) {
        return Err(CoreError::Invalid("there are 1 to 12 steps"));
    }
    Ok(())
}

fn checked_task(task: &mut String) -> Result<(), CoreError> {
    *task = task.trim().to_owned();
    if task.is_empty() || task.len() > LONGEST_TASK {
        return Err(CoreError::Invalid("say what each step does"));
    }
    Ok(())
}

fn check_bot(agents: &[Agent], id: &AgentId) -> Result<(), CoreError> {
    if !agents.iter().any(|agent| agent.id == *id && !agent.removed) {
        return Err(CoreError::Invalid("choose an agent for each step"));
    }
    Ok(())
}

/// Checks the ways of each step. One only leads to a later step, so there is no going round; and
/// every step is on some way from the first. Ways that say when are one to choose between, and
/// ways that say nothing are all taken at once.
fn lay_out(steps: &mut [PathStep]) -> Result<(), CoreError> {
    let count = steps.len();
    let mut reached = vec![0];
    let mut laid = Vec::with_capacity(count);
    for (position, step) in (0_u32..).zip(&mut *steps) {
        if !reached.contains(&position) {
            return Err(CoreError::Invalid(
                "every step has to be on a way from the first",
            ));
        }
        let mut ways = step
            .ways
            .take()
            .unwrap_or_else(|| next_in_line(position, count));
        if ways.len() > MOST_AT_ONCE {
            return Err(CoreError::Invalid("at most 5 steps begin at once"));
        }
        let several = ways.len() > 1;
        for way in &mut ways {
            if way.to <= position || way.to as usize >= count {
                return Err(CoreError::Invalid("a way leads to a later step"));
            }
            way.when = way
                .when
                .as_deref()
                .map(one_line)
                .filter(|text| several && !text.is_empty());
        }
        if chooses(&ways) {
            checked_choice(&ways)?;
        }
        let mut targets: Vec<_> = ways.iter().map(|way| way.to).collect();
        targets.sort_unstable();
        targets.dedup();
        if targets.len() < ways.len() {
            return Err(CoreError::Invalid("two ways lead to the same step"));
        }
        reached.extend(targets);
        step.ways = (ways != next_in_line(position, count)).then(|| ways.clone());
        laid.push(ways);
    }
    let ways: Vec<&[Way]> = laid.iter().map(Vec::as_slice).collect();
    for (position, step) in steps.iter().enumerate() {
        let by_bot = step.agent_id.is_some();
        if let Some(back) = step.back {
            let to = back.to as usize;
            let earlier =
                to < position && steps[to].agent_id.is_some() && leading_to(&ways, position)[to];
            if !(by_bot && earlier && (1..=MOST_BACK).contains(&back.times)) {
                return Err(CoreError::Invalid(
                    "a step sends back to an earlier one on its way, 1 to 5 times",
                ));
            }
        }
        if let Some(deadline) = step.deadline
            && !(by_bot && (1..=LONGEST_DEADLINE).contains(&deadline.minutes))
        {
            return Err(CoreError::Invalid("a bot has up to a week for a step"));
        }
    }
    Ok(())
}

/// A choice has a few ways, and each says in its own words when it is taken.
fn checked_choice(ways: &[Way]) -> Result<(), CoreError> {
    if ways.len() > MOST_WAYS {
        return Err(CoreError::Invalid("a step has at most 3 ways"));
    }
    let mut ifs = Vec::new();
    for way in ways {
        let when = way.when.as_deref().unwrap_or_default().to_lowercase();
        if when.is_empty() || when.chars().count() > LONGEST_IF || ifs.contains(&when) {
            return Err(CoreError::Invalid(
                "say in a few words when each way is taken, each differently",
            ));
        }
        ifs.push(when);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use anarchy_store::{Deadline, SendBack};

    use super::*;

    fn step(ways: Option<&[(u32, &str)]>) -> PathStep {
        PathStep {
            task: "Fazer".to_owned(),
            ways: ways.map(|ways| ways.iter().map(|&(to, when)| Way::new(to, when)).collect()),
            ..PathStep::default()
        }
    }

    #[test]
    fn ways_meet_again_and_a_line_says_none() {
        let mut steps = [
            step(Some(&[(1, "Se couber"), (2, "Se passar")])),
            step(Some(&[(3, "")])),
            step(None),
            step(Some(&[])),
        ];

        assert!(lay_out(&mut steps).is_ok());
        assert!(steps[0].ways.is_some() && steps[1].ways.is_some());
        assert_eq!((&steps[2].ways, &steps[3].ways), (&None, &None));
    }

    #[test]
    fn a_path_that_cannot_be_walked_is_refused() {
        let back = [step(None), step(Some(&[(0, "")]))];
        let outside = [step(Some(&[(1, "")]))];
        let unreached = [step(Some(&[])), step(None)];
        let unsaid = [
            step(Some(&[(1, "Se sim"), (2, "")])),
            step(None),
            step(None),
        ];
        let alike = [
            step(Some(&[(1, "Se sim"), (2, "se SIM")])),
            step(None),
            step(None),
        ];
        let same_place = [step(Some(&[(1, "a"), (1, "b")])), step(None)];
        let too_many = [
            step(Some(&[(1, "a"), (2, "b"), (3, "c"), (4, "d")])),
            step(None),
            step(None),
            step(None),
            step(None),
        ];

        for mut steps in [
            back.to_vec(),
            outside.to_vec(),
            unreached.to_vec(),
            unsaid.to_vec(),
            alike.to_vec(),
            same_place.to_vec(),
            too_many.to_vec(),
        ] {
            assert!(lay_out(&mut steps).is_err(), "{steps:?}");
        }
    }

    #[test]
    fn steps_begin_at_once_and_one_sends_back_to_an_earlier_one() -> anyhow::Result<()> {
        let nina: AgentId = "nina".parse()?;
        let bot = |ways: Option<&[(u32, &str)]>| PathStep {
            agent_id: Some(nina.clone()),
            ..step(ways)
        };
        let mut steps = [
            bot(Some(&[(1, ""), (2, "")])),
            bot(Some(&[(3, "")])),
            bot(None),
            bot(None),
        ];
        steps[3].back = Some(SendBack { to: 1, times: 3 });
        steps[3].deadline = Some(Deadline {
            minutes: 120,
            then: Late::Tell,
        });
        lay_out(&mut steps)?;

        // Not to a step beside it, which leads to it by no way.
        steps[2].back = Some(SendBack { to: 1, times: 1 });
        assert!(lay_out(&mut steps).is_err());
        steps[2].back = None;
        steps[3].back = Some(SendBack { to: 1, times: 6 });
        assert!(lay_out(&mut steps).is_err());
        Ok(())
    }
}
