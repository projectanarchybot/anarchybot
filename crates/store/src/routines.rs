//! What the team does without being asked: when each routine runs, and how its runs went.

use std::collections::HashMap;

use rusqlite::{
    Connection, OptionalExtension, Row, ToSql, params,
    types::{FromSql, FromSqlError, FromSqlResult, ValueRef},
};
use serde::{Deserialize, Serialize};

use crate::{
    AgentId, ConversationId, Engine, FailureKind, FlowId, FlowRunId, MadeFile, MessageId,
    NewMessage, News, OffReason, PersonId, Place, ProjectId, Recorded, RoutineId, RoutineLearned,
    Sealed, Sent, Sight, Store, StoreError, TurnId, TurnState, Watch, WatchState,
    access::{owner_of_new, seen},
    automations,
    binned::{self, Gone},
    conversations::{author, insert, receive},
    flows, group_pages, recipes, stand_ins,
};

/// Runs shown of each routine.
const SHOWN_RUNS: u32 = 5;
/// Runs and deliveries kept of each routine.
const KEPT: u32 = 100;
/// Failures in a row after which a routine turns itself off.
const FAILURES: u32 = 3;
/// The most of its last answer a routine that remembers keeps.
pub const MOST_TOLD_BYTES: usize = 1_500;
/// Whether a routine has a bot that is not paused.
const SOME_BOT_WORKS: &str = "(agent_id NOT IN
    (SELECT id FROM agents WHERE paused_until IS NOT NULL) OR EXISTS
    (SELECT 1 FROM routine_bots b JOIN agents a ON a.id = b.agent_id
        WHERE b.routine_id = routines.id AND a.paused_until IS NULL))";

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
        /// With `month_day`, once a year, in this month.
        #[serde(skip_serializing_if = "Option::is_none")]
        month: Option<u8>,
        /// The other times of the day it runs at besides `at`, each `HH:MM`, later than it.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        also: Vec<String>,
    },
    /// Every so long: all the time, or between two hours of the chosen days.
    Every {
        minutes: u32,
        /// `HH:MM`, where each window begins, and the runs are counted from. With `to`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<String>,
        /// `HH:MM`, the last moment of a window. Before `from`, the window ends the next day.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<String>,
        /// The days on which a window begins, 1 is Monday. None: every day.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        days: Vec<u8>,
    },
    /// When its address is called.
    Call,
}

/// A condition looked at by code before a routine runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Check {
    pub when: String,
    pub of: String,
}

/// Kept in a column as JSON.
macro_rules! json_columns {
    ($($name:ident),+) => {$(
        impl FromSql for $name {
            fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
                serde_json::from_str(value.as_str()?).map_err(FromSqlError::other)
            }
        }
    )+};
}

/// What is done with a run that was not made because the server was off. Without one, it is made
/// when the server is back if it is not six hours old.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Missed {
    /// Made once when it is back, however many were lost and however old.
    Always,
    /// Made only if it is less than two hours old.
    Recent,
    Skip,
}

impl When {
    /// Every so long, all the time.
    #[must_use]
    pub fn every(minutes: u32) -> Self {
        Self::Every {
            minutes,
            from: None,
            to: None,
            days: Vec::new(),
        }
    }
}

/// What a time of the clock does when the run before has not ended. Without one, it waits and runs
/// when that one ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Overlap {
    /// Let go, and noted as skipped.
    Skip,
    /// Run beside it, at most two at once.
    Together,
}

json_columns!(
    When, Check, Watch, WatchState, News, MadeFile, Recorded, Missed, Overlap
);

/// A model a routine runs on, in place of the one of its bot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoutineModel {
    pub engine: Engine,
    pub model: String,
    /// How hard it thinks in these runs. Absent: that of the model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
}

/// What a routine does besides running at its times.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rules {
    /// The last day it runs, `YYYY-MM-DD` in its zone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<String>,
    /// A run with nothing new to tell leaves no message.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub only_news: bool,
    /// When it does not hold, no turn begins.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<Check>,
    /// With it, the routine is a watch: it runs only when what is watched changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub watch: Option<Watch>,
    /// The bot calls the person when a run has something to tell.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ring: bool,
    /// Without one, its runs are of the model of the bot, whatever it is then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<RoutineModel>,
    /// The most a run may take, in minutes; without one, [`MOST_MINUTES`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_minutes: Option<u32>,
    /// The other bots that do it too, each in a conversation of its own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<AgentId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missed: Option<Missed>,
    /// Its bots are told what they said the last time, to tell only what changed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub remember: bool,
    /// The most runs a day it makes by itself. A run of the person does not count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub per_day: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overlap: Option<Overlap>,
}

/// What a run may take when its routine says nothing of it: one that is stuck must not hold the
/// next ones.
pub const MOST_MINUTES: u32 = 60;

/// What the person decides about a routine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoutinePlan {
    pub id: RoutineId,
    pub name: String,
    /// With a flow, the agent of its first step, whatever is sent.
    pub agent_id: AgentId,
    /// The flow it runs, with the task as what is asked of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flow_id: Option<FlowId>,
    pub task: String,
    pub on: bool,
    pub when: When,
    pub zone: String,
    #[serde(rename = "where")]
    pub place: Place,
    #[serde(flatten)]
    pub rules: Rules,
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
    /// What the check before a run saw last.
    #[serde(skip)]
    pub seen: Option<String>,
    /// Of a watch, what its last looks found.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<WatchState>,
    /// What it learned to do without its bot.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub learned: Option<RoutineLearned>,
    /// The latest first.
    pub runs: Vec<RoutineRun>,
    /// Its flow waits, and nothing of it begins by itself.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub flow_paused: bool,
    /// The latest time a run of it was skipped.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skipped_at: Option<i64>,
    /// That one was skipped for the run before still going, not for the runs of a day.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub skipped_busy: bool,
    /// The bots that failed too often to be asked again until it is saved.
    #[serde(skip)]
    pub given_up: Vec<AgentId>,
}

impl Routine {
    /// Its latest run has not ended.
    #[must_use]
    pub fn is_busy(&self) -> bool {
        busy(&self.runs)
    }

    /// The bots that do it, the first one first.
    pub fn bots(&self) -> impl Iterator<Item = &AgentId> {
        std::iter::once(&self.plan.agent_id).chain(&self.plan.rules.also)
    }
}

fn busy(runs: &[RoutineRun]) -> bool {
    runs.first().is_some_and(|run| unfinished(run.status))
}

