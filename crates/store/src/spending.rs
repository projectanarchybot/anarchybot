//! What was spent this month, and what may be. A month is the calendar month in UTC.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{AgentId, Sight, Store, StoreError};

/// What a turn has to be to count for who is shown, bound as `?{at}`: theirs. Without a person,
/// any.
pub(crate) fn counted(at: u32) -> String {
    format!("(?{at} IS NULL OR asker = ?{at})")
}

/// The rows of `spent` of who is shown, bound as `?{at}`. What no turn holds is nobody's.
pub(crate) fn spent(at: u32) -> String {
    format!(
        "(SELECT started_at, ended_at, agent_id, cost_usd, cost_estimated FROM turns WHERE {}
            UNION ALL
            SELECT ended_at, ended_at, NULL, cost_usd, cost_estimated FROM assemblies
                WHERE ?{at} IS NULL)",
        counted(at)
    )
}

/// The turns that ended in the month of a time.
const THIS_MONTH: &str = "ended_at >= unixepoch(?1 / 1000, 'unixepoch', 'start of month') * 1000";
/// The turns that ended in the day of a time, which is the day in UTC, as the month is.
const TODAY: &str = "ended_at >= unixepoch(?1 / 1000, 'unixepoch', 'start of day') * 1000";

/// A limit that was reached.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Over {
    pub used_usd: f64,
    pub limit_usd: f64,
    /// The limit of the whole workspace, not of the agent.
    pub of_all: bool,
    /// Part of what was used is an estimate.
    pub estimated: bool,
    /// The limit of a day, not of the month.
    pub of_day: bool,
    /// The limit of the person who asked, not of the agent nor of all.
    pub of_person: bool,
}

/// The month so far.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Spending {
    pub used_usd: f64,
    pub limit_usd: Option<f64>,
    /// What each agent that spent something spent.
    pub agents: Vec<AgentSpending>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AgentSpending {
    pub agent_id: AgentId,
    pub used_usd: f64,
    /// Part of it is an estimate.
    pub estimated: bool,
}

impl Store {
    /// The month so far, of one person or, without one, of all.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn spending(&self, at: i64, sight: Sight) -> Result<Spending, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "SELECT agent_id, sum(cost_usd), max(cost_estimated) FROM {}
                    WHERE {THIS_MONTH} AND cost_usd > 0 GROUP BY agent_id",
                spent(2)
            );
            let mut used_usd = 0.0;
            let mut agents = Vec::new();
            let mut query = connection.prepare_cached(&sql)?;
            let mut rows = query.query(params![at, sight])?;
            while let Some(row) = rows.next()? {
                let cost: f64 = row.get(1)?;
                used_usd += cost;
                // Assembling a team costs, and is no agent's.
                if let Some(agent_id) = row.get(0)? {
                    agents.push(AgentSpending {
                        agent_id,
                        used_usd: cost,
                        estimated: row.get(2)?,
                    });
                }
            }
            Ok(Spending {
                used_usd,
                // The limit is of the installation, which only who sees all of it is told.
                limit_usd: match sight {
                    Some(_) => None,
                    None => limit(connection)?,
                },
                agents,
            })
        })
        .await
    }

    /// Counts what was spent outside any turn: assembling a team, a cheap look, a question apart.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn count_outside_turns(
        &self,
        at: i64,
        agent_id: Option<AgentId>,
        cost_usd: Option<f64>,
        estimated: bool,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO assemblies (ended_at, agent_id, cost_usd, cost_estimated)
                VALUES (?1, ?2, ?3, ?4)";
            connection.execute(sql, params![at, agent_id, cost_usd, estimated])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Whether this bot, or the workspace, spent all it may.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn is_spent_by(&self, agent_id: AgentId, at: i64) -> Result<bool, StoreError> {
        self.read(move |connection| Ok(over(connection, Some(&agent_id), at)?.is_some()))
            .await
    }

    /// Whether the workspace spent all it may this month or today.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn is_spent(&self, at: i64) -> Result<bool, StoreError> {
        self.read(move |connection| Ok(over(connection, None, at)?.is_some()))
            .await
    }

    /// Whether `part` of some limit of the bot or of the workspace was used.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn is_near_limit(
        &self,
        agent_id: AgentId,
        at: i64,
        part: f64,
    ) -> Result<bool, StoreError> {
        self.read(move |connection| Ok(reached(connection, Some(&agent_id), at, part)?.is_some()))
            .await
    }

    /// The limit of the whole workspace for a month, or none.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_limit(&self, limit_usd: Option<f64>) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE settings SET limit_usd = ?1";
            connection.execute(sql, [limit_usd])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The limit of the whole workspace for a day, or none.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_day_limit(&self, limit_usd: Option<f64>) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE settings SET limit_day_usd = ?1";
            connection.execute(sql, [limit_usd])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}

pub(crate) fn limit(connection: &Connection) -> rusqlite::Result<Option<f64>> {
    let sql = "SELECT limit_usd FROM settings";
    connection
        .prepare_cached(sql)?
        .query_row([], |row| row.get(0))
}

/// The limit that keeps an agent from starting a turn, its own first. Without an agent, only
/// those of the whole workspace.
pub(crate) fn over(
    connection: &Connection,
    agent_id: Option<&AgentId>,
    at: i64,
) -> rusqlite::Result<Option<Over>> {
    reached(connection, agent_id, at, 1.0)
}

/// The first limit of which `part` was used.
pub(crate) fn reached(
    connection: &Connection,
    agent_id: Option<&AgentId>,
    at: i64,
    part: f64,
) -> rusqlite::Result<Option<Over>> {
    let used = |period: &str, agent_id: Option<&AgentId>| {
        let sql = format!(
            "SELECT ifnull(sum(cost_usd), 0.0), ifnull(max(cost_estimated AND cost_usd > 0), 0)
                FROM spent WHERE {period} AND (?2 IS NULL OR agent_id IS ?2)"
        );
        connection
            .prepare_cached(&sql)?
            .query_row(params![at, agent_id], |row| {
                Ok((row.get::<_, f64>(0)?, row.get(1)?))
            })
    };
    let own = match agent_id {
        Some(agent_id) => connection
            .prepare_cached("SELECT limit_usd FROM agents WHERE id = ?1")?
            .query_row([agent_id], |row| row.get::<_, Option<f64>>(0))
            .optional()?
            .flatten(),
        None => None,
    };
    let day = connection
        .prepare_cached("SELECT limit_day_usd FROM settings")?
        .query_row([], |row| row.get(0))?;
    let limits = [
        (own, false, false),
        (limit(connection)?, true, false),
        (day, true, true),
    ];
    for (limit_usd, of_all, of_day) in limits {
        let Some(limit_usd) = limit_usd else {
            continue;
        };
        let period = if of_day { TODAY } else { THIS_MONTH };
        let (used_usd, estimated) = used(period, agent_id.filter(|_| !of_all))?;
        if used_usd >= limit_usd * part {
            return Ok(Some(Over {
                used_usd,
                limit_usd,
                of_all,
                estimated,
                of_day,
                of_person: false,
            }));
        }
    }
    Ok(None)
}
