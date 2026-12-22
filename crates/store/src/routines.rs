//! What the team does without being asked: when each routine runs, and how its runs went.

use rusqlite::{
    Connection, OptionalExtension, Row, params,
    types::{FromSql, FromSqlError, FromSqlResult, ValueRef},
};
use serde::{Deserialize, Serialize};

use crate::{
    AgentId, ConversationId, MessageId, NewMessage, OffReason, Place, ProjectId, RoutineId, Sealed,
    Sent, Store, StoreError, TurnState,
    conversations::{insert, receive},
};

/// Runs shown of each routine.
const SHOWN_RUNS: u32 = 5;
/// Runs and deliveries kept of each routine.
const KEPT: u32 = 100;

/// When a routine runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum When {
    /// On some days of the week, or on one day of each month, at a time of the day.
    Clock {
        /// 1 is Monday, 7 is Sunday.
        days: Vec<u8>,
        /// `HH:MM`
        at: String,
        /// A day past the end of a month runs on its last day.
        #[serde(skip_serializing_if = "Option::is_none")]
        month_day: Option<u8>,
    },
    Every {
        minutes: u32,
    },
    /// When its address is called.
    Call,
}

impl FromSql for When {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        serde_json::from_str(value.as_str()?).map_err(FromSqlError::other)
    }
}

/// What the person decides about a routine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoutinePlan {
    pub id: RoutineId,
    pub name: String,
    pub agent_id: AgentId,
    pub task: String,
    pub on: bool,
    pub when: When,
    pub zone: String,
    #[serde(rename = "where")]
    pub place: Place,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Routine {
    #[serde(flatten)]
    pub plan: RoutinePlan,
    pub project_id: ProjectId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<ConversationId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub off: Option<OffReason>,
    /// The latest first.
    pub runs: Vec<RoutineRun>,
}

impl Routine {
    /// Its latest run has not ended.
    #[must_use]
    pub fn is_busy(&self) -> bool {
        self.runs.first().is_some_and(|run| {
            matches!(
                run.status,
                TurnState::Queued | TurnState::Running | TurnState::Waiting | TurnState::Paused
            )
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoutineRun {
    pub at: i64,
    pub status: TurnState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub took_ms: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spent_usd: Option<f64>,
    pub conversation_id: ConversationId,
    pub message_id: MessageId,
}

/// One run about to happen.
#[derive(Debug, Clone)]
pub struct Firing {
    pub routine_id: RoutineId,
    pub message: NewMessage,
    /// The conversation to make, when the routine does not have one to write in.
    pub conversation_id: ConversationId,
    /// The next time by the clock, when this run is one of the clock.
    pub next: Option<Option<i64>>,
    /// The id the caller gave the call.
    pub delivery: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fired {
    Started {
        conversation_id: ConversationId,
        /// The agent was not yet in the conversation, and these are who is there now.
        team: Option<Vec<AgentId>>,
    },
    /// The one before has not ended.
    Busy,
    /// The call had already arrived.
    Repeated,
}

impl Store {
    /// The routines of a project, the oldest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn routines(&self, project_id: ProjectId) -> Result<Vec<Routine>, StoreError> {
        self.read(move |connection| {
            let filter = "project_id = ?1 ORDER BY created_at, id";
            Ok(select(connection, filter, [project_id])?)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when there is no such routine.
    pub async fn routine(&self, id: RoutineId) -> Result<Routine, StoreError> {
        self.read(move |connection| one(connection, &id)).await
    }

    /// The routines whose time by the clock has come.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn due_routines(&self, at: i64) -> Result<Vec<Routine>, StoreError> {
        self.read(move |connection| {
            let filter = "next_at <= ?1 ORDER BY next_at";
            Ok(select(connection, filter, [at])?)
        })
        .await
    }

    /// The next time any routine runs by the clock.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn next_routine_at(&self) -> Result<Option<i64>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT min(next_at) FROM routines WHERE next_at IS NOT NULL";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([], |row| row.get(0))?)
        })
        .await
    }

    /// Creates a routine in a project, or changes one, which stays in its project.
    ///
    /// # Errors
    ///
    /// Fails when there is no such agent or project.
    pub async fn save_routine(
        &self,
        plan: RoutinePlan,
        project_id: ProjectId,
        next: Option<i64>,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM agents WHERE id = ?1 AND removed_at IS NULL)";
            if !connection.query_row(sql, [&plan.agent_id], |row| row.get::<_, bool>(0))? {
                return Err(StoreError::NotFound("agent"));
            }
            let schedule = serde_json::to_string(&plan.when).unwrap_or_default();
            let sql = "INSERT INTO routines (id, project_id, agent_id, name, task, enabled,
                    schedule, zone, place, next_at, created_at)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                ON CONFLICT (id) DO UPDATE SET agent_id = ?3, name = ?4, task = ?5, enabled = ?6,
                    off_reason = NULL, schedule = ?7, zone = ?8, place = ?9, next_at = ?10";
            connection.execute(
                sql,
                params![
                    plan.id,
                    project_id,
                    plan.agent_id,
                    plan.name,
                    plan.task,
                    plan.on,
                    schedule,
                    plan.zone,
                    plan.place,
                    next,
                    at
                ],
            )?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_routine(&self, id: RoutineId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("DELETE FROM routines WHERE id = ?1", [id])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Sets when a routine runs next by the clock, without running it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_next_run(&self, id: RoutineId, next: Option<i64>) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            set_next(connection, &id, next)?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn turn_off_routine(
        &self,
        id: RoutineId,
        reason: OffReason,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE routines SET enabled = 0, off_reason = ?2, next_at = NULL
                WHERE id = ?1";
            connection.execute(sql, params![id, reason])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when there is no such routine.
    pub async fn set_call_secret(&self, id: RoutineId, secret: Sealed) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE routines SET secret_nonce = ?2, secret = ?3 WHERE id = ?1";
            match connection.execute(sql, params![id, secret.nonce, secret.value])? {
                0 => Err(StoreError::NotFound("routine")),
                _ => Ok(()),
            }
        };
        self.writer.write(change).await
    }

    /// Absent when there is no such routine, or it has no address yet.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn call_secret(&self, id: RoutineId) -> Result<Option<Sealed>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT secret_nonce, secret FROM routines
                WHERE id = ?1 AND secret IS NOT NULL";
            let secret = connection
                .prepare_cached(sql)?
                .query_row([id], |row| {
                    Ok(Sealed {
                        nonce: row.get(0)?,
                        value: row.get(1)?,
                        tail: String::new(),
                    })
                })
                .optional()?;
            Ok(secret)
        })
        .await
    }

    /// Writes the message of a run and puts the agent in line, all or nothing, so that no run is
    /// ever lost or repeated.
    ///
    /// # Errors
    ///
    /// Fails when there is no such routine.
    pub async fn fire_routine(&self, firing: Firing) -> Result<Fired, StoreError> {
        let change = move |connection: &Connection| fire(connection, &firing);
        self.writer.write(change).await
    }
}

