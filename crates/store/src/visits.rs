//! Turns of a bot that is not in the conversation: asked once in a group, or called into a call.
//! It is told nothing said before what it was asked, and it never becomes one of the group.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    AgentId, ConversationId, MessageId, NewMessage, Store, StoreError,
    conversations::{Sent, receive},
    turns,
};

/// What makes the turn of a visitor different.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Visit {
    /// The place of the first message it is told.
    pub since: i64,
    /// Asked once: it has only the question and the web.
    pub once: bool,
}

/// A message to be answered by a bot that is not in the conversation.
#[derive(Debug, Clone)]
pub struct VisitorMessage {
    pub conversation_id: ConversationId,
    pub agent_id: AgentId,
    pub message: NewMessage,
    /// The first message it is told. Absent: only this one.
    pub since: Option<MessageId>,
    /// Who asks, as a turn keeps it.
    pub asker: String,
}

impl Store {
    /// Keeps the message of a person and puts the bot that visits in line to answer it, without
    /// bringing it into the conversation. The place of the first message it is to be told, or
    /// `None` when the message had already been sent.
    ///
    /// # Errors
    ///
    /// Fails when there is no such conversation, or the person may not write in it.
    pub async fn send_to_visitor(
        &self,
        visiting: VisitorMessage,
    ) -> Result<Option<()>, StoreError> {
        let change = move |connection: &Connection| {
            let VisitorMessage {
                conversation_id,
                agent_id,
                message,
                since,
                asker,
            } = visiting;
            let sent = receive(connection, &conversation_id, &message, &[], &asker)?;
            if matches!(sent, Sent::Repeated) {
                return Ok(None);
            }
            let once = since.is_none();
            let first = since.as_ref().unwrap_or(&message.id);
            let sql = "SELECT seq FROM messages WHERE conversation_id = ?1 AND id = ?2";
            let since: i64 = connection
                .prepare_cached(sql)?
                .query_row(params![conversation_id, first], |row| row.get(0))
                .optional()?
                .ok_or(StoreError::NotFound("message"))?;
            turns::enqueue(connection, &conversation_id, &agent_id, &asker)?;
            let sql = "INSERT INTO visits (turn, since, once)
                SELECT id, ?3, ?4 FROM turns
                WHERE conversation_id = ?1 AND agent_id = ?2 AND state = 'queued'
                ON CONFLICT (turn) DO NOTHING";
            connection.prepare_cached(sql)?.execute(params![
                conversation_id,
                agent_id,
                since,
                once
            ])?;
            Ok(Some(()))
        };
        self.writer.write(change).await
    }
}

pub(crate) fn of(connection: &Connection, turn: crate::TurnId) -> rusqlite::Result<Option<Visit>> {
    let sql = "SELECT since, once FROM visits WHERE turn = ?1";
    connection
        .prepare_cached(sql)?
        .query_row([turn.0], |row| {
            Ok(Visit {
                since: row.get(0)?,
                once: row.get(1)?,
            })
        })
        .optional()
}
