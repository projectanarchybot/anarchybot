//! What the server keeps and counts about itself.

use rusqlite::{Connection, params};

use crate::{AgentId, Store, StoreError};

impl Store {
    /// Where a sign of life is sent, when the owner wrote where.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn away_address(&self) -> Result<Option<String>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT away_address FROM settings";
            Ok(connection.query_row(sql, [], |row| row.get(0))?)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_away_address(&self, address: Option<String>) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("UPDATE settings SET away_address = ?1", [address])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The digest of the key of the numbers, while they are on.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn figures_key(&self) -> Result<Option<Vec<u8>>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT figures_key FROM settings";
            Ok(connection.query_row(sql, [], |row| row.get(0))?)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_figures_key(&self, hash: Option<Vec<u8>>) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("UPDATE settings SET figures_key = ?1", params![hash])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// How many turns run, and how many wait in line.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn turns_now(&self) -> Result<(u32, u32), StoreError> {
        self.read(|connection| {
            let sql = "SELECT count(*) FILTER (WHERE state = 'running'),
                    count(*) FILTER (WHERE state = 'queued') FROM turns";
            Ok(connection.query_row(sql, [], |row| Ok((row.get(0)?, row.get(1)?)))?)
        })
        .await
    }

    /// The conversations each bot leads, with the bytes of what was said in them.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn said_by_bot(&self) -> Result<Vec<(String, AgentId, u64)>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT p.conversation_id, p.agent_id, (SELECT
                    ifnull(sum(length(CAST(m.text AS BLOB))), 0) FROM messages m
                    WHERE m.conversation_id = p.conversation_id)
                FROM participants p WHERE p.position = (SELECT min(position) FROM participants
                    WHERE conversation_id = p.conversation_id)";
            let mut query = connection.prepare(sql)?;
            let rows = query.query_map([], |row| {
                let bytes = row.get::<_, i64>(2)?.unsigned_abs();
                Ok((row.get(0)?, row.get(1)?, bytes))
            })?;
            Ok(rows.collect::<Result<_, _>>()?)
        })
        .await
    }
}
