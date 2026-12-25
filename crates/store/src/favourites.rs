//! The messages each person keeps among their favourites.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{ConversationId, MessageId, PersonId, Store, StoreError};

/// The favourites of this person in a conversation, the latest said first.
pub(crate) fn favourites(
    connection: &Connection,
    conversation_id: &ConversationId,
    person: &PersonId,
) -> rusqlite::Result<Vec<MessageId>> {
    let sql = "SELECT m.id FROM favourites f CROSS JOIN messages m ON m.seq = f.message
        WHERE f.person = ?2 AND m.conversation_id = ?1 ORDER BY m.seq DESC";
    connection
        .prepare_cached(sql)?
        .query_map(params![conversation_id, person], |row| row.get(0))?
        .collect()
}

impl Store {
    /// Keeps a message among the favourites of a person, or takes it from them, and says which of
    /// the conversation are there after.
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
        at: i64,
    ) -> Result<Vec<MessageId>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT seq FROM messages WHERE id = ?1 AND conversation_id = ?2";
            let message: i64 = connection
                .prepare_cached(sql)?
                .query_row(params![message_id, conversation_id], |row| row.get(0))
                .optional()?
                .ok_or(StoreError::NotFound("message"))?;
            if on {
                let sql = "INSERT INTO favourites (person, message, at) VALUES (?1, ?2, ?3)
                    ON CONFLICT DO NOTHING";
                connection
                    .prepare_cached(sql)?
                    .execute(params![person, message, at])?;
            } else {
                let sql = "DELETE FROM favourites WHERE person = ?1 AND message = ?2";
                connection
                    .prepare_cached(sql)?
                    .execute(params![person, message])?;
            }
            Ok(favourites(connection, &conversation_id, &person)?)
        };
        self.writer.write(change).await
    }
}