fn unfinished(status: TurnState) -> bool {
    matches!(
        status,
        TurnState::Queued | TurnState::Running | TurnState::Waiting | TurnState::Paused
    )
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
    /// It found nothing to tell: its messages are gone.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub quiet: bool,
    /// Whose it was, of a routine of several bots.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<AgentId>,
}

/// A run written without the bot.
#[derive(Debug)]
pub struct Unattended {
    pub fired: Fired,
    pub turn: TurnId,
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
    /// Who asked for it by hand. Absent for the clock and for a call.
    pub runner: Option<PersonId>,
    /// The change of what is watched that began it.
    pub news: Option<News>,
    /// Whose it is, of a routine of several bots. Absent: the first one, which is the only one.
    pub bot: Option<AgentId>,
    /// The day it is in the zone of the routine, `YYYY-MM-DD`, by which the runs are counted.
    pub day: String,
    /// A time of the clock came: when the run before has not ended, it waits or is skipped.
    pub clock: bool,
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
    /// The routine made as many as it may in a day. It is noted the first time of each day.
    Full,
    /// Its flow waits.
    Paused,
}

impl Store {
    /// The routines of a project, the oldest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn routines(
        &self,
        project_id: ProjectId,
        sight: Sight,
    ) -> Result<Vec<Routine>, StoreError> {
        self.read(move |connection| {
            let seen = seen("routines", 2);
            let filter = format!("project_id = ?1 AND {seen} ORDER BY created_at, id");
            Ok(select(connection, &filter, params![project_id, sight])?)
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
            // One of a paused bot waits, and runs once when the pause ends, as after a program
            // that was off.
            let filter = format!("next_at <= ?1 AND {SOME_BOT_WORKS} ORDER BY next_at");
            Ok(select(connection, &filter, [at])?)
        })
        .await
    }

    /// The routines a person saved, wherever they are.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn routines_of(&self, person: PersonId) -> Result<Vec<Routine>, StoreError> {
        self.read(move |connection| Ok(select(connection, "person_id = ?1", [person])?))
            .await
    }

    /// Has the times of a routine read in another zone, and says when it runs next.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn move_routine(
        &self,
        id: RoutineId,
        zone: String,
        next: Option<i64>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE routines SET zone = ?2 WHERE id = ?1";
            connection.execute(sql, params![id, zone])?;
            set_next(connection, &id, next)?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The next time any routine runs by the clock.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn next_routine_at(&self) -> Result<Option<i64>, StoreError> {
        self.read(|connection| {
            // A time that waited and may begin is due at once.
            if !ready_waiting(connection)?.is_empty() {
                return Ok(Some(0));
            }
            let sql = format!(
                "SELECT min(next_at) FROM routines WHERE next_at IS NOT NULL AND {SOME_BOT_WORKS}"
            );
            Ok(connection
                .prepare_cached(&sql)?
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
        by: PersonId,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            write_routine(connection, plan, project_id, next, by, at)
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_routine(
        &self,
        id: RoutineId,
        by: Option<PersonId>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let remove = |connection: &Connection| {
                connection.execute("DELETE FROM routines WHERE id = ?1", [&id])?;
                Ok(())
            };
            match &by {
                Some(by) => binned::keeping(connection, Gone::Routine(&id), by, remove),
                None => remove(connection),
            }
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

    /// Until when the runs of a routine are skipped, when that was asked.
    ///
    /// # Errors
    ///
    /// Fails when there is no such routine.
    pub async fn routine_skip(&self, id: RoutineId) -> Result<Option<i64>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT skip_until FROM routines WHERE id = ?1";
            connection
                .query_row(sql, [id], |row| row.get(0))
                .optional()?
                .ok_or(StoreError::NotFound("routine"))
        })
        .await
    }

    /// Notes until when the runs of a routine are skipped, and when it runs next instead.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn skip_routine(
        &self,
        id: RoutineId,
        until: Option<i64>,
        next: Option<i64>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE routines SET skip_until = ?2, next_at = iif(enabled, ?3, NULL)
                WHERE id = ?1";
            connection.execute(sql, params![id, until, next])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Has a routine wait at least until then, when it has a time of its own.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn put_off_run(&self, id: RoutineId, until: i64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute(
                "UPDATE routines SET next_at = ?2 WHERE id = ?1 AND next_at < ?2",
                params![id, until],
            )?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Who wrote what a routine asks.
    ///
    /// # Errors
    ///
    /// Fails when there is no such routine.
    pub async fn routine_owner(&self, id: RoutineId) -> Result<PersonId, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT person_id FROM routines WHERE id = ?1";
            connection
                .query_row(sql, [id], |row| row.get(0))
                .optional()?
                .ok_or(StoreError::NotFound("routine"))
        })
        .await
    }

    /// The routine that wrote the request an answer of a conversation answers: the last one, or
    /// the one before `message`. None when a person wrote it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn routine_behind(
        &self,
        conversation_id: ConversationId,
        message: Option<MessageId>,
    ) -> Result<Option<RoutineId>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT r.routine_id FROM routine_runs r WHERE r.message =
                (SELECT max(q.seq) FROM messages q WHERE q.conversation_id = ?1
                    AND q.agent_id IS NULL AND (?2 IS NULL OR q.seq <
                        (SELECT a.seq FROM messages a WHERE a.id = ?2 AND a.conversation_id = ?1)))";
            Ok(connection
                .prepare_cached(sql)?
                .query_row(params![conversation_id, message], |row| row.get(0))
                .optional()?)
        })
        .await
    }

    /// The routine a turn ran for, when its person is to be called: its name and who.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn routine_to_ring(
        &self,
        turn: TurnId,
    ) -> Result<Option<(String, PersonId)>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT o.name, o.person_id FROM routine_runs r
                JOIN routines o ON o.id = r.routine_id WHERE r.turn = ?1 AND o.ring";
            let found = connection
                .query_row(sql, [turn.0], |row| Ok((row.get(0)?, row.get(1)?)))
                .optional()?;
            Ok(found)
        })
        .await
    }

    /// The routines with a time that waits and whose bot is free now, with those bots. What is
    /// taken waits no more: a run that cannot begin yet waits again.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn take_waiting(&self) -> Result<Vec<(Routine, Vec<AgentId>)>, StoreError> {
        let ready = self
            .read(|connection| Ok(!ready_waiting(connection)?.is_empty()))
            .await?;
        if !ready {
            return Ok(Vec::new());
        }
        self.writer.write(take_waiting).await
    }

    /// Keeps what the check before a run saw.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn keep_check(&self, id: RoutineId, seen: Option<String>) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            // Against what was seen before, so ahead of keeping what was seen now.
            automations::note_watch(connection, &id, seen.as_deref())?;
            let sql = "UPDATE routines SET check_seen = ?2 WHERE id = ?1";
            connection.execute(sql, params![id, seen])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Turns off a routine whose last day went by.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn end_routine(&self, id: RoutineId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE routines SET enabled = 0, next_at = NULL WHERE id = ?1";
            connection.execute(sql, [id])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The routine of a person by its name, without regard to case.
    ///
    /// # Errors
    ///
    /// Fails when they have none by it.
    pub async fn routine_named(
        &self,
        person: PersonId,
        name: String,
    ) -> Result<RoutineId, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT id, name FROM routines WHERE person_id = ?1 ORDER BY created_at";
            let routines = connection
                .prepare_cached(sql)?
                .query_map([person], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect::<rusqlite::Result<Vec<(RoutineId, String)>>>()?;
            let asked = name.trim().to_lowercase();
            routines
                .into_iter()
                .find(|(_, name)| name.to_lowercase() == asked)
                .map(|(id, _)| id)
                .ok_or(StoreError::NotFound("routine"))
        })
        .await
    }

    /// Counts how the run a turn belongs to went. The third failure in a row turns the routine
    /// off and returns its name and why it failed, once.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn count_run(
        &self,
        turn: TurnId,
    ) -> Result<Option<(String, FailureKind)>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT r.routine_id, t.state = 'failed', t.failure, r.agent_id, t.quiet,
                    (SELECT text FROM messages WHERE seq = t.answer)
                FROM turns t JOIN routine_runs r ON r.turn = t.id OR r.run = t.run
                WHERE t.id = ?1 AND t.state IN ('done', 'failed')";
            let run = connection
                .query_row(sql, [turn.0], |row| {
                    Ok((
                        row.get::<_, RoutineId>(0)?,
                        row.get::<_, bool>(1)?,
                        row.get::<_, Option<FailureKind>>(2)?,
                        row.get::<_, AgentId>(3)?,
                        row.get::<_, bool>(4)?,
                        row.get::<_, Option<String>>(5)?,
                    ))
                })
                .optional()?;
            let Some((id, failed, failure, bot, quiet, answer)) = run else {
                return Ok(None);
            };
            for sql in [
                "UPDATE routines SET failures = iif(?3, failures + 1, 0)
                    WHERE id = ?1 AND agent_id = ?2",
                "UPDATE routine_bots SET failures = iif(?3, failures + 1, 0)
                    WHERE routine_id = ?1 AND agent_id = ?2",
            ] {
                connection.execute(sql, params![id, bot, failed])?;
            }
            if !failed && !quiet {
                keep_told(connection, &id, &bot, answer.as_deref())?;
            }
            // One whose bots all gave up.
            let sql = "UPDATE routines SET enabled = 0, next_at = NULL
                WHERE id = ?1 AND enabled AND failures >= ?2 AND NOT EXISTS
                    (SELECT 1 FROM routine_bots WHERE routine_id = ?1 AND failures < ?2)
                RETURNING name";
            let off: Option<String> = connection
                .query_row(sql, params![id, FAILURES], |row| row.get(0))
                .optional()?;
            Ok(off.map(|name| (name, failure.unwrap_or(FailureKind::Other))))
        };
        self.writer.write(change).await
    }

    /// Marks the run of a turn as one with nothing to tell, and returns the message that asked.
    ///
    /// # Errors
    ///
    /// Fails when the turn is not of a routine.
    pub async fn go_quiet(&self, turn: TurnId) -> Result<MessageId, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT m.id FROM routine_runs r JOIN messages m ON m.seq = r.message
                WHERE r.turn = ?1";
            let task = connection
                .query_row(sql, [turn.0], |row| row.get(0))
                .optional()?
                .ok_or(StoreError::NotFound("routine"))?;
            connection.execute("UPDATE turns SET quiet = 1 WHERE id = ?1", [turn.0])?;
            Ok(task)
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
            Ok(sealed_address(connection, sql, id)?)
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
        let change = move |connection: &Connection| fire_one(connection, firing);
        self.writer.write(change).await
    }

    /// [`Store::fire_routine`] for the bots of one routine, all of one run of it, which counts
    /// once of the day.
    ///
    /// # Errors
    ///
    /// Fails when there is no such routine.
    pub async fn fire_routine_bots(&self, firings: Vec<Firing>) -> Result<Vec<Fired>, StoreError> {
        let change = move |connection: &Connection| fire_all(connection, &firings);
        self.writer.write(change).await
    }

    /// [`Store::fire_routine`] for a run its recipe does alone: the message of the run and, when
    /// there is news, the answer are written at once, and no bot is put to work. `None` when the
    /// recipe is no longer the one in use.
    ///
    /// # Errors
    ///
    /// Fails when there is no such routine.
    pub async fn fire_recipe(
        &self,
        firing: Firing,
        recipe: String,
        answer: Option<(MessageId, String)>,
    ) -> Result<Option<Unattended>, StoreError> {
        let change = move |connection: &Connection| {
            if !recipes::in_use(connection, &firing.routine_id, &recipe)? {
                return Ok(None);
            }
            let fired = fire_one(connection, firing.clone())?;
            let sql = "SELECT r.turn FROM routine_runs r JOIN messages m ON m.seq = r.message
                WHERE m.id = ?1";
            let turn = match &fired {
                Fired::Started { .. } => {
                    TurnId(connection.query_row(sql, [&firing.message.id], |row| row.get(0))?)
                }
                _ => TurnId(0),
            };
            if matches!(fired, Fired::Started { .. }) {
                answer_alone(connection, turn, &firing, answer.as_ref())?;
            }
            Ok(Some(Unattended { fired, turn }))
        };
        self.writer.write(change).await
    }

    /// [`Store::fire_routine`] for routines of one agent whose time came together, those of one
    /// owner in one project to be answered in one request.
    ///
    /// # Errors
    ///
    /// Fails when there is no such routine.
    pub async fn fire_routines_together(
        &self,
        firings: Vec<Firing>,
    ) -> Result<Vec<Fired>, StoreError> {
        let change = move |connection: &Connection| fire_together(connection, &firings);
        self.writer.write(change).await
    }
}

