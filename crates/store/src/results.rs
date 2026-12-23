//! The whole of what a tool answered when it is too long to go into a conversation, kept beside it
//! and gone with it.

use rusqlite::{OptionalExtension, params};

use crate::{Store, StoreError, TurnId, asker};

impl Store {
    /// Keeps the whole of what a tool answered in a turn, and returns the number it is asked by.
    /// `None` when the conversation is gone.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn keep_result(&self, turn: TurnId, text: String) -> Result<Option<u32>, StoreError> {
        self.writer
            .write(move |connection| {
                let asker = asker::now(connection, turn)?;
                let sql =
                    "INSERT INTO kept_results (conversation_id, number, agent_id, asker, text)
                    SELECT t.conversation_id, ifnull((SELECT max(number) FROM kept_results k
                            WHERE k.conversation_id = t.conversation_id), 0) + 1,
                        t.agent_id, ?2, ?3
                    FROM turns t JOIN conversations c ON c.id = t.conversation_id
                    WHERE t.id = ?1 AND c.removed_at IS NULL
                    RETURNING number";
                Ok(connection
                    .prepare_cached(sql)?
                    .query_row(params![turn.0, asker, text], |row| row.get(0))
                    .optional()?)
            })
            .await
    }

    /// One kept in the conversation of a turn by the same agent, answering the same person.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn kept_result(
        &self,
        turn: TurnId,
        number: u32,
    ) -> Result<Option<String>, StoreError> {
        self.read(move |connection| {
            let asker = asker::now(connection, turn)?;
            let sql = "SELECT k.text FROM kept_results k
                JOIN turns t USING (conversation_id, agent_id)
                WHERE t.id = ?1 AND k.number = ?2 AND k.asker = ?3";
            Ok(connection
                .prepare_cached(sql)?
                .query_row(params![turn.0, number, asker], |row| row.get(0))
                .optional()?)
        })
        .await
    }
}
