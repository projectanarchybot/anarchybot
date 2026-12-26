//! The other system a person has told of what ends, and the last calls to it. What queues a call
//! is in the database itself, so that nothing that ends is ever lost.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;

use crate::{PersonId, Sealed, Store, StoreError};

/// The calls shown to a person, and kept.
const LAST_SEEN: u32 = 50;

/// Where a person has it told, and of what.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told {
    pub person: PersonId,
    /// Shown in place of the link, which may carry a key.
    pub host: String,
    pub link: Sealed,
    pub key: Sealed,
    pub routines: bool,
    pub flows: bool,
    pub requests: bool,
}

/// One call to the other system.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TellCall {
    pub id: String,
    /// `routine`, `flow` or `request`.
    pub kind: String,
    pub name: String,
    /// `done`, `failed`, `allowed` or `refused`.
    pub result: String,
    pub at: i64,
    /// `waiting`, `sent` or `failed`.
    pub state: String,
    pub tries: u32,
}

fn told_of(row: &Row<'_>) -> rusqlite::Result<Told> {
    let sealed = |nonce: usize| -> rusqlite::Result<Sealed> {
        Ok(Sealed {
            nonce: row.get(nonce)?,
            value: row.get(nonce + 1)?,
            tail: String::new(),
        })
    };
    Ok(Told {
        person: row.get(0)?,
        host: row.get(1)?,
        link: sealed(2)?,
        key: sealed(4)?,
        routines: row.get(6)?,
        flows: row.get(7)?,
        requests: row.get(8)?,
    })
}

const TOLD: &str = "SELECT person, host, link_nonce, link, key_nonce, key, routines, flows,
    requests FROM tells";

fn call_of(row: &Row<'_>) -> rusqlite::Result<TellCall> {
    Ok(TellCall {
        id: row.get(0)?,
        kind: row.get(1)?,
        name: row.get(2)?,
        result: row.get(3)?,
        at: row.get(4)?,
        state: row.get(5)?,
        tries: row.get(6)?,
    })
}

const CALL: &str = "SELECT id, kind, name, result, at, state, tries FROM tell_calls";

/// Calls past the last ones seen are of no use to anyone.
fn trim(connection: &Connection, person: &PersonId) -> rusqlite::Result<()> {
    let sql = "DELETE FROM tell_calls WHERE person = ?1 AND state <> 'waiting' AND id NOT IN
        (SELECT id FROM tell_calls WHERE person = ?1 ORDER BY at DESC, rowid DESC LIMIT ?2)";
    connection.execute(sql, params![person, LAST_SEEN])?;
    Ok(())
}

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn told(&self, person: PersonId) -> Result<Option<Told>, StoreError> {
        self.read(move |connection| {
            Ok(connection
                .prepare_cached(&format!("{TOLD} WHERE person = ?1"))?
                .query_row([person], told_of)
                .optional()?)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn put_told(&self, told: Told) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO tells (person, host, link_nonce, link, key_nonce, key,
                    routines, flows, requests)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                ON CONFLICT (person) DO UPDATE SET host = ?2, link_nonce = ?3, link = ?4,
                    key_nonce = ?5, key = ?6, routines = ?7, flows = ?8, requests = ?9";
            connection.execute(
                sql,
                params![
                    told.person,
                    told.host,
                    told.link.nonce,
                    told.link.value,
                    told.key.nonce,
                    told.key.value,
                    told.routines,
                    told.flows,
                    told.requests
                ],
            )?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Takes the other system away, with its calls.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_told(&self, person: PersonId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("DELETE FROM tells WHERE person = ?1", [person])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The last calls of a person, the latest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn tell_calls(&self, person: PersonId) -> Result<Vec<TellCall>, StoreError> {
        self.read(move |connection| {
            let sql = format!("{CALL} WHERE person = ?1 ORDER BY at DESC, rowid DESC LIMIT ?2");
            let found = connection
                .prepare_cached(&sql)?
                .query_map(params![person, LAST_SEEN], call_of)?
                .collect::<rusqlite::Result<_>>()?;
            Ok(found)
        })
        .await
    }

    /// The calls whose time came, the oldest first, with where each goes.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn due_calls(&self, now: i64) -> Result<Vec<(TellCall, Told)>, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "{CALL} WHERE state = 'waiting' AND next_at <= ?1 ORDER BY next_at LIMIT 20"
            );
            let mut query = connection.prepare_cached(&sql)?;
            let calls = query
                .query_map([now], call_of)?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let of = format!("{TOLD} WHERE person = (SELECT person FROM tell_calls WHERE id = ?1)");
            let mut query = connection.prepare_cached(&of)?;
            calls
                .into_iter()
                .map(|call| {
                    let told = query.query_row([&call.id], told_of)?;
                    Ok((call, told))
                })
                .collect()
        })
        .await
    }

    /// Keeps how a try went: sent, waiting until `next`, or given up.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn tried_call(
        &self,
        id: String,
        sent: bool,
        next: Option<i64>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let state = match (sent, next) {
                (true, _) => "sent",
                (false, Some(_)) => "waiting",
                (false, None) => "failed",
            };
            let sql = "UPDATE tell_calls SET state = ?2, tries = tries + 1,
                next_at = ifnull(?3, next_at) WHERE id = ?1";
            connection.execute(sql, params![id, state, next])?;
            let sql = "SELECT person FROM tell_calls WHERE id = ?1";
            let person: Option<PersonId> = connection
                .query_row(sql, [&id], |row| row.get(0))
                .optional()?;
            if let Some(person) = person {
                trim(connection, &person)?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Puts a call that ended back in line, with its own id, for the other side to know it.
    ///
    /// # Errors
    ///
    /// Fails when the person has no such call that ended.
    pub async fn send_again(
        &self,
        person: PersonId,
        id: String,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE tell_calls SET state = 'waiting', tries = 0, next_at = ?3
                WHERE id = ?1 AND person = ?2 AND state <> 'waiting'";
            match connection.execute(sql, params![id, person, at])? {
                0 => Err(StoreError::NotFound("call")),
                _ => Ok(()),
            }
        };
        self.writer.write(change).await
    }
}
