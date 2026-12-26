//! The answers each person has not looked at, for the one reminder of what was not read.

use rusqlite::{Connection, params};

use crate::{AgentId, ConversationId, PersonId, Store, StoreError};

/// An answer still not looked at when its reminder is due.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnreadAnswer {
    pub person: PersonId,
    pub conversation_id: ConversationId,
    pub agent_id: AgentId,
    /// The last answer in it, as written: whoever tells it hides what has to be.
    pub said: String,
}

impl Store {
    /// Keeps that a person has not seen an answer, to remind them at `due`. One already kept of
    /// that conversation stands, whether its reminder went or not.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn await_read(
        &self,
        person: PersonId,
        conversation_id: ConversationId,
        agent_id: AgentId,
        due: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql =
                "INSERT OR IGNORE INTO unread_notices (person, conversation_id, agent_id, due)
                VALUES (?1, ?2, ?3, ?4)";
            connection.prepare_cached(sql)?.execute(params![
                person,
                conversation_id,
                agent_id,
                due
            ])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The person looked at a conversation: nothing of it is left to remind.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn read_by(
        &self,
        person: PersonId,
        conversation_id: ConversationId,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM unread_notices WHERE person = ?1 AND conversation_id = ?2";
            connection
                .prepare_cached(sql)?
                .execute(params![person, conversation_id])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Takes the reminders due at `at`, each to go once.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn take_unread(&self, at: i64) -> Result<Vec<UnreadAnswer>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT u.person, u.conversation_id, u.agent_id,
                    ifnull((SELECT m.text FROM messages m WHERE m.conversation_id = c.id
                        AND m.agent_id IS NOT NULL ORDER BY m.seq DESC LIMIT 1), '')
                FROM unread_notices u
                JOIN conversations c ON c.id = u.conversation_id AND c.removed_at IS NULL
                WHERE u.due <= ?1";
            let due = connection
                .prepare_cached(sql)?
                .query_map([at], |row| {
                    Ok(UnreadAnswer {
                        person: row.get(0)?,
                        conversation_id: row.get(1)?,
                        agent_id: row.get(2)?,
                        said: row.get(3)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            connection.execute("UPDATE unread_notices SET due = NULL WHERE due <= ?1", [at])?;
            Ok(due)
        };
        self.writer.write(change).await
    }

    /// When the next reminder is due.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn next_unread_at(&self) -> Result<Option<i64>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT min(due) FROM unread_notices WHERE due IS NOT NULL";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([], |row| row.get(0))?)
        })
        .await
    }
}
