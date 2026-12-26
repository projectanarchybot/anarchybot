//! Who called the address of a routine, and what was done with each call.

use rusqlite::{Connection, params};
use serde::Serialize;

use crate::{CallOutcome, RoutineId, Store, StoreError};

/// The calls kept of each routine, and for how long.
const KEPT: u32 = 100;
const KEPT_FOR: i64 = 30 * 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoutineCall {
    pub at: i64,
    pub outcome: CallOutcome,
    /// The id the caller gave the call, when it proved who it was.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delivery: Option<String>,
}

impl Store {
    /// Notes a call, and lets go of the oldest ones.
    ///
    /// # Errors
    ///
    /// Fails when there is no such routine, or the database cannot be written.
    pub async fn note_call(&self, id: RoutineId, call: RoutineCall) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO routine_calls (routine_id, at, outcome, delivery)
                VALUES (?1, ?2, ?3, ?4)";
            connection.execute(sql, params![id, call.at, call.outcome, call.delivery])?;
            let sql = "DELETE FROM routine_calls WHERE routine_id = ?1 AND (at < ?2 OR rowid IN
                (SELECT rowid FROM routine_calls WHERE routine_id = ?1
                    ORDER BY rowid DESC LIMIT -1 OFFSET ?3))";
            connection.execute(sql, params![id, call.at - KEPT_FOR, KEPT])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The calls of the last days, the latest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn routine_calls(
        &self,
        id: RoutineId,
        now: i64,
    ) -> Result<Vec<RoutineCall>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT at, outcome, delivery FROM routine_calls
                WHERE routine_id = ?1 AND at >= ?2 ORDER BY rowid DESC LIMIT ?3";
            let calls = connection
                .prepare_cached(sql)?
                .query_map(params![id, now - KEPT_FOR, KEPT], |row| {
                    Ok(RoutineCall {
                        at: row.get(0)?,
                        outcome: row.get(1)?,
                        delivery: row.get(2)?,
                    })
                })?
                .collect::<rusqlite::Result<_>>()?;
            Ok(calls)
        })
        .await
    }
}