fn fire(connection: &Connection, firing: &Firing) -> Result<Fired, StoreError> {
    let Firing {
        routine_id,
        message,
        conversation_id,
        next,
        delivery,
    } = firing;
    let routine = one(connection, routine_id)?;
    if let Some(next) = next {
        set_next(connection, routine_id, *next)?;
    }
    if let Some(delivery) = delivery {
        let sql = "SELECT EXISTS (SELECT 1 FROM routine_deliveries
            WHERE routine_id = ?1 AND delivery = ?2)";
        if connection.query_row(sql, params![routine_id, delivery], |row| row.get(0))? {
            return Ok(Fired::Repeated);
        }
    }
    if routine.is_busy() {
        return Ok(Fired::Busy);
    }
    let plan = &routine.plan;
    let kept = routine
        .conversation_id
        .filter(|_| plan.place == Place::Same);
    let conversation_id = match kept {
        Some(kept) => kept,
        None => {
            insert(
                connection,
                conversation_id,
                &routine.project_id,
                &plan.name,
                message.at,
            )?;
            let sql = "UPDATE routines SET conversation_id = ?2 WHERE id = ?1";
            connection.execute(sql, params![routine_id, conversation_id])?;
            conversation_id.clone()
        }
    };
    let answering = std::slice::from_ref(&plan.agent_id);
    let joined = match receive(connection, &conversation_id, message, answering)? {
        Sent::New { joined } => joined,
        Sent::Repeated => return Ok(Fired::Repeated),
    };
    let sql = "UPDATE messages SET routine = ?2 WHERE id = ?1";
    connection.execute(sql, params![message.id, plan.name])?;
    let sql = "INSERT INTO routine_runs (routine_id, at, agent_id, message, turn)
        SELECT ?1, ?2, ?3, m.seq, t.id FROM messages m JOIN turns t
            ON t.conversation_id = m.conversation_id AND t.agent_id = ?3 AND t.state = 'queued'
        WHERE m.id = ?4";
    connection.execute(
        sql,
        params![routine_id, message.at, plan.agent_id, message.id],
    )?;
    if let Some(delivery) = delivery {
        let sql = "INSERT INTO routine_deliveries (routine_id, delivery, at) VALUES (?1, ?2, ?3)";
        connection.execute(sql, params![routine_id, delivery, message.at])?;
    }
    for sql in [
        "DELETE FROM routine_runs WHERE routine_id = ?1 AND rowid NOT IN (
            SELECT rowid FROM routine_runs WHERE routine_id = ?1 ORDER BY rowid DESC LIMIT ?2)",
        "DELETE FROM routine_deliveries WHERE routine_id = ?1 AND delivery NOT IN (
            SELECT delivery FROM routine_deliveries WHERE routine_id = ?1
            ORDER BY at DESC LIMIT ?2)",
    ] {
        connection.execute(sql, params![routine_id, KEPT])?;
    }
    let team = if joined.is_empty() {
        None
    } else {
        let sql = "SELECT agent_id FROM participants WHERE conversation_id = ?1 ORDER BY position";
        let mut query = connection.prepare_cached(sql)?;
        let team = query.query_map([&conversation_id], |row| row.get(0))?;
        Some(team.collect::<Result<_, _>>()?)
    };
    Ok(Fired::Started {
        conversation_id,
        team,
    })
}