/// Ends the turn a run put in line before any bot takes it: with the answer of the recipe, or as
/// one with nothing to tell.
fn answer_alone(
    connection: &Connection,
    turn: TurnId,
    firing: &Firing,
    answer: Option<&(MessageId, String)>,
) -> Result<(), StoreError> {
    let at = firing.message.at;
    let sql = "UPDATE turns SET state = 'done', started_at = ?2, ended_at = ?2, cost_usd = 0,
        quiet = ?3 WHERE id = ?1";
    connection.execute(sql, params![turn.0, at, answer.is_none()])?;
    let sql = "UPDATE routines SET failures = 0 WHERE id = ?1";
    connection.execute(sql, [&firing.routine_id])?;
    let Some((id, text)) = answer else {
        return Ok(leave_quietly(connection, turn)?);
    };
    let sql = "SELECT agent_id FROM turns WHERE id = ?1";
    let bot: AgentId = connection.query_row(sql, [turn.0], |row| row.get(0))?;
    keep_told(connection, &firing.routine_id, &bot, Some(text))?;
    let sql = "INSERT INTO messages (id, conversation_id, agent_id, at, text)
        SELECT ?2, conversation_id, agent_id, ?3, ?4 FROM turns WHERE id = ?1";
    connection.execute(sql, params![turn.0, id, at, text])?;
    let sql = "UPDATE turns SET answer = ?2, seen = ?2 WHERE id = ?1";
    connection.execute(sql, params![turn.0, connection.last_insert_rowid()])?;
    Ok(())
}

