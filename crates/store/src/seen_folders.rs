//! The folders each bot is kept to.

use std::path::Path;

use rusqlite::{Connection, params};

use crate::{AgentId, Store, StoreError};

impl Store {
    /// Empty for a bot kept to none.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn seen_folders(&self, agent_id: AgentId) -> Result<Vec<String>, StoreError> {
        self.read(move |connection| Ok(of(connection, &agent_id)?))
            .await
    }

    /// Where a bot works that would work in `folder`.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn kept_folder(
        &self,
        agent_id: AgentId,
        folder: String,
    ) -> Result<String, StoreError> {
        self.read(move |connection| Ok(kept(connection, &agent_id, folder)?))
            .await
    }

    /// # Errors
    ///
    /// Fails when there is no such bot.
    pub async fn set_seen_folders(
        &self,
        agent_id: AgentId,
        folders: Vec<String>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("DELETE FROM agent_folders WHERE agent_id = ?1", [&agent_id])?;
            let sql = "INSERT OR IGNORE INTO agent_folders (agent_id, path) VALUES (?1, ?2)";
            for folder in folders {
                connection.execute(sql, params![agent_id, folder])?;
            }
            // A session began in one folder goes on in it: the next one begins anew.
            connection.execute("DELETE FROM sessions WHERE agent_id = ?1", [&agent_id])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}

/// `folder`, or, for a bot kept to folders that do not hold it, the first of them.
pub(crate) fn kept(
    connection: &Connection,
    agent_id: &AgentId,
    folder: String,
) -> rusqlite::Result<String> {
    let mut seen = of(connection, agent_id)?;
    if seen.is_empty() || seen.iter().any(|one| Path::new(&folder).starts_with(one)) {
        return Ok(folder);
    }
    Ok(seen.swap_remove(0))
}

pub(crate) fn of(connection: &Connection, agent_id: &AgentId) -> rusqlite::Result<Vec<String>> {
    let sql = "SELECT path FROM agent_folders WHERE agent_id = ?1 ORDER BY path";
    connection
        .prepare_cached(sql)?
        .query_map([agent_id], |row| row.get(0))?
        .collect()
}
