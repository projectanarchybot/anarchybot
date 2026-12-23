//! The live calls. What was said in one is the messages of its conversation between its first and
//! its last; what stays here is when it was, and what is shown of it afterwards.

use rusqlite::{Connection, params};
use serde::Serialize;

use crate::{AgentId, CallId, ConversationId, MessageId, PersonId, Store, StoreError};

/// A call about to begin.
#[derive(Debug, Clone)]
pub struct CallStart {
    pub id: CallId,
    pub conversation_id: ConversationId,
    pub agent_id: AgentId,
    /// Who of the people, when it is not the owner.
    pub by: Option<PersonId>,
    pub at: i64,
}

/// A call that ended, as its conversation shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Call {
    pub id: CallId,
    pub agent_id: AgentId,
    pub started_at: i64,
    pub ended_at: i64,
    /// Absent when too little was said for one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// The titles of what was made during it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub arranged: Vec<String>,
    /// Absent, with `last_message`, when nothing was said.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_message: Option<MessageId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_message: Option<MessageId>,
}

/// One thing said in a call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    /// By a bot, not by the person.
    pub by_bot: bool,
    pub text: String,
}

/// The messages of the conversation written while a call went on.
const DURING: &str = "FROM messages AS m WHERE m.conversation_id = calls.conversation_id
    AND m.at >= calls.started_at AND m.at <= calls.ended_at";

impl Store {
    /// # Errors
    ///
    /// Fails when there is no such conversation.
    pub async fn start_call(&self, call: CallStart) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO calls (id, conversation_id, agent_id, person_id, started_at)
                VALUES (?1, ?2, ?3, ?4, ?5)";
            connection.prepare_cached(sql)?.execute(params![
                call.id,
                call.conversation_id,
                call.agent_id,
                call.by,
                call.at
            ])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Ends a call that goes on, taking note of what was said in it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn end_call(&self, id: CallId, at: i64, why: &'static str) -> Result<(), StoreError> {
        let change = move |connection: &Connection| end(connection, Some(&id), at, why);
        self.writer.write(change).await
    }

    /// Ends the calls a server that stopped left going.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn end_open_calls(&self, at: i64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| end(connection, None, at, "restart");
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn sum_up_call(&self, id: CallId, summary: String) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE calls SET summary = ?2 WHERE id = ?1";
            connection
                .prepare_cached(sql)?
                .execute(params![id, summary])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// What was said while an ended call went on, in order.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn said_in_call(&self, id: CallId) -> Result<Vec<Said>, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "SELECT m.agent_id IS NOT NULL, m.text FROM calls, messages AS m
                    WHERE calls.id = ?1 AND m.seq IN (SELECT m.seq {DURING}) ORDER BY m.seq"
            );
            let mut statement = connection.prepare_cached(&sql)?;
            let said = statement.query_map([&id], |row| {
                Ok(Said {
                    by_bot: row.get(0)?,
                    text: row.get(1)?,
                })
            })?;
            Ok(said.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// The ended calls of a conversation, the oldest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn calls(&self, conversation_id: ConversationId) -> Result<Vec<Call>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT id, agent_id, started_at, ended_at, summary, arranged,
                    first_message, last_message
                FROM calls WHERE conversation_id = ?1 AND ended_at IS NOT NULL
                ORDER BY started_at";
            let mut statement = connection.prepare_cached(sql)?;
            let calls = statement.query_map([&conversation_id], |row| {
                let arranged: String = row.get(5)?;
                Ok(Call {
                    id: row.get(0)?,
                    agent_id: row.get(1)?,
                    started_at: row.get(2)?,
                    ended_at: row.get(3)?,
                    summary: row.get(4)?,
                    arranged: serde_json::from_str(&arranged).unwrap_or_default(),
                    first_message: row.get(6)?,
                    last_message: row.get(7)?,
                })
            })?;
            Ok(calls.collect::<Result<_, _>>()?)
        })
        .await
    }
}

/// Ends the call with that id, or every one that goes on.
fn end(connection: &Connection, id: Option<&CallId>, at: i64, why: &str) -> Result<(), StoreError> {
    let ending = "UPDATE calls SET ended_at = ?2, why = ?3
        WHERE ended_at IS NULL AND (?1 IS NULL OR id = ?1)";
    let noted = format!(
        "UPDATE calls SET
            first_message = (SELECT m.id {DURING} ORDER BY m.seq LIMIT 1),
            last_message = (SELECT m.id {DURING} ORDER BY m.seq DESC LIMIT 1),
            arranged = (SELECT json_group_array(title) FROM items
                WHERE items.conversation_id = calls.conversation_id
                    AND items.created_at >= calls.started_at
                    AND items.created_at <= calls.ended_at)
        WHERE ended_at = ?2 AND why = ?3 AND (?1 IS NULL OR id = ?1)"
    );
    connection
        .prepare_cached(ending)?
        .execute(params![id, at, why])?;
    connection
        .prepare_cached(&noted)?
        .execute(params![id, at, why])?;
    Ok(())
}
