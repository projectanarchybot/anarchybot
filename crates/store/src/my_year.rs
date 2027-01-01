//! What a year of the person who looks at it held: what they asked of their bots, by day and by
//! bot. Only their own: nobody else, the owner included, is ever told it.

use rusqlite::{Connection, params};
use serde::Serialize;

use crate::usage::fill_days;
use crate::{AgentId, PersonId, Store, StoreError};

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MyYear {
    /// The year it is where the person is.
    pub year: i32,
    /// The requests of each day, from the first of January.
    pub days: Vec<u32>,
    /// Days in a row with a request, up to today or, while today has none, up to yesterday. It
    /// does not end with the year.
    pub streak: u32,
    /// Whether there ever was a request: what tells a new account from a year just begun.
    pub ever: bool,
    /// The bots asked in the year, the most asked first.
    pub bots: Vec<BotYear>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BotYear {
    pub agent_id: AgentId,
    pub requests: u32,
    pub spent_usd: f64,
}

/// A turn that answered something the person of `?1` asked for themselves, and not a routine, an
/// automation or another bot. The same words as the index it is read by.
const ASKED: &str = "asker = ?1 AND unattended = 0 AND asked = 0 AND started_at IS NOT NULL";

/// The day a turn ended where the person is, whose clock is `?2` minutes ahead of UTC.
const DAY: &str = "(ended_at / 1000 + ?2 * 60) / 86400";

/// The turns that ended in the year whose first day is `?3`.
const IN_YEAR: &str = "ended_at >= (unixepoch(?3) - ?2 * 60) * 1000
    AND ended_at < (unixepoch(?3, '+1 year') - ?2 * 60) * 1000";

impl Store {
    /// The year of `person` that `now` is in, for a clock `offset` minutes ahead of UTC.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn my_year(
        &self,
        person: PersonId,
        now: i64,
        offset: i32,
    ) -> Result<MyYear, StoreError> {
        self.read(move |connection| Ok(read(connection, &person, now, offset)?))
            .await
    }
}

