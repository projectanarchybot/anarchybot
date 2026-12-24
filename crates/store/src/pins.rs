//! The messages pinned in a conversation.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::{AgentId, ConversationId, MessageId, PersonId, Store, StoreError};

/// Pins one conversation holds.
pub const MOST_PINS: u32 = 50;
/// Characters of a message that stand for it in the list.
const SHOWN: u32 = 300;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pin {
    pub message_id: MessageId,
    /// Absent when a person wrote it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<AgentId>,
    /// Which person wrote it. Absent for the owner.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<PersonId>,
    pub at: i64,
    pub text: String,
}

/// The pinned messages of a conversation, the latest said first.
pub(crate) fn pinned(
    connection: &Connection,
    conversation_id: &ConversationId,
) -> rusqlite::Result<Vec<MessageId>> {
    let sql = "SELECT m.id FROM pins p JOIN messages m ON m.seq = p.message
        WHERE p.conversation_id = ?1 ORDER BY m.seq DESC";
    connection
        .prepare_cached(sql)?
        .query_map([conversation_id], |row| row.get(0))?
        .collect()
}

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn pins(&self, conversation_id: ConversationId) -> Result<Vec<Pin>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT m.id, m.agent_id, m.person_id, m.at, substr(m.text, 1, ?2)
                FROM pins p JOIN messages m ON m.seq = p.message
                WHERE p.conversation_id = ?1 ORDER BY m.seq DESC";
            let pins = connection
                .prepare_cached(sql)?
                .query_map(params![conversation_id, SHOWN], |row| {
                    Ok(Pin {
                        message_id: row.get(0)?,
                        agent_id: row.get(1)?,
                        by: row.get(2)?,
                        at: row.get(3)?,
                        text: row.get(4)?,
                    })
                })?
                .collect::<Result<_, _>>()?;
            Ok(pins)
        })
        .await
    }

    /// Pins a message or takes its pin away, and says which are pinned after.
    ///
    /// # Errors
    ///
    /// Fails when the conversation has no such message or holds as many pins as it may.
    pub async fn pin(
        &self,
        conversation_id: ConversationId,
        message_id: MessageId,
        person: PersonId,
        pin: bool,
        at: i64,
    ) -> Result<Vec<MessageId>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT seq FROM messages WHERE id = ?1 AND conversation_id = ?2";
            let message: i64 = connection
                .prepare_cached(sql)?
                .query_row(params![message_id, conversation_id], |row| row.get(0))
                .optional()?
                .ok_or(StoreError::NotFound("message"))?;
            if pin {
                let sql = "INSERT INTO pins (message, conversation_id, person_id, at)
                    VALUES (?1, ?2, ?3, ?4) ON CONFLICT (message) DO NOTHING";
                connection.prepare_cached(sql)?.execute(params![
                    message,
                    conversation_id,
                    person,
                    at
                ])?;
                let sql = "SELECT count(*) FROM pins WHERE conversation_id = ?1";
                let held: u32 = connection
                    .prepare_cached(sql)?
                    .query_row([&conversation_id], |row| row.get(0))?;
                if held > MOST_PINS {
                    return Err(StoreError::NoRoom("pinned messages"));
                }
            } else {
                let sql = "DELETE FROM pins WHERE message = ?1";
                connection.prepare_cached(sql)?.execute([message])?;
            }
            Ok(pinned(connection, &conversation_id)?)
        };
        self.writer.write(change).await
    }
}
