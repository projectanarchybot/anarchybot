//! What the person does with what waits behind a bot that is working: moves it, says it otherwise
//! or takes it out, until a bot takes it up.

use anarchy_store::{ConversationId, PersonId, QueueChange};

use crate::{Core, CoreError, Event, Inner, LONGEST_MESSAGE, mention};

impl Core {
    /// Changes what of this person waits in a conversation.
    ///
    /// # Errors
    ///
    /// Fails when what is changed was taken up, or the new text is not valid.
    pub async fn change_queue(
        &self,
        conversation_id: ConversationId,
        person: PersonId,
        change: QueueChange,
    ) -> Result<(), CoreError> {
        self.inner
            .change_queue(conversation_id, person, change)
            .await
    }
}

impl Inner {
    /// [`Core::change_queue`], also for a call that takes back what was just asked in it.
    pub(crate) async fn change_queue(
        &self,
        conversation_id: ConversationId,
        person: PersonId,
        change: QueueChange,
    ) -> Result<(), CoreError> {
        let order = self.order.lock().await;
        match change {
            QueueChange::Order { ids } => {
                inner
                    .store
                    .reorder_waiting(conversation_id.clone(), person, ids)
                    .await?;
            }
            QueueChange::Text { id, text } => {
                if text.trim().is_empty() {
                    return Err(CoreError::Invalid("the message is empty"));
                }
                if text.len() > LONGEST_MESSAGE {
                    return Err(CoreError::Invalid("the message is too long"));
                }
                let (conversation, agents) = tokio::try_join!(
                    self.store.conversation(conversation_id.clone()),
                    self.team_of(Some(person.clone())),
                )?;
                let called = mention::summoned(&text, &agents, &conversation.agent_ids);
                let joined = inner
                    .store
                    .reword_waiting(
                        conversation_id.clone(),
                        person,
                        id.clone(),
                        text.clone(),
                        called,
                    )
                    .await?;
                self.tell(Event::Reworded {
                    conversation_id: conversation_id.clone(),
                    message_id: id,
                    text,
                });
                if !joined.is_empty() {
                    self.tell(Event::Team {
                        conversation_id: conversation_id.clone(),
                        agent_ids: [conversation.agent_ids, joined].concat(),
                    });
                }
            }
            QueueChange::Drop { id } => {
                inner
                    .store
                    .drop_waiting(conversation_id.clone(), person, id.clone())
                    .await?;
                self.tell(Event::Gone {
                    conversation_id: conversation_id.clone(),
                    message_id: id,
                });
            }
        }
        drop(order);
        // A recording may have gone with a message taken out.
        self.tell_attachments(conversation_id.clone()).await?;
        self.wake.notify_one();
        self.tell_activities(&conversation_id, None).await;
        self.tell(Event::Workspace);
        Ok(())
    }
}
