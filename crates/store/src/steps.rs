//! What the agents did with their tools.

use rusqlite::{Connection, params};

use crate::{MessageId, Step, Store, StoreError};

impl Store {
    /// Adds a step to a message, or changes the one with the same id.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn save_step(&self, message_id: MessageId, step: Step) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO steps
                (message, id, kind, target, status, took_ms, added, removed, page)
                SELECT seq, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9 FROM messages WHERE id = ?1
                ON CONFLICT DO UPDATE SET status = excluded.status, took_ms = excluded.took_ms,
                    added = excluded.added, removed = excluded.removed";
            connection.prepare_cached(sql)?.execute(params![
                message_id,
                step.id,
                step.kind,
                step.target,
                step.status,
                step.took_ms,
                step.added,
                step.removed,
                step.page,
            ])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}

/// The steps of a message, in the order they began.
pub(crate) fn steps(connection: &Connection, message: i64) -> rusqlite::Result<Vec<Step>> {
    let sql = "SELECT id, kind, target, status, took_ms, added, removed, page FROM steps
        WHERE message = ?1 ORDER BY rowid";
    connection
        .prepare_cached(sql)?
        .query_map([message], |row| {
            Ok(Step {
                id: row.get(0)?,
                kind: row.get(1)?,
                target: row.get(2)?,
                status: row.get(3)?,
                took_ms: row.get(4)?,
                added: row.get(5)?,
                removed: row.get(6)?,
                page: row.get(7)?,
            })
        })?
        .collect()
}
