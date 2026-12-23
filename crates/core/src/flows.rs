//! Flows of work: who does what, and which way it goes. The database decides what comes next, in
//! the transaction that ends each turn; here the requests of the person come in and the news go
//! out.

pub(crate) mod tools;

use anarchy_store::{
    Agent, AgentId, ApprovalId, Asked, Askers, ConversationId, Flow, FlowId, FlowRun, FlowRunId,
    FlowStep, Message, PathStep, ProjectId, Starting, next_in_line,
};

use crate::{
    Core, CoreError, Event, Inner, LONGEST_TASK, Request, accepted, log, named, now,
    prompt::one_line, title,
};

const MOST_STEPS: usize = 12;
const MOST_WAYS: usize = 3;
const LONGEST_IF: usize = 120;

impl Core {
    /// The flows of a project, by name.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn flows(&self, project_id: ProjectId) -> Result<Vec<Flow>, CoreError> {
        Ok(self.inner.store.flows(project_id).await?)
    }

    /// The runs the conversations of a project show.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn flow_runs(&self, project_id: ProjectId) -> Result<Vec<FlowRun>, CoreError> {
        Ok(self.inner.store.flow_runs(project_id).await?)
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
    ) -> Result<(), CoreError> {
        let mut steps: Vec<PathStep> = steps.into_iter().map(Into::into).collect();
        let name = named(name)?;
        self.inner.check_path(&mut steps).await?;
        // Whoever saves it accepts it, if a bot proposed it.
        let flow = Flow {
            id,
            project_id,
            name,
            steps,
            proposed: false,
        };
        self.inner.store.put_flow(flow).await?;
        self.inner.tell(Event::Flows);
        Ok(())
    }

    /// Accepts a flow a bot proposed, which may then run.
    ///
    /// # Errors
    ///
    /// Fails when there is no such flow.
    pub async fn accept_flow(&self, id: FlowId) -> Result<(), CoreError> {
        self.inner.store.accept_flow(id).await?;
        self.inner.tell(Event::Flows);
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_flow(&self, id: FlowId) -> Result<(), CoreError> {
        self.inner.store.remove_flow(id).await?;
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
        let inner = &self.inner;
        let (running, cancelled) = inner.store.stop_flow(id, now()).await?;
        inner.turns_ended();
        for asked in cancelled {
            inner.tell_approval(asked).await;
        }
        if let Some((turn, conversation_id, agent_id)) = running {
            inner.signals(turn).await.stop.cancel();
            inner
                .withdraw(Askers::Agent(conversation_id, agent_id))
                .await;
        }
        inner.tell(Event::Workspace);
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
                id: asked.message_id.clone(),
                agent_id: Some(asked.agent_id.clone()),
                routine: None,
                automation: None,
                at: asked.at,
                text: String::new(),
                open: false,
                steps: Vec::new(),
                approval: Some(asked.approval.clone()),
                answered: None,
                read_by: None,
                switched: None,
                asked: None,
                by: None,
                adjustments: Vec::new(),
                quotes: Vec::new(),
                uses: Vec::new(),
                took_ms: None,
                reactions: Vec::new(),
                next: None,
                news: None,
                app: None,
                sourced: false,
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
/// every step is on some way from the first.
fn lay_out(steps: &mut [PathStep]) -> Result<(), CoreError> {
    let count = steps.len();
    let mut reached = vec![0];
    for (position, step) in (0_u32..).zip(steps) {
        if !reached.contains(&position) {
            return Err(CoreError::Invalid(
                "every step has to be on a way from the first",
            ));
        }
        let mut ways = step
            .ways
            .take()
            .unwrap_or_else(|| next_in_line(position, count));
        if ways.len() > MOST_WAYS {
            return Err(CoreError::Invalid("a step has at most 3 ways"));
        }
        let choice = ways.len() > 1;
        let mut ifs = Vec::new();
        for way in &mut ways {
            if way.to <= position || way.to as usize >= count {
                return Err(CoreError::Invalid("a way leads to a later step"));
            }
            way.when = way
                .when
                .as_deref()
                .map(one_line)
                .filter(|text| choice && !text.is_empty());
            if choice {
                let when = way.when.as_deref().unwrap_or_default().to_lowercase();
                if when.is_empty() || when.chars().count() > LONGEST_IF || ifs.contains(&when) {
                    return Err(CoreError::Invalid(
                        "say in a few words when each way is taken, each differently",
                    ));
                }
                ifs.push(when);
            }
        }
        let mut targets: Vec<_> = ways.iter().map(|way| way.to).collect();
        targets.sort_unstable();
        targets.dedup();
        if targets.len() < ways.len() {
            return Err(CoreError::Invalid("two ways lead to the same step"));
        }
        reached.extend(targets);
        step.ways = (ways != next_in_line(position, count)).then_some(ways);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use anarchy_store::Way;

    use super::*;

    fn step(ways: Option<&[(u32, &str)]>) -> PathStep {
        PathStep {
            agent_id: None,
            task: "Fazer".to_owned(),
            wait: false,
            title: None,
            ways: ways.map(|ways| ways.iter().map(|&(to, when)| Way::new(to, when)).collect()),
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
}
