//! A bot at the site of a person: its desk, what it spends and the talk of each visitor, which
//! no bot of the person ever reads.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;

use crate::{AgentId, PersonId, Store, StoreError};

/// A talk is shown and read as far back as this.
const MOST_SAID: u32 = 200;
/// The visitors of a desk shown to its person, the latest first.
const MOST_VISITS: u32 = 100;

/// The desk of a bot at a site.
#[derive(Debug, Clone, PartialEq)]
pub struct Desk {
    pub agent: AgentId,
    pub person: PersonId,
    pub live: bool,
    /// The host of the site, the only place the window may be shown.
    pub site: String,
    pub document: Option<String>,
    pub daily_usd: f64,
    pub token: String,
}

/// Who wrote a line of the talk of a visitor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Speaker {
    Visitor,
    Bot,
    Person,
}

impl Speaker {
    const fn written(self) -> &'static str {
        match self {
            Self::Visitor => "visitor",
            Self::Bot => "bot",
            Self::Person => "person",
        }
    }

    fn read(written: &str) -> Self {
        match written {
            "bot" => Self::Bot,
            "person" => Self::Person,
            _ => Self::Visitor,
        }
    }
}

/// One line of the talk of a visitor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SiteLine {
    pub who: Speaker,
    pub text: String,
    pub at: i64,
}

/// A visitor as the person of the desk sees them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Visiting {
    pub id: String,
    pub started_at: i64,
    pub said_at: i64,
    pub wants_person: bool,
    /// The last thing the visitor wrote.
    pub last: String,
    /// Whether the last line of the talk is not of the visitor.
    pub answered: bool,
}

fn desk_of(row: &Row<'_>) -> rusqlite::Result<Desk> {
    Ok(Desk {
        agent: row.get(0)?,
        person: row.get(1)?,
        live: row.get(2)?,
        site: row.get(3)?,
        document: row.get(4)?,
        daily_usd: row.get(5)?,
        token: row.get(6)?,
    })
}

const DESK: &str = "SELECT d.agent, d.person, d.live, d.site, d.document, d.daily_usd, d.token
    FROM site_desks d JOIN agents a ON a.id = d.agent AND a.removed_at IS NULL";

fn one_desk(connection: &Connection, condition: &str, by: &str) -> rusqlite::Result<Option<Desk>> {
    connection
        .prepare_cached(&format!("{DESK} WHERE {condition}"))?
        .query_row([by], desk_of)
        .optional()
}

