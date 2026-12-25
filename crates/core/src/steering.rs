//! What the person says to an agent that is answering, and the choice of who answers when they
//! change it.

use std::sync::atomic::Ordering;

use anarchy_engine::{Conversation, EngineError};
use anarchy_store::{AgentId, ConversationId, Line, MessageId, NewMessage, PersonId, Sent};

use crate::{
    Core, CoreError, Event, Request, accepted, log, mention, prompt, recall::turns::Holds,
    turn::Draft,
};

impl Core {
    /// Says something to an agent without stopping it. When it is not answering, or the text
    /// calls only others, the message waits its turn as any other.
    ///
    /// # Errors
    ///
    /// Fails when the message is not valid, or there is no such conversation or agent.
    pub async fn steer(
        &self,
        id: ConversationId,
        request: Request,
        agent_id: AgentId,
    ) -> Result<(), CoreError> {
        let inner = &self.inner;
        let message = accepted(request)?;
        let store = &inner.store;
        let by = message.by.clone().unwrap_or_else(PersonId::owner);
        let (conversation, agents) = tokio::try_join!(
            store.conversation(id.clone()),
            inner.team_of(Some(by.clone())),
        )?;
        if !agents
            .iter()
            .any(|agent| agent.id == agent_id && !agent.removed)
        {
            return Err(CoreError::Invalid("this agent cannot be told"));
        }
        let mut called = mention::summoned(&message.text, &agents, &conversation.agent_ids);
        if !called.is_empty() && !called.contains(&agent_id) {
            return inner.send(id, message).await;
        }
        called.retain(|called| *called != agent_id);
        let uses = inner
            .picked(Some(by), &agents, &conversation.agent_ids, message.uses)
            .await?;
        let message = NewMessage { uses, ..message };

        let order = inner.order.lock().await;
        let (sent, turn) = store
            .steer(id.clone(), message.clone(), agent_id, called)
            .await?;
        let Sent::New { joined } = sent else {
            return Ok(());
        };
        inner.tell_sent(&conversation, message, joined);
        if let Some(turn) = turn {
            inner.signals(turn).await.said.notify_one();
        }
        drop(order);
        inner.follow_up(&id).await;
        Ok(())
    }

    /// Stops the agent the server chose for a message, and asks another of the conversation the
    /// same one.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn reassign(
        &self,
        conversation_id: ConversationId,
        message_id: MessageId,
        agent_id: AgentId,
    ) -> Result<(), CoreError> {
        let inner = &self.inner;
        let store = &inner.store;
        let chosen = store
            .reassign(conversation_id.clone(), message_id.clone(), agent_id)
            .await?;
        let Some(chosen) = chosen else {
            return Ok(());
        };
        inner.tell(Event::Marked {
            conversation_id: conversation_id.clone(),
            message_id,
            answered: None,
            read_by: None,
        });
        self.stop(conversation_id.clone(), chosen).await?;
        inner.follow_up(&conversation_id).await;
        Ok(())
    }
}

impl Draft<'_> {
    /// Gives the tool what the person said since it was last looked at.
    pub(crate) async fn hand_over(
        &mut self,
        conversation: &mut impl Conversation,
    ) -> Result<(), EngineError> {
        if self.signals.late.swap(false, Ordering::AcqRel) {
            conversation.steer("late", prompt::LATE).await?;
        }
        match self.inner.store.take_steers(self.turn.id).await {
            Ok(waiting) => {
                for (id, Line { author, text, .. }) in waiting {
                    let found = self.found_for(&text).await;
                    // Named only when there is more than one person to tell apart.
                    let told = match author {
                        Some(name) => prompt::from(&name, &text),
                        None => text,
                    };
                    conversation
                        .steer(&id.to_string(), &(told + &found))
                        .await?;
                }
            }
            // It stays in the database, and waits its turn when this one ends.
            Err(error) => log("could not read what was said", &error),
        }
        Ok(())
    }

    /// What goes with words that reach a turn at work, which its session already has much of.
    async fn found_for(&self, text: &str) -> String {
        if self.toolbox.guested {
            return String::new();
        }
        let briefing = self.briefing.as_ref();
        let told = briefing.map_or_else(String::new, |kept| {
            format!("{}{}", kept.began.memory, kept.heard.memory)
        });
        let holds = Holds {
            anew: false,
            told: &told,
        };
        let said = [text];
        self.inner.go_with_words(self.turn, &said, holds).await
    }

    /// The tool read what it was told.
    pub(crate) async fn taken_in(&mut self, id: &str) {
        let Ok(message_id) = id.parse::<MessageId>() else {
            return;
        };
        if let Err(error) = self
            .inner
            .store
            .steer_read(self.turn.id, message_id.clone())
            .await
        {
            log("could not note that a message was read", &error);
            return;
        }
        self.read_more = true;
        self.inner.tell(Event::Marked {
            conversation_id: self.turn.conversation_id.clone(),
            message_id,
            answered: None,
            read_by: Some(self.turn.agent.id.clone()),
        });
    }
}
