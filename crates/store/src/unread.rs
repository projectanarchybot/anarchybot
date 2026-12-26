//! What a person has not looked at yet: the answers to be reminded once, and the notices held
//! while they are at a computer, kept so that a restart does not lose them.

use rusqlite::{Connection, params};

use crate::{AgentId, ConversationId, PersonId, Store, StoreError, Unseen, read_marks};

/// An answer still not looked at when its reminder is due.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnreadAnswer {
    pub person: PersonId,
    pub conversation_id: ConversationId,
    pub agent_id: AgentId,
    /// The last answer in it, as written: whoever tells it hides what has to be.
    pub said: String,
}

/// What was last said by a bot in the conversation `c`.
const LAST_SAID: &str = "ifnull((SELECT m.text FROM messages m WHERE m.conversation_id = c.id
    AND m.agent_id IS NOT NULL ORDER BY m.seq DESC LIMIT 1), '')";

/// A notice that was held for who is at a computer when the server stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftWaiting {
    pub person: PersonId,
    pub conversation_id: ConversationId,
    /// What it tells, as whoever held it wrote it.
    pub what: String,
    /// The last answer in it, as written: whoever tells it hides what has to be.
    pub said: String,
}

// A held notice shares its table with what quiet hours hold: its way is `wait`, the conversation
// and what it tells, and quiet hours leave such rows alone.
impl Store {
    /// Keeps a notice held for a person until `until`.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn hold_wait(
        &self,
        person: PersonId,
        conversation_id: ConversationId,
        what: String,
        until: i64,
    ) -> Result<(), StoreError> {
        let sql = "INSERT OR REPLACE INTO held_notices (person, way, count, until)
            VALUES (?1, 'wait ' || ?2 || ' ' || ?3, 0, ?4)";
        self.write_wait(sql, (person, conversation_id, what, until))
            .await
    }

    /// The time of a held notice is over. One held again since stays.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn end_wait(
        &self,
        person: PersonId,
        conversation_id: ConversationId,
        what: String,
        until: i64,
    ) -> Result<(), StoreError> {
        let sql = "DELETE FROM held_notices
            WHERE person = ?1 AND way = 'wait ' || ?2 || ' ' || ?3 AND until = ?4";
        self.write_wait(sql, (person, conversation_id, what, until))
            .await
    }

    async fn write_wait(
        &self,
        sql: &'static str,
        wait: (PersonId, ConversationId, String, i64),
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let (person, conversation_id, what, until) = wait;
            let values = params![person, conversation_id, what, until];
            connection.prepare_cached(sql)?.execute(values)?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Takes every notice still held, each to go once: nobody is waiting on them any more.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn take_waits(&self) -> Result<Vec<LeftWaiting>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = format!(
                "SELECT h.person, c.id, substr(h.way, length(c.id) + 7), {LAST_SAID}
                FROM held_notices h
                JOIN conversations c ON h.way LIKE 'wait ' || c.id || ' %' AND c.removed_at IS NULL"
            );
            let left = connection
                .prepare(&sql)?
                .query_map([], |row| {
                    Ok(LeftWaiting {
                        person: row.get(0)?,
                        conversation_id: row.get(1)?,
                        what: row.get(2)?,
                        said: row.get(3)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            connection.execute("DELETE FROM held_notices WHERE way LIKE 'wait %'", [])?;
            Ok(left)
        };
        self.writer.write(change).await
    }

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
        at: i64,
    ) -> Result<Option<Unseen>, StoreError> {
        let change = move |connection: &Connection| {
            for sql in [
                "DELETE FROM unread_notices WHERE person = ?1 AND conversation_id = ?2",
                "DELETE FROM held_notices WHERE person = ?1 AND way LIKE 'wait ' || ?2 || ' %'",
            ] {
                connection
                    .prepare_cached(sql)?
                    .execute(params![person, conversation_id])?;
            }
            Ok(read_marks::mark(connection, &conversation_id, &person, at)?)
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
            let sql = format!(
                "SELECT u.person, u.conversation_id, u.agent_id, {LAST_SAID}
                FROM unread_notices u
                JOIN conversations c ON c.id = u.conversation_id AND c.removed_at IS NULL
                WHERE u.due <= ?1"
            );
            let due = connection
                .prepare_cached(&sql)?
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
