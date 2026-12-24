//! What a flow was, as each save left it. Going back to one is saving it again, so nothing here
//! changes a flow.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use super::{OnFail, PathStep, steps};
use crate::{
    FlowId, PersonId, Store, StoreError,
    items::{json, written},
};

/// Versions kept of each flow.
const MOST_VERSIONS: u32 = 30;

/// Everything about a flow that a save can change, and that a list of items begins with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub name: String,
    pub steps: Vec<PathStep>,
    #[serde(default, skip_serializing_if = "OnFail::is_none")]
    pub on_fail: OnFail,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowVersion {
    pub number: u32,
    pub at: i64,
    /// The name of who saved it, when it is known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// Saved by whoever asks.
    pub mine: bool,
    #[serde(flatten)]
    pub plan: Plan,
}

impl Store {
    /// The versions of a flow, the latest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn flow_versions(
        &self,
        id: FlowId,
        asking: PersonId,
    ) -> Result<Vec<FlowVersion>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT v.number, v.at, p.name, v.person_id IS ?2, v.plan
                FROM flow_versions v LEFT JOIN people p ON p.id = v.person_id
                WHERE v.flow_id = ?1 ORDER BY v.number DESC";
            let mut query = connection.prepare_cached(sql)?;
            let versions = query.query_map(params![id, asking], read)?;
            Ok(versions.collect::<Result<_, _>>()?)
        })
        .await
    }
}

fn read(row: &Row<'_>) -> rusqlite::Result<FlowVersion> {
    Ok(FlowVersion {
        number: row.get(0)?,
        at: row.get(1)?,
        by: row.get(2)?,
        mine: row.get(3)?,
        plan: json(row, 4)?.ok_or(rusqlite::Error::QueryReturnedNoRows)?,
    })
}

/// The flow as it is now.
pub(super) fn plan(connection: &Connection, id: &FlowId) -> rusqlite::Result<Option<Plan>> {
    let sql = "SELECT name, retries, hand FROM flows WHERE id = ?1 AND NOT proposed";
    let found = connection
        .prepare_cached(sql)?
        .query_row([id], |row| {
            Ok((
                row.get(0)?,
                OnFail {
                    retries: row.get(1)?,
                    hand: row.get(2)?,
                },
            ))
        })
        .optional()?;
    let Some((name, on_fail)) = found else {
        return Ok(None);
    };
    Ok(Some(Plan {
        name,
        on_fail,
        steps: steps(connection, id)?,
    }))
}

/// Keeps what a flow of before versions were kept is, before it is changed.
pub(super) fn keep_first(connection: &Connection, id: &FlowId, at: i64) -> rusqlite::Result<()> {
    let sql = "SELECT EXISTS (SELECT 1 FROM flow_versions WHERE flow_id = ?1)";
    if connection
        .prepare_cached(sql)?
        .query_row([id], |row| row.get::<_, bool>(0))?
    {
        return Ok(());
    }
    keep(connection, id, None, at)
}

/// Keeps the flow as it is now as its latest version, unless that is what the latest one holds.
pub(super) fn keep(
    connection: &Connection,
    id: &FlowId,
    by: Option<&PersonId>,
    at: i64,
) -> rusqlite::Result<()> {
    let Some(plan) = plan(connection, id)? else {
        return Ok(());
    };
    let plan = written(&plan);
    let sql = "SELECT number, plan FROM flow_versions WHERE flow_id = ?1
        ORDER BY number DESC LIMIT 1";
    let latest = connection
        .prepare_cached(sql)?
        .query_row([id], |row| {
            Ok((row.get::<_, u32>(0)?, row.get::<_, String>(1)?))
        })
        .optional()?;
    let number = match latest {
        Some((_, kept)) if kept == plan => return Ok(()),
        Some((number, _)) => number.saturating_add(1),
        None => 1,
    };
    let sql = "INSERT INTO flow_versions (flow_id, number, at, person_id, plan)
        VALUES (?1, ?2, ?3, ?4, ?5)";
    connection
        .prepare_cached(sql)?
        .execute(params![id, number, at, by, plan])?;
    let sql = "DELETE FROM flow_versions WHERE flow_id = ?1 AND number <= ?2";
    connection
        .prepare_cached(sql)?
        .execute(params![id, number.saturating_sub(MOST_VERSIONS)])?;
    Ok(())
}