/// Fires each, and has those of one owner in one project answered together: the turn of the first
/// answers the others too.
fn fire_together(connection: &Connection, firings: &[Firing]) -> Result<Vec<Fired>, StoreError> {
    let mut leads = HashMap::new();
    let mut fired = Vec::with_capacity(firings.len());
    for firing in firings {
        let one = fire_one(connection, firing.clone())?;
        if let Fired::Started {
            conversation_id, ..
        } = &one
        {
            // Those of another model, or level, are not answered in the same call.
            let sql = "SELECT r.project_id, r.person_id, t.id, r.model_engine, r.model,
                    r.model_effort
                FROM routines r
                JOIN turns t ON t.conversation_id = ?2 AND t.state = 'queued' WHERE r.id = ?1";
            let (key, turn) = connection.prepare_cached(sql)?.query_row(
                params![firing.routine_id, conversation_id],
                |row| {
                    let project: ProjectId = row.get(0)?;
                    let owner: PersonId = row.get(1)?;
                    let engine: Option<String> = row.get(3)?;
                    let model: Option<String> = row.get(4)?;
                    let effort: Option<String> = row.get(5)?;
                    let key = (project, owner, engine, model, effort);
                    Ok((key, row.get::<_, i64>(2)?))
                },
            )?;
            let lead = *leads.entry(key).or_insert(turn);
            if lead != turn {
                let sql = "UPDATE turns SET joined = ?2 WHERE id = ?1";
                connection
                    .prepare_cached(sql)?
                    .execute(params![turn, lead])?;
            }
        }
        fired.push(one);
    }
    Ok(fired)
}

/// The times that wait and could begin now, the longest waiting first. Those of a flow that was
/// paused are among them, to be let go.
fn ready_waiting(connection: &Connection) -> Result<Vec<(Routine, AgentId)>, StoreError> {
    let sql = "SELECT w.routine_id, w.agent_id FROM routine_waiting w
        JOIN routines o ON o.id = w.routine_id
        WHERE o.enabled AND w.agent_id NOT IN
            (SELECT id FROM agents WHERE paused_until IS NOT NULL)
        ORDER BY w.at";
    let waiting = connection
        .prepare_cached(sql)?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<Vec<(RoutineId, AgentId)>>>()?;
    let mut ready = Vec::new();
    for (id, bot) in waiting {
        let routine = one(connection, &id)?;
        let of = (!routine.plan.rules.also.is_empty()).then_some(&bot);
        let held = going(connection, &routine, of)? >= at_once(&routine.plan)
            || flow_going(connection, routine.plan.flow_id.as_ref())?;
        if routine.flow_paused || !held {
            ready.push((routine, bot));
        }
    }
    Ok(ready)
}

fn take_waiting(connection: &Connection) -> Result<Vec<(Routine, Vec<AgentId>)>, StoreError> {
    let mut taken: Vec<(Routine, Vec<AgentId>)> = Vec::new();
    for (routine, bot) in ready_waiting(connection)? {
        let sql = "DELETE FROM routine_waiting WHERE routine_id = ?1 AND agent_id = ?2";
        connection.execute(sql, params![routine.plan.id, bot])?;
        // Its flow waits: the time goes by, as those of the clock do.
        if routine.flow_paused {
            continue;
        }
        match taken
            .iter_mut()
            .find(|(one, _)| one.plan.id == routine.plan.id)
        {
            Some((_, bots)) => bots.push(bot),
            None => taken.push((routine, vec![bot])),
        }
    }
    Ok(taken)
}

/// Whether a routine has this flow running: one run of a flow at a time by a routine, whichever
/// routine it is.
fn flow_going(connection: &Connection, flow_id: Option<&FlowId>) -> rusqlite::Result<bool> {
    let sql = "SELECT EXISTS (SELECT 1 FROM flow_runs
        WHERE flow_id = ?1 AND state = 'running' AND routine_id IS NOT NULL)";
    connection.query_row(sql, [flow_id], |row| row.get(0))
}

/// How many runs of a routine may be going at once.
fn at_once(plan: &RoutinePlan) -> usize {
    match plan.rules.overlap {
        Some(Overlap::Together) => 2,
        _ => 1,
    }
}

/// How many of its runs have not ended: of one bot, when it has several.
fn going(
    connection: &Connection,
    routine: &Routine,
    bot: Option<&AgentId>,
) -> rusqlite::Result<usize> {
    let runs = match bot {
        Some(bot) => &runs(connection, &routine.plan.id, Some(bot), false)?,
        None => &routine.runs,
    };
    Ok(runs.iter().filter(|run| unfinished(run.status)).count())
}

/// What a time of the clock that found its bot at work does.
fn hold_back(connection: &Connection, routine: &Routine, firing: &Firing) -> rusqlite::Result<()> {
    let bot = firing.bot.as_ref().unwrap_or(&routine.plan.agent_id);
    let at = firing.message.at;
    if routine.plan.rules.overlap == Some(Overlap::Skip) {
        let sql = "UPDATE routines SET skipped_at = ?2, skipped_busy = 1 WHERE id = ?1";
        connection.execute(sql, params![firing.routine_id, at])?;
    } else {
        let sql = "INSERT OR IGNORE INTO routine_waiting (routine_id, agent_id, at)
            VALUES (?1, ?2, ?3)";
        connection.execute(sql, params![firing.routine_id, bot, at])?;
    }
    Ok(())
}

