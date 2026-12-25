//! What the person does with what waits behind a bot that is working: moves it, says it otherwise
//! or takes it out, until a bot takes it up.

use anarchy_store::{ConversationId, PersonId, QueueChange};

use crate::{Core, CoreError, Event, LONGEST_MESSAGE, mention};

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
        let inner = &self.inner;
        let order = inner.order.lock().await;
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
                    inner.store.conversation(conversation_id.clone()),
                    inner.team_of(Some(person.clone())),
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
                inner.tell(Event::Reworded {
                    conversation_id: conversation_id.clone(),
                    message_id: id,
                    text,
                });
                if !joined.is_empty() {
                    inner.tell(Event::Team {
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
                inner.tell(Event::Gone {
                    conversation_id: conversation_id.clone(),
                    message_id: id,
                });
            }
        }
        drop(order);
        // A recording may have gone with a message taken out.
        inner.tell_attachments(conversation_id.clone()).await?;
        inner.wake.notify_one();
        inner.tell_activities(&conversation_id, None).await;
        inner.tell(Event::Workspace);
        Ok(())
    }
}
