//! The notes of the subject of a conversation, as the person reads and writes them.

use anarchy_store::ConversationId;

use crate::{Core, CoreError};

impl Core {
    /// The notes of a conversation, one a line.
    ///
    /// # Errors
    ///
    /// Fails when the conversation keeps nothing.
    pub async fn subject_notes(
        &self,
        conversation_id: ConversationId,
    ) -> Result<String, CoreError> {
        Ok(self.inner.store.subject_notes(conversation_id).await?)
    }

    /// Keeps the notes as a person wrote them.
    ///
    /// # Errors
    ///
    /// Fails when they are too long, or the conversation keeps nothing.
    pub async fn write_subject_notes(
        &self,
        conversation_id: ConversationId,
        text: String,
    ) -> Result<(), CoreError> {
        let store = &self.inner.store;
        Ok(store.write_subject_notes(conversation_id, text).await?)
    }
}