fn fire_one(connection: &Connection, firing: Firing) -> Result<Fired, StoreError> {
    let fired = fire_all(connection, std::slice::from_ref(&firing))?;
    fired
        .into_iter()
        .next()
        .ok_or(StoreError::NotFound("routine"))
}

/// Fires one run of a routine: the message of each of its bots that does it. What holds the whole
/// of it back is looked at once.
fn fire_all(connection: &Connection, firings: &[Firing]) -> Result<Vec<Fired>, StoreError> {
    let Some(first) = firings.first() else {
        return Ok(Vec::new());
    };
    let Firing {
        routine_id,
        message,
        next,
        delivery,
        runner,
        day,
        ..
    } = first;
    let routine = one(connection, routine_id)?;
    if let Some(next) = next {
        set_next(connection, routine_id, *next)?;
    }
    let held = |fired: Fired| Ok(vec![fired; firings.len()]);
    if let Some(delivery) = delivery {
        let sql = "SELECT EXISTS (SELECT 1 FROM routine_deliveries
            WHERE routine_id = ?1 AND delivery = ?2)";
        if connection.query_row(sql, params![routine_id, delivery], |row| row.get(0))? {
            return held(Fired::Repeated);
        }
    }
    // By hand a routine runs a flow that waits, and more often than it does by itself.
    let by_itself = runner.is_none();
    if by_itself && (routine.flow_paused || stand_ins::stops(connection, routine_id, message.at)?) {
        return held(Fired::Paused);
    }
    if by_itself && let Some(most) = routine.plan.rules.per_day {
        let sql = "SELECT iif(ran_day IS ?2, ran, 0) FROM routines WHERE id = ?1";
        let ran: u32 = connection.query_row(sql, params![routine_id, day], |row| row.get(0))?;
        if ran >= most {
            let sql = "UPDATE routines SET skipped_day = ?2, skipped_at = ?3, skipped_busy = 0
                WHERE id = ?1 AND skipped_day IS NOT ?2";
            connection.execute(sql, params![routine_id, day, message.at])?;
            return held(Fired::Full);
        }
    }
    let mut fired = Vec::with_capacity(firings.len());
    for firing in firings {
        let one = fire(connection, &routine, firing)?;
        if firing.clock && one == Fired::Busy {
            hold_back(connection, &routine, firing)?;
        }
        fired.push(one);
    }
    if !fired.iter().any(|one| matches!(one, Fired::Started { .. })) {
        return Ok(fired);
    }
    if by_itself {
        let sql = "UPDATE routines SET ran = iif(ran_day IS ?2, ran, 0) + 1, ran_day = ?2
            WHERE id = ?1";
        connection.execute(sql, params![routine_id, day])?;
    }
    if let Some(delivery) = delivery {
        let sql = "INSERT INTO routine_deliveries (routine_id, delivery, at) VALUES (?1, ?2, ?3)";
        connection.execute(sql, params![routine_id, delivery, message.at])?;
    }
    for sql in [
        "DELETE FROM routine_runs WHERE routine_id = ?1 AND rowid NOT IN (
            SELECT rowid FROM routine_runs WHERE routine_id = ?1 ORDER BY rowid DESC LIMIT ?2)",
        "DELETE FROM quiet_runs WHERE routine_id = ?1 AND rowid NOT IN (
            SELECT rowid FROM quiet_runs WHERE routine_id = ?1 ORDER BY rowid DESC LIMIT ?2)",
        "DELETE FROM routine_deliveries WHERE routine_id = ?1 AND delivery NOT IN (
            SELECT delivery FROM routine_deliveries WHERE routine_id = ?1
            ORDER BY at DESC LIMIT ?2)",
    ] {
        connection.execute(sql, params![routine_id, KEPT])?;
    }
    Ok(fired)
}

