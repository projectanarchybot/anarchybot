//! Whether the database is whole, and the one repair that loses nothing.

use rusqlite::Connection;

use crate::{Store, StoreError};

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be read at all.
    pub async fn is_whole(&self) -> Result<bool, StoreError> {
        self.read(|connection| {
            let said: String = connection.query_row("PRAGMA quick_check", [], |row| row.get(0))?;
            Ok(said == "ok")
        })
        .await
    }

    /// Builds the indexes again from the rows.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn reindex(&self) -> Result<(), StoreError> {
        let change = |connection: &Connection| Ok(connection.execute_batch("REINDEX")?);
        self.writer.write(change).await
    }
}
