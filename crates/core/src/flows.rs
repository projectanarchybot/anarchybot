//! Flows of work: who does what, in order. The database decides what comes next, in the
//! transaction that ends each turn; here the requests of the person come in and the news go out.

use anarchy_store::{
    ApprovalId, Asked, Askers, ConversationId, Flow, FlowId, FlowRun, FlowRunId, FlowStep, Message,
    ProjectId, Starting,
};

use crate::{
    Core, CoreError, Event, Inner, LONGEST_TASK, Request, accepted, log, named, now, title,
};

const MOST_STEPS: usize = 12;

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
    /// Fails when the name or a step is not valid, or there is no such agent.
    pub async fn save_flow(
        &self,
        project_id: ProjectId,
        id: FlowId,
        name: &str,
        mut steps: Vec<FlowStep>,
    ) -> Result<(), CoreError> {
        let name = named(name)?;
        self.inner.check_steps(&mut steps).await?;
        let flow = Flow {
            id,
            project_id,
            name,
            steps,
        };
        self.inner.store.put_flow(flow).await?;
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
        inner.ended.send_replace(());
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
    /// The steps of a flow or of an automation, as they are kept.
    pub(crate) async fn check_steps(&self, steps: &mut [FlowStep]) -> Result<(), CoreError> {
        if !(1..=MOST_STEPS).contains(&steps.len()) {
            return Err(CoreError::Invalid("there are 1 to 12 steps"));
        }
        let agents = self.store.agents().await?;
        for step in steps {
            step.task = step.task.trim().to_owned();
            if step.task.is_empty() || step.task.len() > LONGEST_TASK {
                return Err(CoreError::Invalid("say what each step does"));
            }
            if !agents
                .iter()
                .any(|agent| agent.id == step.agent_id && !agent.removed)
            {
                return Err(CoreError::Invalid("choose an agent for each step"));
            }
        }
        Ok(())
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
            }),
        });
        self.tell_approval(asked).await;
    }
}
