//! What is kept of this server saying that it exists: whether it may, and since when.

use std::path::Path;

use rusqlite::{Connection, OpenFlags, params};

use crate::{Store, StoreError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapNote {
    pub on: bool,
    /// The last time it was taken.
    pub sent_at: Option<i64>,
    /// The first start of the server.
    pub since: Option<i64>,
}

const READ: &str = "SELECT usage_map, map_sent_at, map_since FROM settings";
const CHOOSE: &str = "UPDATE settings SET usage_map = ?1";

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn usage_map(&self) -> Result<MapNote, StoreError> {
        self.read(|connection| Ok(note(connection)?)).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_usage_map(&self, on: bool) -> Result<(), StoreError> {
        self.writer
            .write(move |connection| {
                connection.execute(CHOOSE, [on])?;
                Ok(())
            })
            .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn usage_map_sent(&self, at: i64) -> Result<(), StoreError> {
        self.writer
            .write(move |connection| {
                connection.execute("UPDATE settings SET map_sent_at = ?1", [at])?;
                Ok(())
            })
            .await
    }

    /// Notes the start of a server, turned off for good when it was asked to be. Says whether it
    /// is the first one.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn usage_map_start(&self, at: i64, off: bool) -> Result<bool, StoreError> {
        self.writer
            .write(move |connection| {
                let first = note(connection)?.since.is_none();
                let sql = "UPDATE settings SET usage_map = usage_map AND NOT ?2,
                    map_since = coalesce(map_since, ?1)";
                connection.execute(sql, params![at, off])?;
                Ok(first)
            })
            .await
    }
}

fn note(connection: &Connection) -> rusqlite::Result<MapNote> {
    connection.prepare_cached(READ)?.query_row([], |row| {
        Ok(MapNote {
            on: row.get(0)?,
            sent_at: row.get(1)?,
            since: row.get(2)?,
        })
    })
}

/// Reads, or first changes, whether the server of this database says that it exists, with it
/// running or not.
///
/// # Errors
///
/// Fails when there is no database there, or it cannot be written.
pub fn choose_usage_map(database: &Path, on: Option<bool>) -> Result<bool, StoreError> {
    let connection = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    if let Some(on) = on {
        // The server that runs writes its log back itself, after copying from it.
        connection.execute_batch("PRAGMA wal_autocheckpoint = 0")?;
        connection.execute(CHOOSE, [on])?;
    }
    Ok(note(&connection)?.on)
}
