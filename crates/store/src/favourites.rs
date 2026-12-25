//! The messages each person keeps among their favourites.

use rusqlite::{Connection, params};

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
    ) -> Result<Vec<MessageId>, StoreError> {
        let write =
            move |connection: &Connection, message: i64, conversation_id: ConversationId| {
                if on {
                    let sql = "INSERT INTO favourites (person, message) VALUES (?1, ?2)
                    ON CONFLICT DO NOTHING";
                    connection
                        .prepare_cached(sql)?
                        .execute(params![person, message])?;
                } else {
                    let sql = "DELETE FROM favourites WHERE person = ?1 AND message = ?2";
                    connection
                        .prepare_cached(sql)?
                        .execute(params![person, message])?;
                }
                Ok(favourites(connection, &conversation_id, &person)?)
            };
        self.at_message(conversation_id, message_id, write).await
    }
}
