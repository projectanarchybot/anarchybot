//! What is watched: a routine with a memory of what it last saw, so that only a change is told.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::{PersonId, RoutineId, Store, StoreError, TurnId};

/// Things told before that are remembered of a watch of news.
const MOST_TOLD: usize = 60;

/// An amount of money, in hundredths.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Price {
    pub cents: i64,
    /// Three letters, as `BRL`.
    pub currency: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WatchKind {
    /// The price asked at an address.
    Price,
    /// What an address says of something.
    Page,
    /// What is new of what the person likes, searched by the bot.
    News,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Watch {
    pub kind: WatchKind,
    /// Words near which the page is read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look_for: Option<String>,
    /// A price is only told under this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub below: Option<Price>,
    /// What is watched, as a sentence begins with it: "A passagem".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    /// What tells it apart, in a few words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// Why an address could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Trouble {
    /// The site did not let it in.
    Refused,
    /// The page is no longer there.
    Gone,
    Unanswered,
    /// It answered without the price or the words looked for.
    Missing,
}

/// What the last looks of a watch found.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct WatchState {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price: Option<Price>,
    /// Tells one reading of a page from another.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mark: Option<String>,
    /// When it was last read.
    pub looked: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changed: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trouble: Option<Trouble>,
    /// Looks in a row that could not read it.
    pub failures: u8,
    /// What news was already told.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub told: Vec<String>,
}

/// A change of what is watched, as the card under the answer shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct News {
    pub routine_id: RoutineId,
    pub name: String,
    pub watch: Watch,
    pub address: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<Price>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<Price>,
    /// When the value before was last seen.
    pub before_at: i64,
}

pub(crate) fn news_in(connection: &Connection, turn: TurnId) -> rusqlite::Result<Option<News>> {
    let sql = "SELECT news FROM routine_runs WHERE turn = ?1 AND news IS NOT NULL";
    connection
        .prepare_cached(sql)?
        .query_row([turn.0], |row| row.get(0))
        .optional()
}

/// A page or a price a person watches, for an automation to choose it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Watched {
    pub id: RoutineId,
    pub name: String,
    pub kind: String,
}

impl Store {
    /// The pages and prices a person watches, by name.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn watched(&self, person: PersonId) -> Result<Vec<Watched>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT id, name, watch ->> 'kind' FROM routines
                WHERE person_id = ?1 AND watch IS NOT NULL ORDER BY name";
            Ok(connection
                .prepare_cached(sql)?
                .query_map([person], |row| {
                    Ok(Watched {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        kind: row.get(2)?,
                    })
                })?
                .collect::<Result<_, _>>()?)
        })
        .await
    }

    /// How many watches a person has, not counting `except`.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn watches_of(&self, person: PersonId, except: RoutineId) -> Result<u32, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT count(*) FROM routines
                WHERE person_id = ?1 AND id <> ?2 AND watch IS NOT NULL";
            Ok(connection.query_row(sql, params![person, except], |row| row.get(0))?)
        })
        .await
    }

    /// The change that began the run of a turn.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn news_of(&self, turn: TurnId) -> Result<Option<News>, StoreError> {
        self.read(move |connection| Ok(news_in(connection, turn)?))
            .await
    }

    /// Remembers what the watch of news that ran in `turn` has told, so that it is not told again.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn keep_told(&self, turn: TurnId, told: Vec<String>) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT w.id, w.check_seen FROM routines w
                JOIN routine_runs r ON r.routine_id = w.id
                WHERE r.turn = ?1 AND w.watch ->> 'kind' = 'news'";
            let found: Option<(RoutineId, Option<WatchState>)> = connection
                .query_row(sql, [turn.0], |row| Ok((row.get(0)?, row.get(1)?)))
                .optional()?;
            let Some((id, state)) = found else {
                return Ok(());
            };
            let mut state = state.unwrap_or_default();
            state.told.extend(told);
            let older = state.told.len().saturating_sub(MOST_TOLD);
            state.told.drain(..older);
            // Only strings and numbers, which always become JSON.
            let state = serde_json::to_string(&state).unwrap_or_default();
            let sql = "UPDATE routines SET check_seen = ?2 WHERE id = ?1";
            connection.execute(sql, params![id, state])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}