fn fire(connection: &Connection, routine: &Routine, firing: &Firing) -> Result<Fired, StoreError> {
    let Firing {
        routine_id,
        message,
        conversation_id,
        runner,
        news,
        bot,
        ..
    } = firing;
    let plan = &routine.plan;
    let flow_id = plan.flow_id.as_ref();
    // Each bot of several waits for its own run, not for those of the others.
    let going = going(connection, routine, bot.as_ref())?;
    if going >= at_once(plan) || flow_going(connection, flow_id)? {
        return Ok(Fired::Busy);
    }
    let agent_id = bot.as_ref().unwrap_or(&plan.agent_id);
    let other = *agent_id != plan.agent_id;
    let kept = if other {
        let sql = "SELECT conversation_id FROM routine_bots
            WHERE routine_id = ?1 AND agent_id = ?2";
        connection
            .query_row(sql, params![routine_id, agent_id], |row| row.get(0))
            .optional()?
            .flatten()
    } else {
        routine.conversation_id.clone()
    };
    // One run beside another goes to a conversation of its own, and leaves the usual one as is.
    let conversation_id = match kept.filter(|_| plan.place == Place::Same && going == 0) {
        Some(kept) => kept,
        None => {
            let sql = "SELECT owner FROM routines WHERE id = ?1";
            let owner: Option<PersonId> =
                connection.query_row(sql, [routine_id], |row| row.get(0))?;
            insert(
                connection,
                conversation_id,
                &routine.project_id,
                &plan.name,
                message.at,
                owner.as_ref(),
            )?;
            let sql = if other {
                "UPDATE routine_bots SET conversation_id = ?2
                    WHERE routine_id = ?1 AND agent_id = ?3"
            } else {
                "UPDATE routines SET conversation_id = ?2 WHERE id = ?1 AND agent_id = ?3"
            };
            if going == 0 {
                connection.execute(sql, params![routine_id, conversation_id, agent_id])?;
            }
            conversation_id.clone()
        }
    };
    // A flow puts its own first step in line.
    let sql = "SELECT person_id FROM routines WHERE id = ?1";
    let owner: PersonId = connection.query_row(sql, [routine_id], |row| row.get(0))?;
    // It asks what its owner wrote. Run by another, it must reach nobody's own things.
    let asker = match runner {
        Some(runner) if *runner != owner => "",
        _ => owner.as_str(),
    };
    let answering = match flow_id {
        Some(_) => &[],
        None => std::slice::from_ref(agent_id),
    };
    // A group kept to others since: held as a paused one, or it would be fired again at once.
    let may = group_pages::may_write(connection, &conversation_id, author(message));
    if matches!(may, Err(StoreError::Refused(_))) {
        return Ok(Fired::Paused);
    }
    may?;
    let mut joined = match receive(connection, &conversation_id, message, answering, asker)? {
        Sent::New { joined } => joined,
        Sent::Repeated => return Ok(Fired::Repeated),
    };
    let sql = "UPDATE messages SET routine = ?2 WHERE id = ?1";
    connection.execute(sql, params![message.id, plan.name])?;
    let run_id = match flow_id {
        Some(flow_id) => {
            let run_id = FlowRunId::random();
            flows::begin_run(
                connection,
                &run_id,
                flow_id,
                &conversation_id,
                message,
                Some(routine_id),
                None,
            )?;
            joined.push(agent_id.clone());
            Some(run_id)
        }
        None => None,
    };
    // The first step of a flow may begin by waiting for the person, on a message of its own.
    let news = news.as_ref();
    let news = news.and_then(|news| serde_json::to_string(news).ok());
    let sql = "INSERT INTO routine_runs (routine_id, at, agent_id, message, turn, run, asker, news)
        SELECT ?1, ?2, ?3, m.seq, t.id, ?5, ?6, ?7 FROM messages m JOIN turns t
            ON t.conversation_id = m.conversation_id AND t.agent_id = ?3
                AND t.state IN ('queued', 'waiting') AND t.run IS ?5
        WHERE m.id = ?4";
    connection.execute(
        sql,
        params![
            routine_id, message.at, agent_id, message.id, run_id, asker, news
        ],
    )?;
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

/// Keeps the start of what a run told, for a routine that remembers it.
fn keep_told(
    connection: &Connection,
    id: &RoutineId,
    bot: &AgentId,
    answer: Option<&str>,
) -> rusqlite::Result<()> {
    let Some(answer) = answer.filter(|answer| !answer.trim().is_empty()) else {
        return Ok(());
    };
    let mut end = answer.len().min(MOST_TOLD_BYTES);
    while !answer.is_char_boundary(end) {
        end -= 1;
    }
    for sql in [
        "UPDATE routines SET last_told = ?3 WHERE id = ?1 AND agent_id = ?2 AND remember",
        "UPDATE routine_bots SET last_told = ?3 WHERE routine_id = ?1 AND agent_id = ?2
            AND (SELECT remember FROM routines WHERE id = ?1)",
    ] {
        connection
            .prepare_cached(sql)?
            .execute(params![id, bot, &answer[..end]])?;
    }
    Ok(())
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
            conversation_id, next_at, off_reason, flow_id, ends_on, only_news, check_first,
            check_seen, watch, ring, model_engine, model, max_minutes, model_effort, missed,
            remember, per_day, skipped_at,
            (SELECT paused FROM flows f WHERE f.id = routines.flow_id), failures >= {FAILURES},
            overlap, skipped_busy
        FROM routines WHERE {filter}"
    );
    connection
        .prepare_cached(&sql)?
        .query_map(values, |row| {
            let id = row.get(0)?;
            let watch: Option<Watch> = row.get(17)?;
            // Only a watch keeps there what can be shown; other checks keep a mark of their own.
            let state = match &watch {
                Some(_) => row.get(16)?,
                None => None,
            };
            let mut also = Vec::new();
            let mut given_up = Vec::new();
            let sql = "SELECT agent_id, failures >= ?2 FROM routine_bots
                WHERE routine_id = ?1 ORDER BY position";
            let mut others = connection.prepare_cached(sql)?;
            let mut others = others.query(params![id, FAILURES])?;
            while let Some(other) = others.next()? {
                let agent: AgentId = other.get(0)?;
                if other.get(1)? {
                    given_up.push(agent.clone());
                }
                also.push(agent);
            }
            if row.get(28)? {
                given_up.push(row.get(2)?);
            }
            Ok(Routine {
                runs: runs(connection, &id, None, !also.is_empty())?,
                flow_paused: row.get::<_, Option<bool>>(27)?.unwrap_or_default(),
                skipped_at: row.get(26)?,
                skipped_busy: row.get(30)?,
                given_up,
                learned: recipes::learned(connection, &id)?,
                plan: RoutinePlan {
                    id,
                    name: row.get(1)?,
                    agent_id: row.get(2)?,
                    flow_id: row.get(12)?,
                    task: row.get(3)?,
                    on: row.get(4)?,
                    when: row.get(5)?,
                    zone: row.get(6)?,
                    place: row.get(7)?,
                    rules: Rules {
                        until: row.get(13)?,
                        only_news: row.get(14)?,
                        check: row.get(15)?,
                        watch,
                        ring: row.get(18)?,
                        model: model_of_routine(row.get(19)?, row.get(20)?, row.get(22)?),
                        max_minutes: row.get(21)?,
                        also,
                        missed: row.get(23)?,
                        remember: row.get(24)?,
                        per_day: row.get(25)?,
                        overlap: row.get(29)?,
                    },
                },
                project_id: row.get(8)?,
                conversation_id: row.get(9)?,
                next: row.get(10)?,
                off: row.get(11)?,
                seen: row.get(16)?,
                state,
            })
        })?
        .collect()
}

/// How each run went, which [`read_run`] reads, in the columns of [`RUN_COLUMNS`]. The routine is
/// `r.routine_id`, and `t` the turn that answered it.
pub(crate) const RUN_COLUMNS: &str = "SELECT r.at,
            CASE WHEN f.state = 'running' AND EXISTS (
                    SELECT 1 FROM turns s JOIN approvals a ON a.turn = s.id
                    WHERE s.run = f.id AND a.answer IS NULL) THEN 'waiting'
                WHEN f.id IS NOT NULL THEN f.state
                WHEN t.id IS NULL THEN 'stopped'
                WHEN t.state = 'running' AND EXISTS (
                    SELECT 1 FROM approvals WHERE turn = t.id AND answer IS NULL) THEN 'waiting'
                ELSE t.state END,
            CASE WHEN f.id IS NULL THEN t.ended_at - t.started_at
                ELSE f.ended_at - f.started_at END,
            CASE WHEN f.id IS NULL THEN t.cost_usd
                ELSE (SELECT sum(cost_usd) FROM turns WHERE run = f.id) END,
            m.conversation_id, m.id, 0, r.agent_id";