fn set_next(connection: &Connection, id: &RoutineId, next: Option<i64>) -> rusqlite::Result<()> {
    let sql = "UPDATE routines SET next_at = ?2 WHERE id = ?1";
    connection.prepare_cached(sql)?.execute(params![id, next])?;
    Ok(())
}

fn one(connection: &Connection, id: &RoutineId) -> Result<Routine, StoreError> {
    select(connection, "id = ?1", [id])?
        .pop()
        .ok_or(StoreError::NotFound("routine"))
}

fn select(
    connection: &Connection,
    filter: &str,
    values: impl rusqlite::Params,
) -> rusqlite::Result<Vec<Routine>> {
    let sql = format!(
        "SELECT id, name, agent_id, task, enabled, schedule, zone, place, project_id,
            conversation_id, next_at, off_reason
        FROM routines WHERE {filter}"
    );
    connection
        .prepare_cached(&sql)?
        .query_map(values, |row| {
            let id = row.get(0)?;
            Ok(Routine {
                runs: runs(connection, &id)?,
                plan: RoutinePlan {
                    id,
                    name: row.get(1)?,
                    agent_id: row.get(2)?,
                    task: row.get(3)?,
                    on: row.get(4)?,
                    when: row.get(5)?,
                    zone: row.get(6)?,
                    place: row.get(7)?,
                },
                project_id: row.get(8)?,
                conversation_id: row.get(9)?,
                next: row.get(10)?,
                off: row.get(11)?,
            })
        })?
        .collect()
}

/// How a run went is how the last turn that answered its message went: the one that was in line
/// for it, or a later try of it, before the person or the routine said anything else.
fn runs(connection: &Connection, id: &RoutineId) -> rusqlite::Result<Vec<RoutineRun>> {
    let sql = "SELECT r.at,
            CASE WHEN t.id IS NULL THEN 'stopped'
                WHEN t.state = 'running' AND EXISTS (
                    SELECT 1 FROM approvals WHERE turn = t.id AND answer IS NULL) THEN 'waiting'
                ELSE t.state END,
            t.ended_at - t.started_at, t.cost_usd, m.conversation_id, m.id
        FROM routine_runs r JOIN messages m ON m.seq = r.message
        LEFT JOIN turns t ON t.id = (
            SELECT max(x.id) FROM turns x
            WHERE x.conversation_id = m.conversation_id AND x.agent_id = r.agent_id
                AND (x.id = r.turn OR (x.id > r.turn AND NOT EXISTS (
                    SELECT 1 FROM messages p
                    WHERE p.conversation_id = x.conversation_id AND p.agent_id IS NULL
                        AND p.seq > r.message AND p.seq <= ifnull(x.seen, 9223372036854775807)))))
        WHERE r.routine_id = ?1 ORDER BY r.rowid DESC LIMIT ?2";
    connection
        .prepare_cached(sql)?
        .query_map(params![id, SHOWN_RUNS], read_run)?
        .collect()
}

fn read_run(row: &Row<'_>) -> rusqlite::Result<RoutineRun> {
    Ok(RoutineRun {
        at: row.get(0)?,
        status: row.get(1)?,
        took_ms: row.get(2)?,
        spent_usd: row.get(3)?,
        conversation_id: row.get(4)?,
        message_id: row.get(5)?,
    })
}
