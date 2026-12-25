//! How often each linked app is used in a month, and the most the person wants it to be.

use rusqlite::{Connection, params};

use crate::{ConnectorId, PersonId, Store, StoreError};

/// The month of a time in milliseconds, as `?N` says it.
const MONTH: &str = "strftime('%Y-%m', ?2 / 1000, 'unixepoch')";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectorUse {
    pub id: ConnectorId,
    pub name: String,
    /// In the month asked for.
    pub calls: u32,
    pub limit: Option<u32>,
}

impl Store {
    /// Every linked app `person` sees, by name, with how often it was used in the month of `at`.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn connector_uses(
        &self,
        person: PersonId,
        at: i64,
    ) -> Result<Vec<ConnectorUse>, StoreError> {
        self.read(move |connection| {
            // The month is `?2` everywhere it is told.
            let sql = format!(
                "SELECT c.id, c.name, ifnull(u.calls, 0), c.monthly_limit FROM connectors c
                    LEFT JOIN connector_uses u ON u.connector_id = c.id AND u.month = {MONTH}
                WHERE c.owner IS NULL OR c.owner = ?1 ORDER BY c.name, c.id"
            );
            let mut query = connection.prepare_cached(&sql)?;
            let uses = query.query_map(params![person, at], |row| {
                Ok(ConnectorUse {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    calls: row.get(2)?,
                    limit: row.get(3)?,
                })
            })?;
            Ok(uses.collect::<rusqlite::Result<_>>()?)
        })
        .await
    }

    /// Counts one use of a linked app. `false`, counting nothing, when the month reached the
    /// limit the person set.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn use_connector(&self, id: ConnectorId, at: i64) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let sql = format!(
                "INSERT INTO connector_uses (connector_id, month, calls)
                    SELECT c.id, {MONTH}, 1 FROM connectors c
                    WHERE c.id = ?1 AND (c.monthly_limit IS NULL OR c.monthly_limit >
                        ifnull((SELECT calls FROM connector_uses
                            WHERE connector_id = c.id AND month = {MONTH}), 0))
                ON CONFLICT (connector_id, month) DO UPDATE SET calls = calls + 1"
            );
            Ok(connection.prepare_cached(&sql)?.execute(params![id, at])? > 0)
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn limit_connector(
        &self,
        id: ConnectorId,
        limit: Option<u32>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE connectors SET monthly_limit = ?2 WHERE id = ?1";
            match connection.execute(sql, params![id, limit])? {
                0 => Err(StoreError::NotFound("connector")),
                _ => Ok(()),
            }
        };
        self.writer.write(change).await
    }
}
