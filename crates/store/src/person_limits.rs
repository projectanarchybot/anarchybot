//! What each person may spend in a month, and what they spent. The owner has no limit of their
//! own: they are never shut out of their own house.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::{PersonId, Store, StoreError, asker, spending::Over};

/// The month of a moment, as the first millisecond of it, in UTC as every limit is.
const MONTH: &str = "unixepoch(?1 / 1000, 'unixepoch', 'start of month') * 1000";

/// What one person used of the month.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonUse {
    pub id: PersonId,
    /// Empty for the owner while they wrote none.
    pub name: String,
    pub used_usd: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit_usd: Option<f64>,
    /// Who has no limit to be given.
    pub owner: bool,
}

impl Store {
    /// The month of each person who is in.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn people_use(&self, at: i64) -> Result<Vec<PersonUse>, StoreError> {
        let mask = self.mask();
        self.read(move |connection| {
            let sql = format!(
                "SELECT p.id, p.name, ifnull((SELECT sum(cost_usd) FROM turns
                        WHERE asker = p.id AND ended_at >= {MONTH}), 0.0),
                    l.month_usd, p.role = 'owner'
                FROM people p LEFT JOIN person_limits l ON l.person = p.id
                WHERE p.removed_at IS NULL ORDER BY p.joined_at, p.id"
            );
            let mut people = connection
                .prepare_cached(&sql)?
                .query_map([at], |row| {
                    Ok(PersonUse {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        used_usd: row.get(2)?,
                        limit_usd: row.get(3)?,
                        owner: row.get(4)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            for one in &mut people {
                mask.hide(&mut one.name);
            }
            Ok(people)
        })
        .await
    }

    /// Gives a person a limit for the month, or takes it away.
    ///
    /// # Errors
    ///
    /// Fails for the owner, who has none, and for who is not in.
    pub async fn set_person_limit(
        &self,
        id: PersonId,
        limit_usd: Option<f64>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM people
                WHERE id = ?1 AND role <> 'owner' AND removed_at IS NULL)";
            if !connection.query_row(sql, [&id], |row| row.get::<_, bool>(0))? {
                return Err(StoreError::NotFound("person"));
            }
            match limit_usd {
                Some(limit) => {
                    let sql = "INSERT INTO person_limits (person, month_usd) VALUES (?1, ?2)
                        ON CONFLICT (person) DO UPDATE SET month_usd = ?2, told = 0";
                    connection.execute(sql, params![id, limit])?;
                }
                None => {
                    connection.execute("DELETE FROM person_limits WHERE person = ?1", [&id])?;
                }
            }
            Ok(())
        };
        self.writer.write(change).await
    }
}

/// The limit of its own that keeps what `asker` asks from starting.
pub(crate) fn over(
    connection: &Connection,
    asker: &str,
    at: i64,
) -> rusqlite::Result<Option<Over>> {
    if asker == asker::NOBODY {
        return Ok(None);
    }
    let sql = format!(
        "SELECT l.month_usd, ifnull(sum(t.cost_usd), 0.0),
                ifnull(max(t.cost_estimated AND t.cost_usd > 0), 0)
            FROM person_limits l LEFT JOIN turns t
                ON t.asker = l.person AND t.ended_at >= {MONTH}
            WHERE l.person = ?2 GROUP BY l.person"
    );
    let found = connection
        .prepare_cached(&sql)?
        .query_row(params![at, asker], |row| {
            Ok(Over {
                limit_usd: row.get(0)?,
                used_usd: row.get(1)?,
                estimated: row.get(2)?,
                of_all: false,
                of_day: false,
                of_person: true,
            })
        })
        .optional()?;
    Ok(found.filter(|over| over.used_usd >= over.limit_usd))
}

/// [`over`] of whoever a turn was asked by.
pub(crate) fn over_of_turn(
    connection: &Connection,
    turn: i64,
    at: i64,
) -> rusqlite::Result<Option<Over>> {
    let sql = "SELECT ifnull(asker, '') FROM turns WHERE id = ?1";
    let asked: Option<String> = connection
        .prepare_cached(sql)?
        .query_row([turn], |row| row.get(0))
        .optional()?;
    over(connection, &asked.unwrap_or_default(), at)
}

/// Who reached their limit and was not yet said to have this month, which is noted here.
pub(crate) fn first_time(
    connection: &Connection,
    turn: i64,
    at: i64,
) -> rusqlite::Result<Option<PersonId>> {
    let sql = format!(
        "UPDATE person_limits SET told = {MONTH}
            WHERE person = (SELECT asker FROM turns WHERE id = ?2) AND told <> {MONTH}
            RETURNING person"
    );
    connection
        .prepare_cached(&sql)?
        .query_row(params![at, turn], |row| row.get(0))
        .optional()
}
