//! The messages each person keeps among their favourites, told to their tabs alone.

use anarchy_store::{ConversationId, MessageId, PersonId};

use crate::{Core, CoreError, Event, now};

impl Core {
    /// Keeps a message among the favourites of a person, or takes it from them.
    ///
    /// # Errors
    ///
    /// Fails when the conversation has no such message.
    pub async fn favourite(
        &self,
        conversation_id: ConversationId,
        message_id: MessageId,
        person: PersonId,
        on: bool,
    ) -> Result<(), CoreError> {
        let message_ids = self
            .inner
            .store
            .favourite(
                conversation_id.clone(),
                message_id,
                person.clone(),
                on,
                now(),
            )
            .await?;
        self.inner.tell(Event::Favourites {
            person,
            conversation_id,
            message_ids,
        });
        Ok(())
    }
}
