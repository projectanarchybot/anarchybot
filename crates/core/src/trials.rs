//! A person tries a bot: questions of theirs with what they expect. Each is one request to the
//! bot's model outside any conversation, with what the bot is told and remembers and no tool, so
//! that nothing is done, nothing shows among the conversations and nothing is learned.

use anarchy_engine::{OfferedTool, ToolReply, text_property};
use anarchy_store::{AgentId, PersonId, ProjectId, Trials};
use serde_json::Value;

use crate::{Core, CoreError, assemble::Taker, now, prompt};

const REPLY: &str = "reply";
const MOST: usize = 10;
const LONGEST: usize = 1_000;
const TRIAL: &str = "\n\nThis is a trial the person made of you: answer the message below as you \
    would answer them, by calling reply once. You have no other tool here.";

impl Core {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn trials(&self, person: PersonId, agent_id: AgentId) -> Result<Trials, CoreError> {
        Ok(self.inner.store.trials(agent_id, person).await?)
    }

    /// Keeps up to ten questions, each with what is expected.
    ///
    /// # Errors
    ///
    /// Fails when there are too many or one is empty or too long.
    pub async fn put_trials(
        &self,
        person: PersonId,
        agent_id: AgentId,
        trials: Vec<(String, String)>,
    ) -> Result<Trials, CoreError> {
        let trials: Vec<_> = trials
            .into_iter()
            .map(|(ask, expect)| (ask.trim().to_owned(), expect.trim().to_owned()))
            .collect();
        let fits = |text: &String| text.chars().count() <= LONGEST;
        if trials.len() > MOST
            || !trials
                .iter()
                .all(|(ask, expect)| !ask.is_empty() && fits(ask) && fits(expect))
        {
            return Err(CoreError::Invalid(
                "up to ten questions, none empty or too long",
            ));
        }
        let store = &self.inner.store;
        store
            .put_trials(agent_id.clone(), person.clone(), trials)
            .await?;
        Ok(store.trials(agent_id, person).await?)
    }

    /// Asks the bot every question, one request each, and keeps the answers beside the ones of
    /// the round before. Nothing is kept of a round that does not end.
    ///
    /// # Errors
    ///
    /// Fails when there is nothing to ask, the limit was reached, or the model does not answer.
    pub async fn run_trials(
        &self,
        person: PersonId,
        agent_id: AgentId,
        project_id: ProjectId,
    ) -> Result<Trials, CoreError> {
        let inner = &self.inner;
        let store = &inner.store;
        let kept = store.trials(agent_id.clone(), person.clone()).await?;
        if kept.trials.is_empty() {
            return Err(CoreError::Invalid("write a question first"));
        }
        let agent = store.agent(agent_id.clone()).await?;
        let memory = inner
            .memory_of(project_id, agent_id.clone(), Some(person.clone()))
            .await;
        let system = format!("{}\n\n{memory}{TRIAL}", prompt::instructions(&agent));
        let mut answers = Vec::new();
        let mut cost = None;
        for trial in kept.trials {
            let mut reply = Reply::default();
            let spent = inner
                .ask_once(
                    Some(agent_id.clone()),
                    agent.profile.engine,
                    &agent.profile.model,
                    &system,
                    reply_tool(),
                    &trial.ask,
                    &mut reply,
                )
                .await?;
            if let Some(spent) = spent {
                *cost.get_or_insert(0.0) += spent;
            }
            if reply.0.is_empty() {
                return Err(CoreError::Unanswered);
            }
            answers.push((trial.ask, reply.0));
        }
        store
            .keep_round(agent_id.clone(), person.clone(), answers, cost, now())
            .await?;
        Ok(store.trials(agent_id, person).await?)
    }
}

#[derive(Default)]
struct Reply(String);

impl Taker for Reply {
    fn tool(&self) -> &'static str {
        REPLY
    }

    async fn take(&mut self, input: &Value) -> ToolReply {
        match input.get("text").and_then(Value::as_str) {
            Some(text) => {
                text.trim().clone_into(&mut self.0);
                ToolReply::done("Sent.")
            }
            None => ToolReply::failed("Give the answer as text."),
        }
    }
}

fn reply_tool() -> OfferedTool {
    OfferedTool::new(
        REPLY,
        "Sends the answer.",
        &[("text", text_property("The answer"))],
        &["text"],
    )
}
