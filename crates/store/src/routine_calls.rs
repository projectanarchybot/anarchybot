//! Who called the address of a routine, and what was done with each call.

use rusqlite::{Connection, params};
use serde::Serialize;

use crate::{CallOutcome, RoutineId, Store, StoreError};

/// The calls kept of each routine, and for how long.
const KEPT: u32 = 100;
const KEPT_FOR: i64 = 30 * 24 * 60 * 60 * 1000;
/// Anybody who knows the path of an address can be refused by it, so the refusals of who showed no
/// right secret have a room of their own: they push no other call out.
const KEPT_UNPROVEN: u32 = 10;
/// One such refusal of a kind is noted so often, however many come.
const UNPROVEN_EVERY: i64 = 60 * 1000;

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
    /// Notes a call, and lets go of the oldest ones. Says whether it was noted: a refusal of who
    /// has no secret that comes right after another of its kind is not.
    ///
    /// # Errors
    ///
    /// Fails when there is no such routine, or the database cannot be written.
    pub async fn note_call(&self, id: RoutineId, call: RoutineCall) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| Ok(note(connection, &id, &call)?);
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
        self.read(move |connection| Ok(latest(connection, &id, now)?))
            .await
    }
}

fn note(connection: &Connection, id: &RoutineId, call: &RoutineCall) -> rusqlite::Result<bool> {
    let unproven = matches!(
        call.outcome,
        CallOutcome::NoProof | CallOutcome::WrongSecret
    );
    if unproven {
        let sql = "SELECT EXISTS (SELECT 1 FROM routine_calls
            WHERE routine_id = ?1 AND outcome = ?2 AND at > ?3)";
        let since = call.at - UNPROVEN_EVERY;
        if connection.query_row(sql, params![id, call.outcome, since], |row| row.get(0))? {
            return Ok(false);
        }
    }
    let sql = "INSERT INTO routine_calls (routine_id, at, outcome, delivery)
        VALUES (?1, ?2, ?3, ?4)";
    connection.execute(sql, params![id, call.at, call.outcome, call.delivery])?;
    // Each of the two kinds lets go of its own oldest.
    let sql = "DELETE FROM routine_calls WHERE routine_id = ?1 AND (at < ?2 OR rowid IN
        (SELECT rowid FROM routine_calls
            WHERE routine_id = ?1 AND (outcome IN ('noProof', 'wrongSecret')) = ?4
            ORDER BY rowid DESC LIMIT -1 OFFSET ?3))";
    let room = if unproven { KEPT_UNPROVEN } else { KEPT };
    connection.execute(sql, params![id, call.at - KEPT_FOR, room, unproven])?;
    Ok(true)
}

fn latest(connection: &Connection, id: &RoutineId, now: i64) -> rusqlite::Result<Vec<RoutineCall>> {
    let sql = "SELECT at, outcome, delivery FROM routine_calls
        WHERE routine_id = ?1 AND at >= ?2 ORDER BY rowid DESC";
    connection
        .prepare_cached(sql)?
        .query_map(params![id, now - KEPT_FOR], |row| {
            Ok(RoutineCall {
                at: row.get(0)?,
                outcome: row.get(1)?,
                delivery: row.get(2)?,
            })
        })?
        .collect()
}

#[cfg(test)]
mod tests {
    use anyhow::Result;

    use super::*;
    use crate::schema;

    /// The calls alone are looked at: no routine has to be there.
    fn database() -> Result<Connection> {
        let connection = schema::upgraded(0, "")?;
        connection.execute_batch("PRAGMA foreign_keys = OFF")?;
        Ok(connection)
    }

    fn call(at: i64, outcome: CallOutcome) -> RoutineCall {
        RoutineCall {
            at,
            outcome,
            delivery: None,
        }
    }

    #[test]
    fn the_last_hundred_calls_of_thirty_days_are_kept() -> Result<()> {
        let connection = database()?;
        let id = RoutineId::random();
        for at in 1..=105 {
            note(&connection, &id, &call(at, CallOutcome::Ran))?;
        }
        let calls = latest(&connection, &id, 105)?;
        let ends = [calls.first(), calls.last()].map(|call| call.map(|call| call.at));
        assert_eq!((calls.len(), ends), (100, [Some(105), Some(6)]));

        // Thirty days on, only what came within them.
        assert_eq!(latest(&connection, &id, 100 + KEPT_FOR)?.len(), 6);
        note(&connection, &id, &call(106 + KEPT_FOR, CallOutcome::Ran))?;
        assert_eq!(latest(&connection, &id, 106 + KEPT_FOR)?.len(), 1);
        Ok(())
    }

    #[test]
    fn who_has_no_secret_pushes_out_no_call_and_is_noted_once_in_a_while() -> Result<()> {
        let connection = database()?;
        let id = RoutineId::random();
        for at in 1..=100 {
            note(&connection, &id, &call(at, CallOutcome::Ran))?;
        }
        let mut noted = 0;
        // One a second for an hour.
        for second in 1..=3600 {
            let refused = call(second * 1000, CallOutcome::WrongSecret);
            noted += usize::from(note(&connection, &id, &refused)?);
        }
        assert_eq!(noted, 60);

        let calls = latest(&connection, &id, 3_600_000)?;
        let ran = calls.iter().filter(|call| call.outcome == CallOutcome::Ran);
        assert_eq!((ran.count(), calls.len()), (100, 110));
        Ok(())
    }
}
