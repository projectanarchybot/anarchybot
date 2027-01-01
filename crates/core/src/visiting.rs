//! Asking a bot from outside a group once: it reads only that question, answers there and stays
//! out, with nothing of what was said before, now or later.

use anarchy_store::{
    AgentId, ConversationId, May, MessageId, Named, NewMessage, PersonId, StoreError,
    VisitorMessage,
};

use crate::{Core, CoreError, Inner, Request, accepted, now};

impl Inner {
    /// Sends a message to a bot that is not in the conversation. `since`: the first message it
    /// is told; absent, it is asked once and told only this one.
    pub(crate) async fn send_visit(
        &self,
        conversation_id: ConversationId,
        agent_id: AgentId,
        message: NewMessage,
        since: Option<MessageId>,
        asker: String,
    ) -> Result<(), CoreError> {
        let order = self.order.lock().await;
        let sent = self
            .store
            .send_to_visitor(VisitorMessage {
                conversation_id: conversation_id.clone(),
                agent_id,
                message: message.clone(),
                since,
                asker,
            })
            .await?;
        if sent.is_some() {
            self.tell_message(&conversation_id, message, (None, None), None);
        }
        drop(order);
        self.follow_up(&conversation_id).await;
        Ok(())
    }
}

impl Core {
    /// # Errors
    ///
    /// Fails when the person may not write there or does not use that bot, the conversation is
    /// not a group, the bot is already in it, or is paused or retired.
    pub async fn ask_once(
        &self,
        person: PersonId,
        conversation_id: ConversationId,
        agent_id: AgentId,
        request: Request,
    ) -> Result<(), CoreError> {
        self.reach(&person, &conversation_id).await?;
        let message = accepted(request)?;
        let inner = &self.inner;
        let conversation = inner.store.conversation(conversation_id.clone()).await?;
        self.reach_bot(&person, &agent_id).await?;
        if conversation.agent_ids.len() < 2 || conversation.agent_ids.contains(&agent_id) {
            return Err(CoreError::Invalid(
                "only a bot that is not in a group is asked once there",
            ));
        }
        inner
            .send_visit(conversation_id, agent_id, message, None, person.to_string())
            .await
    }

    /// Fails for a bot the person does not use, that was retired or that is paused.
    pub(crate) async fn reach_bot(
        &self,
        person: &PersonId,
        agent_id: &AgentId,
    ) -> Result<(), CoreError> {
        let bot = vec![Named::Agent(agent_id.clone())];
        if self.may(person, bot).await?.first() == Some(&May::Nothing) {
            return Err(StoreError::NotFound("agent").into());
        }
        let agent = self.inner.store.agent(agent_id.clone()).await?;
        if agent.removed || agent.paused_until.is_some_and(|until| until > now()) {
            return Err(CoreError::Invalid("this bot is paused or retired"));
        }
        Ok(())
    }
}
