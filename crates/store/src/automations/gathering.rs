//! What waits to be fired: the events an automation joins into one run, and the days by which
//! something had to happen.

use rusqlite::{Connection, params};
use serde_json::{Map, Value};

use super::{Automation, Pending, one, pending};
use crate::{
    AutomationId, Gather, PersonId, Store, StoreError,
    items::{json, written},
};

/// An automation with events that wait to be run together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gathering {
    pub automation: AutomationId,
    pub person_id: PersonId,
    pub gather: Gather,
    /// When the first of them came.
    pub first_at: i64,
}

/// An automation that waits to see whether something does not happen.
#[derive(Debug, Clone, PartialEq)]
pub struct Expecting {
    pub automation: Automation,
    /// When it was turned on.
    pub since: i64,
    /// The latest day already looked at.
    pub through: i64,
}

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn gathering(&self) -> Result<Vec<Gathering>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT a.id, a.person_id, a.gather, min(r.at)
                FROM automations a JOIN automation_runs r
                    ON r.automation = a.id AND r.state = 'pending'
                WHERE a.enabled AND a.gather IS NOT NULL GROUP BY a.id";
            Ok(connection
                .prepare_cached(sql)?
                .query_map([], |row| {
                    Ok(Gathering {
                        automation: row.get(0)?,
                        person_id: row.get(1)?,
                        gather: row.get(2)?,
                        first_at: row.get(3)?,
                    })
                })?
                .collect::<Result<_, _>>()?)
        })
        .await
    }

    /// All the events of an automation that wait, the oldest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn gathered(&self, id: AutomationId) -> Result<Vec<Pending>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT seq, automation, data FROM automation_runs
                WHERE automation = ?1 AND state = 'pending' ORDER BY seq";
            pending(connection, sql, [&id])
        })
        .await
    }

    /// The automations that are on and tell of what did not happen.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn expecting(&self) -> Result<Vec<Expecting>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT id, since, ifnull(missed_through, 0) FROM automations
                WHERE enabled AND missing IS NOT NULL";
            let found = connection
                .prepare_cached(sql)?
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
                .collect::<rusqlite::Result<Vec<(AutomationId, i64, i64)>>>()?;
            found
                .into_iter()
                .map(|(id, since, through)| {
                    Ok(Expecting {
                        automation: one(connection, &id)?,
                        since,
                        through,
                    })
                })
                .collect()
        })
        .await
    }

    /// Settles a day by which something had to happen, once: with `data`, it did not, and that is
    /// noted to be run.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn settle_day(
        &self,
        id: AutomationId,
        day: i64,
        data: Option<Map<String, Value>>,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE automations SET missed_through = ?2
                WHERE id = ?1 AND enabled AND ifnull(missed_through, 0) < ?2";
            if connection.execute(sql, params![id, day])? == 0 {
                return Ok(());
            }
            let Some(data) = data else {
                return Ok(());
            };
            let sql = "INSERT OR IGNORE INTO automation_runs
                (automation, at, state, data, chain, key)
                VALUES (?1, ?2, 'pending', ?3, ?4, ?5)";
            connection.prepare_cached(sql)?.execute(params![
                id,
                at,
                written(&data),
                written(&[id.to_string()]),
                format!("missing:{day}")
            ])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}

/// Counts the other events of a run as part of it. What led to each of them led to the run, so
/// that it wakes none of them again.
pub(super) fn join(connection: &Connection, seq: i64, joined: &[i64]) -> rusqlite::Result<()> {
    if joined.is_empty() {
        return Ok(());
    }
    let sql = "SELECT chain FROM automation_runs WHERE seq = ?1";
    let mut read = connection.prepare_cached(sql)?;
    let mut chain_of = |seq: i64| -> rusqlite::Result<Vec<String>> {
        Ok(read
            .query_row([seq], |row| json(row, 0))?
            .unwrap_or_default())
    };
    let mut chain = chain_of(seq)?;
    let sql = "UPDATE automation_runs SET state = 'joined' WHERE seq = ?1 AND state = 'pending'";
    let mut mark = connection.prepare_cached(sql)?;
    for &other in joined {
        for led in chain_of(other)? {
            if !chain.contains(&led) {
                chain.push(led);
            }
        }
        mark.execute([other])?;
    }
    let sql = "UPDATE automation_runs SET chain = ?2 WHERE seq = ?1";
    connection.execute(sql, params![seq, written(&chain)])?;
    Ok(())
}
