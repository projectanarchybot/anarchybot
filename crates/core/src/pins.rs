//! The messages pinned in a conversation, for whoever takes part in it.

use anarchy_store::{ConversationId, MessageId, PersonId, Pin};

use crate::{Core, CoreError, Event, now};

impl Core {
    /// Who said each pinned message and how it begins, the latest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn pins(&self, conversation_id: ConversationId) -> Result<Vec<Pin>, CoreError> {
        Ok(self.inner.store.pins(conversation_id).await?)
    }

    /// Pins a message of the conversation, or takes the pin away.
    ///
    /// # Errors
    ///
    /// Fails when the conversation has no such message, or as many pinned as it may.
    pub async fn pin(
        &self,
        conversation_id: ConversationId,
        message_id: MessageId,
        person: PersonId,
        pin: bool,
    ) -> Result<(), CoreError> {
        let message_ids = self
            .inner
            .store
            .pin(conversation_id.clone(), message_id, person, pin, now())
            .await?;
        self.inner.tell(Event::Pins {
            conversation_id,
            message_ids,
        });
        Ok(())
    }
}
