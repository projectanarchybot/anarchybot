//! What was spent this month, and what may be. A month is the calendar month in UTC.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{AgentId, Store, StoreError};

/// The turns that ended in the month of a time.
const THIS_MONTH: &str = "ended_at >= unixepoch(?1 / 1000, 'unixepoch', 'start of month') * 1000";

/// A limit that was reached.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Over {
    pub used_usd: f64,
    pub limit_usd: f64,
    /// The limit of the whole workspace, not of the agent.
    pub of_all: bool,
    /// Part of what was used is an estimate.
    pub estimated: bool,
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
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn spending(&self, at: i64) -> Result<Spending, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "SELECT agent_id, sum(cost_usd), max(cost_estimated) FROM turns
                    WHERE {THIS_MONTH} AND cost_usd > 0 GROUP BY agent_id"
            );
            let agents = connection
                .prepare_cached(&sql)?
                .query_map([at], |row| {
                    Ok(AgentSpending {
                        agent_id: row.get(0)?,
                        used_usd: row.get(1)?,
                        estimated: row.get(2)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(Spending {
                used_usd: agents.iter().map(|agent| agent.used_usd).sum(),
                limit_usd: limit(connection)?,
                agents,
            })
        })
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
}

pub(crate) fn limit(connection: &Connection) -> rusqlite::Result<Option<f64>> {
    let sql = "SELECT limit_usd FROM settings";
    connection
        .prepare_cached(sql)?
        .query_row([], |row| row.get(0))
}

/// The limit that keeps an agent from starting a turn, its own first.
pub(crate) fn over(
    connection: &Connection,
    agent_id: &AgentId,
    at: i64,
) -> rusqlite::Result<Option<Over>> {
    let sql = format!(
        "SELECT ifnull(sum(cost_usd), 0.0), ifnull(max(cost_estimated AND cost_usd > 0), 0)
            FROM turns WHERE {THIS_MONTH} AND ifnull(agent_id = ?2, 1)"
    );
    let used = |agent_id: Option<&AgentId>| {
        connection
            .prepare_cached(&sql)?
            .query_row(params![at, agent_id], |row| {
                Ok((row.get::<_, f64>(0)?, row.get(1)?))
            })
    };
    let own = connection
        .prepare_cached("SELECT limit_usd FROM agents WHERE id = ?1")?
        .query_row([agent_id], |row| row.get::<_, Option<f64>>(0))
        .optional()?
        .flatten();
    for (limit_usd, of_all) in [(own, false), (limit(connection)?, true)] {
        let Some(limit_usd) = limit_usd else {
            continue;
        };
        let (used_usd, estimated) = used((!of_all).then_some(agent_id))?;
        if used_usd >= limit_usd {
            return Ok(Some(Over {
                used_usd,
                limit_usd,
                of_all,
                estimated,
            }));
        }
    }
    Ok(None)
}