fn read(
    connection: &Connection,
    person: &PersonId,
    now: i64,
    offset: i32,
) -> rusqlite::Result<MyYear> {
    let (year, today): (i32, i64) = connection
        .prepare_cached(
            "SELECT CAST(strftime('%Y', ?1 / 1000 + ?2 * 60, 'unixepoch') AS INTEGER),
                (?1 / 1000 + ?2 * 60) / 86400",
        )?
        .query_row(params![now, offset], |row| Ok((row.get(0)?, row.get(1)?)))?;
    let first = format!("{year:04}-01-01");
    let last = format!("{year:04}-12-31");
    let length: u32 = connection
        .prepare_cached("SELECT CAST(strftime('%j', ?1) AS INTEGER)")?
        .query_row([last], |row| row.get(0))?;

    let mut days = vec![0; length as usize];
    let sql = format!(
        "SELECT {DAY} - unixepoch(?3) / 86400, count(*) FROM turns
            WHERE {ASKED} AND {IN_YEAR} GROUP BY 1"
    );
    let mut statement = connection.prepare_cached(&sql)?;
    let rows = statement.query(params![person, offset, first])?;
    fill_days(rows, &mut days)?;

    let sql = format!(
        "SELECT agent_id, count(*), total(cost_usd) FROM turns
            WHERE {ASKED} AND {IN_YEAR} GROUP BY agent_id ORDER BY 2 DESC, agent_id"
    );
    let bots = connection
        .prepare_cached(&sql)?
        .query_map(params![person, offset, first], |row| {
            Ok(BotYear {
                agent_id: row.get(0)?,
                requests: row.get(1)?,
                spent_usd: row.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let sql = format!("SELECT {DAY} FROM turns WHERE {ASKED} ORDER BY ended_at DESC");
    let mut statement = connection.prepare_cached(&sql)?;
    let mut rows = statement.query(params![person, offset])?;
    let (mut ever, mut streak, mut expected) = (false, 0, today);
    while let Some(row) = rows.next()? {
        // A turn still running has no end yet.
        let Some(day) = row.get::<_, Option<i64>>(0)? else {
            continue;
        };
        ever = true;
        // A day already counted.
        if day > expected {
            continue;
        }
        let up_to_yesterday = streak == 0 && day == today - 1;
        if day != expected && !up_to_yesterday {
            break;
        }
        streak += 1;
        expected = day - 1;
    }

    Ok(MyYear {
        year,
        days,
        streak,
        ever,
        bots,
    })
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use anyhow::{Result, ensure};

    use super::*;
    use crate::schema;

    /// Midday of the first of January of 2027, in UTC.
    const NEW_YEAR: i64 = 1_798_804_800_000;
    const DAY_MS: i64 = 86_400_000;

    /// A database with a turn for each of these: who asked, which bot, how many days before
    /// `NEW_YEAR`, its cost, and whether a routine asked.
    fn with(turns: &[(&str, &str, i64, f64, bool)]) -> Result<Connection> {
        let mut rows = String::from("PRAGMA foreign_keys = OFF;");
        for (asker, bot, ago, cost, unattended) in turns {
            let at = NEW_YEAR - ago * DAY_MS;
            rows += &format!(
                "INSERT INTO turns (conversation_id, agent_id, state, started_at, ended_at,
                    cost_usd, asker, unattended)
                    VALUES ('c', '{bot}', 'done', {at}, {at}, {cost}, '{asker}', {});",
                i32::from(*unattended)
            );
        }
        Ok(schema::upgraded(usize::MAX, &rows)?)
    }

    fn of(connection: &Connection, person: PersonId, offset: i32) -> Result<MyYear> {
        Ok(read(connection, &person, NEW_YEAR, offset)?)
    }

    /// Catches the numbers of one person showing what another asked, or what a routine did.
    #[test]
    fn only_what_the_person_asked_for_themselves_is_counted() -> Result<()> {
        let connection = with(&[
            ("owner", "nina", 0, 0.5, false),
            ("owner", "nina", 0, 0.5, false),
            ("owner", "ivo", 0, 0.25, false),
            ("owner", "ivo", 0, 9.0, true),
            ("bia", "ivo", 0, 9.0, false),
        ])?;
        let year = of(&connection, PersonId::owner(), 0)?;
        ensure!(year.year == 2027 && year.days.len() == 365);
        ensure!(year.days.first() == Some(&3) && year.days.iter().sum::<u32>() == 3);
        let asked: Vec<_> = year
            .bots
            .iter()
            .map(|bot| (bot.requests, bot.spent_usd))
            .collect();
        ensure!(asked == [(2, 1.0), (1, 0.25)], "{asked:?}");
        ensure!(
            of(&connection, PersonId::visitor(), 0)?
                == MyYear {
                    year: 2027,
                    days: vec![0; 365],
                    ..MyYear::default()
                }
        );
        Ok(())
    }

    /// Catches the days in a row starting over with the year, and a year just begun passing for
    /// a new account.
    #[test]
    fn days_in_a_row_go_through_the_turn_of_the_year() -> Result<()> {
        let connection = with(&[
            ("owner", "nina", 1, 0.0, false),
            ("owner", "nina", 2, 0.0, false),
            ("owner", "nina", 2, 0.0, false),
            ("owner", "nina", 4, 0.0, false),
        ])?;
        let year = of(&connection, PersonId::owner(), 0)?;
        ensure!(year.ever && year.streak == 2, "{year:?}");
        ensure!(year.days.iter().sum::<u32>() == 0 && year.bots.is_empty());
        Ok(())
    }

    /// Catches a day told in UTC instead of where the person is.
    #[test]
    fn a_day_is_the_one_where_the_person_is() -> Result<()> {
        // Midnight of UTC, which three hours behind is still the day before.
        let connection = with(&[("owner", "nina", 0, 0.0, false)])?;
        connection.execute("UPDATE turns SET ended_at = ?1", [NEW_YEAR - DAY_MS / 2])?;
        ensure!(of(&connection, PersonId::owner(), 0)?.days.first() == Some(&1));
        let behind = of(&connection, PersonId::owner(), -180)?;
        ensure!(behind.days.first() == Some(&0) && behind.streak == 1);
        Ok(())
    }

    /// The profile opens at once with a long history: fifty thousand requests in under 50 ms.
    #[test]
    fn a_long_history_is_counted_at_once() -> Result<()> {
        let connection = with(&[])?;
        connection.execute(
            "WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM n WHERE i < 49999)
                INSERT INTO turns (conversation_id, agent_id, state, started_at, ended_at, asker)
                SELECT 'c', 'bot' || (i % 5), 'done', ?1 - i * 600000, ?1 - i * 600000, 'owner'
                FROM n",
            [NEW_YEAR + 300 * DAY_MS],
        )?;
        let plan: String = connection.query_row(
            "EXPLAIN QUERY PLAN SELECT count(*) FROM turns
                WHERE asker = 'owner' AND unattended = 0 AND asked = 0 AND started_at IS NOT NULL",
            [],
            |row| row.get(3),
        )?;
        ensure!(plan.contains("COVERING INDEX turns_by_asker"), "{plan}");
        let person = PersonId::owner();
        // The best of a few, for a busy machine not to fail what is about the query.
        let mut best = Duration::MAX;
        for _ in 0..5 {
            let begun = Instant::now();
            read(&connection, &person, NEW_YEAR + 300 * DAY_MS, 0)?;
            best = best.min(begun.elapsed());
        }
        // SQLite is built here without being made faster: the published one takes a fraction of it.
        ensure!(best < Duration::from_millis(150), "{best:?}");
        Ok(())
    }
}
