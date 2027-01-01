//! What a month of the person who looks at it took: by day and by agent.

use rusqlite::{Connection, Rows, params, types::FromSql};
use serde::Serialize;

use crate::{AgentId, Sight, Store, StoreError, spending};

/// A calendar month where the person is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Month {
    /// As `2026-12`.
    pub name: String,
    /// How far the clock of the person is ahead of UTC, in minutes.
    pub offset_minutes: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthUsage {
    pub spent_usd: f64,
    /// Part of it was worked out from tokens.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub estimated: bool,
    /// What the whole workspace may spend in a month.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit_usd: Option<f64>,
    /// What was spent in each day of the month.
    pub days: Vec<f64>,
    /// The part of all input that had been sent before, when an engine told it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cached_share: Option<f64>,
    /// Who answered in the month, the one that spent most first.
    pub agents: Vec<AgentUsage>,
    /// Where the use went, the one that spent most first.
    pub sources: Vec<SourceUsage>,
}

/// What one kind of asking took.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceUsage {
    /// `conversation` of the person, `unattended` for routines and automations, or `team` for
    /// bots that asked each other.
    pub source: String,
    pub turns: u32,
    pub spent_usd: f64,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub estimated: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentUsage {
    pub agent_id: AgentId,
    pub turns: u32,
    /// The time the answers took.
    pub took_ms: i64,
    pub spent_usd: f64,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub estimated: bool,
    /// Some of it ran on a model whose cost is not known.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub unpriced: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit_usd: Option<f64>,
}

/// The turns that ran and ended in the month, with `?1` as its first day and `?2` the offset.
const IN_MONTH: &str = "started_at IS NOT NULL
    AND ended_at >= (unixepoch(?1) - ?2 * 60) * 1000
    AND ended_at < (unixepoch(?1, '+1 month') - ?2 * 60) * 1000";

impl Store {
    /// # Errors
    ///
    /// Fails when the month is not one, or the database cannot be read.
    pub async fn usage(&self, month: Month, sight: Sight) -> Result<MonthUsage, StoreError> {
        self.read(move |connection| {
            let first = format!("{}-01", month.name);
            let offset = month.offset_minutes;
            let of = (first.as_str(), offset, &sight);
            let agents = agents(connection, of)?;
            let sql = format!(
                "SELECT (ended_at / 1000 + ?2 * 60 - unixepoch(?1)) / 86400, total(cost_usd)
                    FROM {} WHERE {IN_MONTH} GROUP BY 1",
                spending::spent(3)
            );
            let sql_days = "SELECT CAST(strftime('%d', ?1, '+1 month', '-1 day') AS INTEGER)";
            let length: u32 = connection.query_row(sql_days, [&first], |row| row.get(0))?;
            let mut days = vec![0.0; length as usize];
            let mut statement = connection.prepare_cached(&sql)?;
            let rows = statement.query(params![first, offset, sight])?;
            fill_days(rows, &mut days)?;
            let sql = format!(
                "SELECT total(cached_input_tokens)
                    / nullif(total(input_tokens) + total(cached_input_tokens), 0)
                    FROM turns WHERE {IN_MONTH} AND {}",
                spending::counted(3)
            );
            let cached_share = connection
                .prepare_cached(&sql)?
                .query_row(params![first, offset, sight], |row| row.get(0))?;
            Ok(MonthUsage {
                spent_usd: days.iter().sum(),
                estimated: agents.iter().any(|agent| agent.estimated),
                // The limit is of the installation, which only who sees all of it is told.
                limit_usd: match sight {
                    Some(_) => None,
                    None => spending::limit(connection)?,
                },
                days,
                cached_share,
                sources: sources(connection, of)?,
                agents,
            })
        })
        .await
    }
}

/// Puts the figure of each row, whose first column is a day counted from zero, in that day.
pub(crate) fn fill_days<T: FromSql>(mut rows: Rows, days: &mut [T]) -> rusqlite::Result<()> {
    while let Some(row) = rows.next()? {
        if let Some(day) = days.get_mut(row.get::<_, u32>(0)? as usize) {
            *day = row.get(1)?;
        }
    }
    Ok(())
}

/// The first day of the month, how far ahead of UTC the clock is, and who is shown.
type Of<'a> = (&'a str, i32, &'a Sight);

/// Assembling a team is something the person asked for, and no turn.
fn sources(connection: &Connection, of: Of) -> rusqlite::Result<Vec<SourceUsage>> {
    let sql = format!(
        "SELECT source, sum(turn), total(cost_usd), ifnull(max(cost_estimated AND cost_usd > 0), 0)
            FROM (
                SELECT started_at, ended_at, cost_usd, cost_estimated, 1 AS turn,
                    CASE WHEN asked THEN 'team' WHEN unattended THEN 'unattended'
                        ELSE 'conversation' END AS source
                    FROM turns WHERE {}
                UNION ALL
                SELECT ended_at, ended_at, cost_usd, cost_estimated, 0, 'conversation'
                    FROM assemblies WHERE ?3 IS NULL
            )
            WHERE {IN_MONTH} GROUP BY source ORDER BY 3 DESC, 2 DESC, source",
        spending::counted(3)
    );
    connection
        .prepare_cached(&sql)?
        .query_map(params![of.0, of.1, of.2], |row| {
            Ok(SourceUsage {
                source: row.get(0)?,
                turns: row.get(1)?,
                spent_usd: row.get(2)?,
                estimated: row.get(3)?,
            })
        })?
        .collect()
}

fn agents(connection: &Connection, of: Of) -> rusqlite::Result<Vec<AgentUsage>> {
    let sql = format!(
        "SELECT agent_id, count(*), sum(max(ended_at - started_at, 0)), total(cost_usd),
                ifnull(max(cost_estimated AND cost_usd > 0), 0),
                (SELECT limit_usd FROM agents WHERE id = turns.agent_id), max(unpriced)
            FROM turns WHERE {IN_MONTH} AND {} GROUP BY agent_id ORDER BY 4 DESC, 2 DESC, agent_id",
        spending::counted(3)
    );
    connection
        .prepare_cached(&sql)?
        .query_map(params![of.0, of.1, of.2], |row| {
            Ok(AgentUsage {
                agent_id: row.get(0)?,
                turns: row.get(1)?,
                took_ms: row.get(2)?,
                spent_usd: row.get(3)?,
                estimated: row.get(4)?,
                limit_usd: row.get(5)?,
                unpriced: row.get(6)?,
            })
        })?
        .collect()
}