pub(crate) const RUN_TABLES: &str = "FROM routine_runs r JOIN messages m ON m.seq = r.message
        LEFT JOIN flow_runs f ON f.id = r.run
        LEFT JOIN turns t ON t.id = (
            SELECT max(x.id) FROM turns x
            WHERE x.conversation_id = m.conversation_id AND x.agent_id = r.agent_id
                AND (x.id = r.turn OR (x.id > r.turn AND NOT EXISTS (
                    SELECT 1 FROM messages p
                    WHERE p.conversation_id = x.conversation_id AND p.agent_id IS NULL
                        AND p.seq > r.message AND p.seq <= ifnull(x.seen, 9223372036854775807)))))";

/// How a run went is how the last turn that answered its message went: the one that was in line
/// for it, or a later try of it, before the person or the routine said anything else.
/// Those of one bot when `of` says which. With `several`, of each as many as of a routine of one,
/// and each says whose it is.
fn runs(
    connection: &Connection,
    id: &RoutineId,
    of: Option<&AgentId>,
    several: bool,
) -> rusqlite::Result<Vec<RoutineRun>> {
    let shown_runs = match several {
        true => SHOWN_RUNS * 3,
        false => SHOWN_RUNS,
    };
    let sql = format!(
        "{RUN_COLUMNS} {RUN_TABLES} WHERE r.routine_id = ?1 AND (?3 IS NULL OR r.agent_id = ?3)
        ORDER BY r.rowid DESC LIMIT ?2"
    );
    let mut shown = connection
        .prepare_cached(&sql)?
        .query_map(params![id, shown_runs, of], read_run)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let sql = "SELECT at, 'done', took_ms, cost_usd, conversation_id, message_id, 1, agent_id
        FROM quiet_runs WHERE routine_id = ?1 AND (?3 IS NULL OR agent_id = ?3)
        ORDER BY rowid DESC LIMIT ?2";
    let mut query = connection.prepare_cached(sql)?;
    for run in query.query_map(params![id, shown_runs, of], read_run)? {
        shown.push(run?);
    }
    shown.sort_by_key(|run| std::cmp::Reverse(run.at));
    shown.truncate(shown_runs as usize);
    if !several {
        shown.iter_mut().for_each(|run| run.agent_id = None);
    }
    Ok(shown)
}

/// Takes away what a run with nothing to tell wrote, keeping it in the history of its routine.
pub(crate) fn leave_quietly(connection: &Connection, turn: TurnId) -> rusqlite::Result<()> {
    let sql = "INSERT INTO quiet_runs
            (routine_id, at, conversation_id, message_id, took_ms, cost_usd, agent_id)
        SELECT r.routine_id, r.at, m.conversation_id, m.id, t.ended_at - t.started_at, t.cost_usd,
            r.agent_id
        FROM routine_runs r JOIN messages m ON m.seq = r.message JOIN turns t ON t.id = r.turn
        WHERE r.turn = ?1";
    connection.execute(sql, [turn.0])?;
    // The run goes with its message.
    let sql = "DELETE FROM messages WHERE seq IN (SELECT answer FROM turns WHERE id = ?1)
        OR seq IN (SELECT message FROM routine_runs WHERE turn = ?1)";
    connection.execute(sql, [turn.0])?;
    // The numbers of what was taken are given again: nothing may count them as read. And the
    // conversation goes back to where it was in the list.
    let sql = "UPDATE turns SET seen = (SELECT ifnull(max(seq), 0) FROM messages
        WHERE conversation_id = turns.conversation_id) WHERE id = ?1";
    connection.execute(sql, [turn.0])?;
    let sql = "UPDATE conversations SET updated_at = ifnull((SELECT max(at) FROM messages
            WHERE conversation_id = conversations.id), updated_at)
        WHERE id = (SELECT conversation_id FROM turns WHERE id = ?1)";
    connection.execute(sql, [turn.0])?;
    Ok(())
}

pub(crate) fn read_run(row: &Row<'_>) -> rusqlite::Result<RoutineRun> {
    Ok(RoutineRun {
        at: row.get(0)?,
        status: row.get(1)?,
        took_ms: row.get(2)?,
        spent_usd: row.get(3)?,
        conversation_id: row.get(4)?,
        message_id: row.get(5)?,
        quiet: row.get(6)?,
        agent_id: row.get(7)?,
    })
}

/// The sealed secret of an address, of the one row that `sql` picks by its id.
pub(crate) fn sealed_address(
    connection: &Connection,
    sql: &str,
    id: impl ToSql,
) -> rusqlite::Result<Option<Sealed>> {
    connection
        .prepare_cached(sql)?
        .query_row([id], |row| {
            Ok(Sealed {
                nonce: row.get(0)?,
                value: row.get(1)?,
                tail: String::new(),
            })
        })
        .optional()
}

fn model_of_routine(
    engine: Option<Engine>,
    model: Option<String>,
    effort: Option<String>,
) -> Option<RoutineModel> {
    engine.zip(model).map(|(engine, model)| RoutineModel {
        engine,
        model,
        effort,
    })
}

/// The model the routine that sent the latest message of a person has of its own, when what
/// answers it is its bot.
pub(crate) fn model_of_run(
    connection: &Connection,
    conversation_id: &ConversationId,
    latest: i64,
    agent_id: &AgentId,
) -> rusqlite::Result<Option<RoutineModel>> {
    let sql = "SELECT o.model_engine, o.model, o.model_effort FROM messages m
        JOIN routine_runs r ON r.message = m.seq AND r.agent_id = ?3
        JOIN routines o ON o.id = r.routine_id
        WHERE m.seq = (SELECT max(seq) FROM messages
                WHERE conversation_id = ?1 AND agent_id IS NULL AND seq <= ?2)
            AND o.flow_id IS NULL";
    let found = connection
        .prepare_cached(sql)?
        .query_row(params![conversation_id, latest, agent_id], |row| {
            Ok(model_of_routine(row.get(0)?, row.get(1)?, row.get(2)?))
        })
        .optional()?;
    Ok(found.flatten())
}