impl Store {
    /// The desk of a bot, when it has one and was not removed.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn desk(&self, agent: AgentId) -> Result<Option<Desk>, StoreError> {
        self.read(move |connection| Ok(one_desk(connection, "d.agent = ?1", agent.as_str())?))
            .await
    }

    /// The desk a window names, while it is on.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn desk_at(&self, token: String) -> Result<Option<Desk>, StoreError> {
        self.read(move |connection| Ok(one_desk(connection, "d.token = ?1 AND d.live", &token)?))
            .await
    }

    /// Makes or changes a desk. One that is there keeps its token.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn put_desk(&self, desk: Desk) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql =
                "INSERT INTO site_desks (agent, person, live, site, document, daily_usd, token)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                ON CONFLICT (agent) DO UPDATE SET person = ?2, live = ?3, site = ?4, document = ?5,
                    daily_usd = ?6";
            connection.execute(
                sql,
                params![
                    desk.agent,
                    desk.person,
                    desk.live,
                    desk.site,
                    desk.document,
                    desk.daily_usd,
                    desk.token
                ],
            )?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// What a desk spent on a day.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn desk_spent(&self, agent: AgentId, day: i64) -> Result<(f64, u32), StoreError> {
        self.read(move |connection| {
            let sql = "SELECT usd, asked FROM site_days WHERE agent = ?1 AND day = ?2";
            let spent = connection
                .prepare_cached(sql)?
                .query_row(params![agent, day], |row| Ok((row.get(0)?, row.get(1)?)))
                .optional()?;
            Ok(spent.unwrap_or_default())
        })
        .await
    }

    /// Counts one answer of a desk. Only the days that may still matter are kept.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn count_desk(&self, agent: AgentId, day: i64, usd: f64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO site_days (agent, day, usd, asked) VALUES (?1, ?2, ?3, 1)
                ON CONFLICT (agent, day) DO UPDATE SET usd = usd + ?3, asked = asked + 1";
            connection.execute(sql, params![agent, day, usd])?;
            let sql = "DELETE FROM site_days WHERE agent = ?1 AND day < ?2";
            connection.execute(sql, params![agent, day - 31])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Writes a line of a talk, which begins with the first one.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written, or the visit is of another desk.
    pub async fn say_at_desk(
        &self,
        agent: AgentId,
        visit: String,
        who: Speaker,
        text: String,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql =
                "INSERT INTO site_visits (id, agent, started_at, said_at) VALUES (?1, ?2, ?3, ?3)
                ON CONFLICT (id) DO UPDATE SET said_at = ?3 WHERE agent = ?2";
            if connection.execute(sql, params![visit, agent, at])? == 0 {
                return Err(StoreError::NotFound("visit"));
            }
            // Who answered is no longer waited for.
            if who == Speaker::Person {
                let sql = "UPDATE site_visits SET wants_person = 0 WHERE id = ?1";
                connection.execute(sql, [&visit])?;
            }
            let sql = "INSERT INTO site_says (visit, who, text, at) VALUES (?1, ?2, ?3, ?4)";
            connection.execute(sql, params![visit, who.written(), text, at])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The talk of a visit of a desk, the oldest first. `None` when there is no such visit.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn talk_at_desk(
        &self,
        agent: AgentId,
        visit: String,
    ) -> Result<Option<Vec<SiteLine>>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM site_visits WHERE id = ?1 AND agent = ?2)";
            let there: bool = connection
                .prepare_cached(sql)?
                .query_row(params![visit, agent], |row| row.get(0))?;
            if !there {
                return Ok(None);
            }
            let sql = "SELECT who, text, at FROM (SELECT seq, who, text, at FROM site_says
                WHERE visit = ?1 ORDER BY seq DESC LIMIT ?2) ORDER BY seq";
            let lines = connection
                .prepare_cached(sql)?
                .query_map(params![visit, MOST_SAID], |row| {
                    let who: String = row.get(0)?;
                    Ok(SiteLine {
                        who: Speaker::read(&who),
                        text: row.get(1)?,
                        at: row.get(2)?,
                    })
                })?
                .collect::<rusqlite::Result<_>>()?;
            Ok(Some(lines))
        })
        .await
    }

    /// The visitors of a desk, the latest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn visitors_of(&self, agent: AgentId) -> Result<Vec<Visiting>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT v.id, v.started_at, v.said_at, v.wants_person,
                    ifnull((SELECT text FROM site_says WHERE visit = v.id AND who = 'visitor'
                        ORDER BY seq DESC LIMIT 1), ''),
                    ifnull((SELECT who <> 'visitor' FROM site_says WHERE visit = v.id
                        ORDER BY seq DESC LIMIT 1), 0)
                FROM site_visits v WHERE v.agent = ?1 ORDER BY v.said_at DESC LIMIT ?2";
            let found = connection
                .prepare_cached(sql)?
                .query_map(params![agent, MOST_VISITS], |row| {
                    Ok(Visiting {
                        id: row.get(0)?,
                        started_at: row.get(1)?,
                        said_at: row.get(2)?,
                        wants_person: row.get(3)?,
                        last: row.get(4)?,
                        answered: row.get(5)?,
                    })
                })?
                .collect::<rusqlite::Result<_>>()?;
            Ok(found)
        })
        .await
    }

    /// Marks that a visitor asked for a person. Says whether it was not asked already.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn want_person(&self, agent: AgentId, visit: String) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE site_visits SET wants_person = 1
                WHERE id = ?1 AND agent = ?2 AND NOT wants_person";
            Ok(connection.execute(sql, params![visit, agent])? > 0)
        };
        self.writer.write(change).await
    }

    /// Forgets the talks nobody wrote in since `before`.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn forget_visits(&self, before: i64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("DELETE FROM site_visits WHERE said_at < ?1", [before])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}
