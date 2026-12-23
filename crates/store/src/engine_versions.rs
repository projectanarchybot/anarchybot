//! The versions of the tools with accounts this program downloaded, and whether it keeps them in
//! day by itself.

use rusqlite::{Connection, params};

use crate::{Engine, Store, StoreError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineVersion {
    pub engine: Engine,
    /// The one in use.
    pub version: String,
    /// When this program put it in use.
    pub changed_at: Option<i64>,
    /// A newer one that did not pass the trial.
    pub failed: Option<String>,
}

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn engine_versions(&self) -> Result<Vec<EngineVersion>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT engine, version, changed_at, failed FROM engine_versions";
            let mut query = connection.prepare_cached(sql)?;
            let versions = query.query_map([], |row| {
                Ok(EngineVersion {
                    engine: row.get(0)?,
                    version: row.get(1)?,
                    changed_at: row.get(2)?,
                    failed: row.get(3)?,
                })
            })?;
            Ok(versions.collect::<rusqlite::Result<_>>()?)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn keep_engine_version(&self, kept: EngineVersion) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO engine_versions (engine, version, changed_at, failed)
                VALUES (?1, ?2, ?3, ?4) ON CONFLICT (engine) DO UPDATE
                SET version = ?2, changed_at = ?3, failed = ?4";
            let values = params![kept.engine, kept.version, kept.changed_at, kept.failed];
            connection.execute(sql, values)?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn tools_in_day(&self) -> Result<bool, StoreError> {
        self.read(|connection| {
            let sql = "SELECT ifnull((SELECT tools_in_day FROM settings), 1)";
            Ok(connection.query_row(sql, [], |row| row.get(0))?)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_tools_in_day(&self, on: bool) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("UPDATE settings SET tools_in_day = ?1", [on])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}