/// Saves a routine as [`Store::save_routine`] does.
pub(crate) fn write_routine(
    connection: &Connection,
    mut plan: RoutinePlan,
    project_id: ProjectId,
    next: Option<i64>,
    by: PersonId,
    at: i64,
) -> Result<(), StoreError> {
    if let Some(flow_id) = &plan.flow_id {
        let sql = "SELECT s.agent_id FROM flow_steps s JOIN flows f ON f.id = s.flow_id
            WHERE f.id = ?1 AND f.project_id = ?2 AND NOT f.proposed AND s.position = 0";
        plan.agent_id = connection
            .query_row(sql, params![flow_id, project_id], |row| row.get(0))
            .optional()?
            .ok_or(StoreError::NotFound("flow"))?;
    }
    let sql = "SELECT EXISTS (SELECT 1 FROM agents WHERE id = ?1 AND removed_at IS NULL
        AND retired_at IS NULL)";
    for agent_id in std::iter::once(&plan.agent_id).chain(&plan.rules.also) {
        if !connection.query_row(sql, [agent_id], |row| row.get::<_, bool>(0))? {
            return Err(StoreError::NotFound("agent"));
        }
    }
    let schedule = serde_json::to_string(&plan.when).unwrap_or_default();
    let check = plan.rules.check.as_ref();
    // Only strings, which always become JSON.
    let check = check.and_then(|check| serde_json::to_string(check).ok());
    let watch = plan.rules.watch.as_ref();
    let watch = watch.and_then(|watch| serde_json::to_string(watch).ok());
    // What a routine learned is of what it was asked and when: changed, it learns again.
    let sql = "DELETE FROM routine_recipes WHERE routine_id = ?1 AND NOT EXISTS (
        SELECT 1 FROM routines WHERE id = ?1 AND task = ?2 AND agent_id = ?3 AND schedule = ?4
            AND zone = ?5 AND place = ?6 AND only_news = ?7 AND check_first IS ?8
            AND watch IS ?9 AND flow_id IS ?10)";
    connection.execute(
        sql,
        params![
            plan.id,
            plan.task,
            plan.agent_id,
            schedule,
            plan.zone,
            plan.place,
            plan.rules.only_news,
            check,
            watch,
            plan.flow_id
        ],
    )?;
    if !plan.rules.also.is_empty() {
        // What several bots do is not learned as what one does.
        let sql = "DELETE FROM routine_recipes WHERE routine_id = ?1";
        connection.execute(sql, [&plan.id])?;
    }
    // What was told was of what was asked: asked something else, all is told again.
    let sql = "UPDATE routine_bots SET last_told = NULL WHERE routine_id = ?1 AND NOT EXISTS
        (SELECT 1 FROM routines WHERE id = ?1 AND task = ?2)";
    connection.execute(sql, params![plan.id, plan.task])?;
    // Saved by the person, it starts over: no failures counted, and not paused.
    let sql = "INSERT INTO routines (id, project_id, agent_id, name, task, enabled,
            schedule, zone, place, next_at, created_at, flow_id, person_id, ends_on,
            only_news, check_first, watch, owner, ring, model_engine, model, max_minutes,
            model_effort, missed, remember, per_day, overlap)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16,
            ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27)
        ON CONFLICT (id) DO UPDATE SET person_id = iif(task = ?5 AND flow_id IS ?12,
                person_id, ?13), agent_id = ?3, name = ?4, task = ?5, enabled = ?6,
            off_reason = NULL, schedule = ?7, zone = ?8, place = ?9, next_at = ?10,
            flow_id = ?12, ends_on = ?14, only_news = ?15, failures = 0, rested = 0,
            check_seen = iif(check_first IS ?16 AND watch IS ?17, check_seen, NULL),
            check_first = ?16, watch = ?17, ring = ?19, model_engine = ?20, model = ?21,
            max_minutes = ?22, model_effort = ?23, missed = ?24, remember = ?25, per_day = ?26,
            overlap = ?27,
            last_told = iif(?25 AND task = ?5 AND agent_id = ?3, last_told, NULL)";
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
            at,
            plan.flow_id,
            by,
            plan.rules.until,
            plan.rules.only_news,
            check,
            watch,
            owner_of_new(connection, &by)?,
            plan.rules.ring,
            plan.rules.model.as_ref().map(|one| one.engine),
            plan.rules.model.as_ref().map(|one| &one.model),
            plan.rules.max_minutes,
            plan.rules
                .model
                .as_ref()
                .and_then(|one| one.effort.as_ref()),
            // Only names, which always become JSON.
            plan.rules
                .missed
                .and_then(|missed| serde_json::to_string(&missed).ok()),
            plan.rules.remember,
            plan.rules.per_day,
            plan.rules
                .overlap
                .and_then(|overlap| serde_json::to_string(&overlap).ok())
        ],
    )?;
    write_bots(connection, &plan)?;
    // A time that waited was of the routine as it was.
    let sql = "DELETE FROM routine_waiting WHERE routine_id = ?1";
    connection.execute(sql, [&plan.id])?;
    // Whoever saves a routine is there: nothing is left to be answered.
    connection.execute("DELETE FROM away WHERE person_id = ?1", params![by])?;
    Ok(())
}

/// Keeps the bots after the first, each with where it writes and what it told while it is kept.
fn write_bots(connection: &Connection, plan: &RoutinePlan) -> rusqlite::Result<()> {
    let sql = "DELETE FROM routine_bots WHERE routine_id = ?1
        AND agent_id NOT IN (SELECT value FROM json_each(?2))";
    let kept = serde_json::to_string(&plan.rules.also).unwrap_or_default();
    connection.execute(sql, params![plan.id, kept])?;
    let sql = "INSERT INTO routine_bots (routine_id, agent_id, position) VALUES (?1, ?2, ?3)
        ON CONFLICT (routine_id, agent_id) DO UPDATE SET position = ?3, failures = 0";
    for (position, agent_id) in (1_i64..).zip(&plan.rules.also) {
        connection
            .prepare_cached(sql)?
            .execute(params![plan.id, agent_id, position])?;
    }
    Ok(())
}

/// Takes a bot out of the routines it shares with others: they go on without it. Where it was the
/// first, the second takes its place.
pub(crate) fn leave_shared(connection: &Connection, agent: &AgentId) -> rusqlite::Result<()> {
    let sql = "DELETE FROM routine_bots WHERE agent_id = ?1";
    connection.execute(sql, [agent])?;
    let sql = "UPDATE routines SET (agent_id, conversation_id, last_told, failures) =
            (SELECT agent_id, conversation_id, last_told, failures FROM routine_bots
                WHERE routine_id = routines.id ORDER BY position LIMIT 1)
        WHERE agent_id = ?1
            AND EXISTS (SELECT 1 FROM routine_bots WHERE routine_id = routines.id)";
    connection.execute(sql, [agent])?;
    let sql = "DELETE FROM routine_bots WHERE (routine_id, agent_id) IN
        (SELECT id, agent_id FROM routines)";
    connection.execute(sql, [])?;
    Ok(())
}
