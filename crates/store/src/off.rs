//! What is switched off: an account, a service of models or a tool. Nothing goes to it.

use std::collections::HashSet;

use rusqlite::{Connection, params};

use crate::{Store, StoreError};

impl Store {
    /// The ids of everything switched off.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn turned_off(&self) -> Result<HashSet<String>, StoreError> {
        self.read(|connection| {
            let mut query = connection.prepare_cached("SELECT id FROM turned_off")?;
            let ids = query.query_map([], |row| row.get(0))?;
            Ok(ids.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Switches several on or off, all or none.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn switch_off(&self, ids: Vec<String>, off: bool) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            for id in &ids {
                if off {
                    let sql = "INSERT OR IGNORE INTO turned_off (id) VALUES (?1)";
                    connection.execute(sql, params![id])?;
                } else {
                    switch_on(connection, id)?;
                }
            }
            Ok(())
        };
        self.writer.write(change).await
    }
}

/// Choosing a thing, or saving it, is asking for it to be used.
pub(crate) fn switch_on(connection: &Connection, id: &str) -> rusqlite::Result<()> {
    connection.execute("DELETE FROM turned_off WHERE id = ?1", params![id])?;
    Ok(())
}

pub(crate) fn is_off(connection: &Connection, id: &str) -> rusqlite::Result<bool> {
    let sql = "SELECT EXISTS (SELECT 1 FROM turned_off WHERE id = ?1)";
    connection
        .prepare_cached(sql)?
        .query_row(params![id], |row| row.get(0))
}
