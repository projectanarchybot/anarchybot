//! Flows: a path of steps, done by bots or by the person. Every step of a bot is an ordinary turn
//! in the conversation of the run, and what comes next is decided from the database, in the
//! transaction that ends the turn: a server that goes down between two steps neither repeats one
//! nor loses it. A way only leads to a later step; going back is its own thing, counted, so no
//! run goes round for ever.

mod batches;
mod brief;
mod late;
mod machine;
mod mend;
mod run;
mod versions;

use rusqlite::{Connection, OptionalExtension, Row, ToSql, params};
use serde::{Deserialize, Serialize};

pub use batches::{Batch, BatchItem, BatchNews, ItemToDo, MOST_ITEMS, NewBatch};
pub(crate) use brief::brief;
pub use brief::{Returned, StepBrief};
pub use late::Overdue;
pub use machine::{MOST_AT_ONCE, chooses, leading_to};
pub use mend::Mend;
pub(crate) use mend::usable as usable_step;
pub use run::{NOT_SO, is_not_so};
pub(crate) use run::{Opening, begin_run, open_run, settle, settled_by_answer, undecided};
pub use versions::{FlowVersion, Plan};

use crate::{
    AgentId, ApprovalId, Asked, BatchId, ConversationId, FailureKind, FlowId, FlowRunId, Late,
    NewMessage, PersonId, ProjectId, RunState, Sent, Sight, Stand, StepKind, Store, StoreError,
    TurnId,
    access::{owner_of_new, seen, used},
    approvals,
    binned::{self, Gone},
    conversations::{author, insert, receive, sender},
    items::{json, written},
    proposals::MOST_WAITING,
};

/// Stands for the tool in the request to go on, which no tool is: the bot of the step begins.
const STEP_TOOL: &str = "flow_step";
/// The same for a request that the answer itself settles: a step of the person, a way to choose
/// or whether to go on after going back too often. Nobody is sent back to work by it.
const CHOICE_TOOL: &str = "flow_way";

/// A step in a line, done by a bot: what an automation keeps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowStep {
    pub agent_id: AgentId,
    pub task: String,
    /// The person is asked before it begins.
    pub wait: bool,
}

/// From a step to a later one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Way {
    /// The position of the step it leads to, from 0.
    pub to: u32,
    /// When it is the one to take, in plain words. Where no way of a step says so and there is
    /// more than one, all of them are taken at once.
    #[serde(rename = "if", default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
}

impl Way {
    /// An empty `when` is none.
    #[must_use]
    pub fn new(to: u32, when: &str) -> Self {
        let when = (!when.is_empty()).then(|| when.to_owned());
        Self { to, when }
    }
}

/// From a step to an earlier one, with what is wrong, so that it is done again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SendBack {
    pub to: u32,
    /// How many times at most, after which the person is asked.
    pub times: u32,
}

/// How long a step may take, not counting what it waits for the person, and what is done then.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Deadline {
    pub minutes: u32,
    pub then: Late,
}

/// What is done when a step of a flow fails.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnFail {
    /// Times it is tried again by itself, when a service failed and nothing was done yet.
    pub retries: u32,
    /// It then goes to another bot, instead of only asking the person.
    pub hand: bool,
}

impl OnFail {
    fn is_none(&self) -> bool {
        *self == Self::default()
    }
}

/// A step of a flow.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PathStep {
    /// Absent for a step of the person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<AgentId>,
    pub task: String,
    /// The person is asked before it begins.
    pub wait: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Absent: on to the step after it, when there is one. Empty: the path ends here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ways: Option<Vec<Way>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back: Option<SendBack>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deadline: Option<Deadline>,
}

impl From<FlowStep> for PathStep {
    fn from(step: FlowStep) -> Self {
        Self {
            agent_id: Some(step.agent_id),
            task: step.task,
            wait: step.wait,
            ..Self::default()
        }
    }
}

/// The ways of a step that says none, of `count` steps.
#[must_use]
pub fn next_in_line(position: u32, count: usize) -> Vec<Way> {
    let to = position + 1;
    let there = (to as usize) < count;
    there.then(|| Way::new(to, "")).into_iter().collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Flow {
    pub id: FlowId,
    pub project_id: ProjectId,
    pub name: String,
    pub steps: Vec<PathStep>,
    #[serde(skip_serializing_if = "OnFail::is_none")]
    pub on_fail: OnFail,
    /// A bot proposed it: it does not run until the person accepts it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub proposed: bool,
    /// Nothing begins it by itself. By hand it still runs. Saving it does not change this.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub paused: bool,
}

/// A run to begin.
#[derive(Debug, Clone)]
pub struct Starting {
    pub run_id: FlowRunId,
    pub flow_id: FlowId,
    /// Made for the run when it does not exist.
    pub conversation_id: ConversationId,
    pub title: String,
    /// What the person asks.
    pub message: NewMessage,
}

/// A run as a conversation shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowRun {
    pub id: FlowRunId,
    pub flow_id: FlowId,
    pub conversation_id: ConversationId,
    pub name: String,
    pub state: RunState,
    /// Where it is, or where it stopped, from 0.
    pub step: u32,
    /// Its step waits for the person.
    pub waiting: bool,
    /// The person holds it where it is.
    pub paused: bool,
    pub steps: Vec<RunStep>,
    /// The list whose item it is done for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub batch: Option<BatchId>,
}

/// Where a step of a run stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum StepState {
    Done,
    Doing,
    /// Its bot is on another step of the run, and does this one after it.
    Lined,
    /// For the person.
    Waiting,
    Failed,
    /// It may still be reached.
    Next,
    NotTaken,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunStep {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<AgentId>,
    pub task: String,
    pub wait: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub ways: Vec<Way>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub back: Option<SendBack>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deadline: Option<Deadline>,
    pub state: StepState,
    /// The way the run left it by.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub taken: Option<u32>,
    /// Of a step a bot already did.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub took_ms: Option<i64>,
    /// When it was done.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub done_at: Option<i64>,
    /// Past its deadline.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub late: bool,
    /// Why the step that failed did, as the screens are told it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<&'static str>,
    /// Times it was tried again by itself.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub tried: bool,
    /// Another bot that could take over a step that failed or is late.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heir: Option<AgentId>,
}

/// What stopping leaves to be done: the running turns, which only the engine can stop, and the
/// requests it was waiting with.
#[derive(Debug, Default)]
pub struct Stopping {
    pub running: Vec<(TurnId, ConversationId, AgentId)>,
    pub cancelled: Vec<Asked>,
}

impl Store {
    /// The flows of a project, by name.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn flows(&self, project_id: ProjectId) -> Result<Vec<Flow>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT id, name, proposed, retries, hand, paused FROM flows
                WHERE project_id = ?1 ORDER BY name COLLATE NOCASE, id";
            let mut query = connection.prepare_cached(sql)?;
            let flows = query.query_map([&project_id], |row| {
                let id = row.get(0)?;
                Ok(Flow {
                    steps: steps(connection, &id)?,
                    name: row.get(1)?,
                    proposed: row.get(2)?,
                    paused: row.get(5)?,
                    on_fail: OnFail {
                        retries: row.get(3)?,
                        hand: row.get(4)?,
                    },
                    project_id: project_id.clone(),
                    id,
                })
            })?;
            Ok(flows.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Creates the flow, or changes it. It stays in its project. What was there before is kept as
    /// a version.
    ///
    /// # Errors
    ///
    /// Fails when there is no such project or agent, or with [`StoreError::NoRoom`] when too many
    /// proposals already wait.
    pub async fn put_flow(&self, flow: Flow, by: PersonId, at: i64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            // The very proposal that already waits is not put there twice.
            if flow.proposed && waits_already(connection, &flow)? {
                return Ok(());
            }
            let sql = "SELECT count(*) >= ?2 FROM flows WHERE project_id = ?1 AND proposed";
            if flow.proposed
                && connection.query_row(sql, params![flow.project_id, MOST_WAITING], |row| {
                    row.get(0)
                })?
            {
                return Err(StoreError::NoRoom("proposals"));
            }
            if !flow.proposed {
                versions::keep_first(connection, &flow.id, at)?;
            }
            let sql = "INSERT INTO flows (id, project_id, name, proposed, retries, hand)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                ON CONFLICT (id) DO UPDATE SET name = excluded.name, proposed = excluded.proposed,
                    retries = excluded.retries, hand = excluded.hand";
            connection.execute(
                sql,
                params![
                    flow.id,
                    flow.project_id,
                    flow.name,
                    flow.proposed,
                    flow.on_fail.retries,
                    flow.on_fail.hand
                ],
            )?;
            connection.execute("DELETE FROM flow_steps WHERE flow_id = ?1", [&flow.id])?;
            insert_steps(connection, "flow_steps (flow_id", &flow.id, &flow.steps)?;
            if let Some(first) = flow.steps.first().and_then(|step| step.agent_id.as_ref()) {
                let sql = "UPDATE routines SET agent_id = ?2 WHERE flow_id = ?1";
                connection.execute(sql, params![flow.id, first])?;
            }
            if !flow.proposed {
                versions::keep(connection, &flow.id, Some(&by), at)?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Has a flow wait, so that nothing begins it by itself, or has it go on. Saving it does
    /// not change this.
    ///
    /// # Errors
    ///
    /// Fails when there is no such flow.
    pub async fn pause_flow(&self, id: FlowId, paused: bool) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE flows SET paused = ?2 WHERE id = ?1";
            match connection.execute(sql, params![id, paused])? {
                0 => Err(StoreError::NotFound("flow")),
                _ => Ok(()),
            }
        };
        self.writer.write(change).await
    }

    /// Takes the flow away. What is running goes on, and the routines that ran it turn off.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_flow(&self, id: FlowId, by: PersonId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            binned::keeping(connection, Gone::Flow(&id), &by, |connection| {
                for sql in [
                    "DELETE FROM flows WHERE id = ?1",
                    "UPDATE routines SET enabled = 0, off_reason = 'flow', next_at = NULL
                        WHERE flow_id = ?1",
                ] {
                    connection.execute(sql, [&id])?;
                }
                Ok(())
            })
        };
        self.writer.write(change).await
    }

    /// Accepts a flow a bot proposed.
    ///
    /// # Errors
    ///
    /// Fails when there is no such flow.
    pub async fn accept_flow(&self, id: FlowId, by: PersonId, at: i64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE flows SET proposed = 0 WHERE id = ?1";
            if connection.execute(sql, [&id])? == 0 {
                return Err(StoreError::NotFound("flow"));
            }
            Ok(versions::keep(connection, &id, Some(&by), at)?)
        };
        self.writer.write(change).await
    }

    /// Writes the request and puts the first step in line, all or nothing. Asking again with the
    /// same message is harmless.
    ///
    /// # Errors
    ///
    /// Fails when there is no such flow or conversation, or an agent of a step was removed.
    pub async fn start_flow(&self, starting: Starting) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let Starting {
                run_id,
                flow_id,
                conversation_id,
                title,
                message,
            } = &starting;
            let sql = "SELECT project_id FROM flows WHERE id = ?1";
            let project_id = connection
                .query_row(sql, [flow_id], |row| row.get(0))
                .optional()?
                .ok_or(StoreError::NotFound("flow"))?;
            let by = sender(message);
            usable(connection, flow_id, &by)?;
            insert(
                connection,
                conversation_id,
                &project_id,
                title,
                message.at,
                owner_of_new(connection, &by)?.as_ref(),
            )?;
            if matches!(
                receive(connection, conversation_id, message, &[], author(message))?,
                Sent::Repeated
            ) {
                return Ok(());
            }
            begin_run(
                connection,
                run_id,
                flow_id,
                conversation_id,
                message,
                None,
                None,
            )
        };
        self.writer.write(change).await
    }

    /// Ends a run where it is.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn stop_flow(&self, id: FlowRunId, at: i64) -> Result<Stopping, StoreError> {
        let change = move |connection: &Connection| {
            let mut stopping = Stopping::default();
            stop(connection, &id, at, &mut stopping)?;
            Ok(stopping)
        };
        self.writer.write(change).await
    }

    /// Keeps what the person added when letting a step go on: for the step itself, or, when the
    /// answer settles it, for the steps after it. Nothing happens to a request that is not one of
    /// a step still waiting.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn add_to_step(&self, id: ApprovalId, added: String) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE flow_run_steps SET added = iif(asked.tool = ?4, added, ?2),
                    said = iif(asked.tool = ?4, ?2, said)
                FROM (SELECT t.run, t.run_step, a.tool FROM approvals a
                    JOIN turns t ON t.id = a.turn
                    WHERE a.id = ?1 AND a.kind = ?3 AND a.answer IS NULL) AS asked
                WHERE run_id = asked.run AND position = asked.run_step";
            connection.execute(sql, params![id, added, StepKind::Step, CHOICE_TOOL])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Keeps the way the person chooses with their answer. Nothing happens to a request that is
    /// not of a way still to choose.
    ///
    /// # Errors
    ///
    /// Fails with [`StoreError::Refused`] when the step does not lead there.
    pub async fn choose_way(&self, id: ApprovalId, to: u32) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let Some((run_id, position, ways)) = run::asked_ways(connection, &id)? else {
                return Ok(());
            };
            if !ways.iter().any(|way| way.to == to) {
                return Err(StoreError::Refused(
                    "the step does not lead there".to_owned(),
                ));
            }
            let sql = "UPDATE flow_run_steps SET chosen = ?3 WHERE run_id = ?1 AND position = ?2";
            connection.execute(sql, params![run_id, position, to])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The ways a request waits for the person to choose between, when it does.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn ways_asked(&self, id: ApprovalId) -> Result<Vec<Way>, StoreError> {
        self.read(move |connection| {
            let asked = run::asked_ways(connection, &id)?;
            let ways = asked.map(|(.., ways)| ways).unwrap_or_default();
            Ok(if chooses(&ways) { ways } else { Vec::new() })
        })
        .await
    }

    /// Keeps the way the bot of a turn chose for its step.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn take_way(&self, turn: TurnId, to: u32) -> Result<(), StoreError> {
        self.of_step(turn, "chosen", to).await
    }

    /// Keeps what the bot of a turn says is wrong with what it received, so that it is done again.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn send_back(&self, turn: TurnId, wrong: String) -> Result<(), StoreError> {
        self.of_step(turn, "wrong", wrong).await
    }

    /// Writes `value` in a column of the step a turn is on.
    async fn of_step(
        &self,
        turn: TurnId,
        column: &'static str,
        value: impl ToSql + Send + 'static,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = format!(
                "UPDATE flow_run_steps SET {column} = ?2 WHERE (run_id, position) =
                    (SELECT run, run_step FROM turns WHERE id = ?1)"
            );
            connection.execute(&sql, params![turn.0, value])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Keeps why the bot of a turn gave up on the item its run is done for.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn give_up_item(&self, turn: TurnId, why: String) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE flow_runs SET why = ?2
                WHERE id = (SELECT run FROM turns WHERE id = ?1) AND batch IS NOT NULL";
            connection.execute(sql, params![turn.0, why])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Notes that a turn did something that may not be done twice. Without waiting.
    pub fn turn_touched(&self, turn: TurnId) {
        self.writer.write_later(move |connection| {
            let sql = "UPDATE turns SET touched = 1 WHERE id = ?1 AND run IS NOT NULL";
            connection.prepare_cached(sql)?.execute([turn.0])?;
            Ok(())
        });
    }

    /// Whether the run of a turn still goes on, and whether the step of the turn has another one,
    /// as when it is tried again.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn goes_on(&self, turn: TurnId) -> Result<(bool, bool), StoreError> {
        self.read(move |connection| {
            let sql = "SELECT r.state = ?2, EXISTS (SELECT 1 FROM turns n
                    WHERE n.run = t.run AND n.run_step = t.run_step AND n.id > t.id)
                FROM turns t JOIN flow_runs r ON r.id = t.run WHERE t.id = ?1";
            let found = connection
                .prepare_cached(sql)?
                .query_row(params![turn.0, RunState::Running], |row| {
                    Ok((row.get(0)?, row.get(1)?))
                })
                .optional()?;
            Ok(found.unwrap_or_default())
        })
        .await
    }

    /// The requests to go on that nobody was told of yet. Each is given once.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn take_step_requests(&self) -> Result<Vec<Asked>, StoreError> {
        let change = move |connection: &Connection| Ok(approvals::take_unannounced(connection)?);
        self.writer.write(change).await
    }

    /// The runs shown in the conversations of a project: of each, the latest, while it runs, or
    /// after it did not end well until the person says something else there.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn flow_runs(
        &self,
        project_id: ProjectId,
        sight: Sight,
    ) -> Result<Vec<FlowRun>, StoreError> {
        self.read(move |connection| {
            let seen = seen("c", 2);
            let sql = format!(
                "SELECT r.id, r.flow_id, r.conversation_id, r.name, r.state, r.step,
                    EXISTS (SELECT 1 FROM turns t JOIN approvals a ON a.turn = t.id
                        WHERE t.run = r.id AND a.answer IS NULL), r.paused, r.batch
                FROM flow_runs r JOIN conversations c ON c.id = r.conversation_id
                WHERE c.project_id = ?1 AND c.removed_at IS NULL AND {seen}
                    AND r.rowid = (SELECT max(rowid) FROM flow_runs
                        WHERE conversation_id = r.conversation_id)
                    AND (r.state = 'running' OR r.state <> 'done' AND NOT EXISTS (
                        SELECT 1 FROM messages m WHERE m.conversation_id = r.conversation_id
                            AND m.agent_id IS NULL AND m.seq > r.request))"
            );
            let mut query = connection.prepare_cached(&sql)?;
            let runs =
                query.query_map(params![project_id, sight], |row| read_run(connection, row))?;
            Ok(runs.collect::<Result<_, _>>()?)
        })
        .await
    }
}

/// Fails when some bot of a flow is not `person`'s to use.
fn usable(connection: &Connection, flow_id: &FlowId, person: &PersonId) -> Result<(), StoreError> {
    let kept = format!(
        "SELECT 1 FROM flow_steps s JOIN agents a ON a.id = s.agent_id
            WHERE s.flow_id = ?1 AND NOT {} LIMIT 1",
        used("a", "?2")
    );
    let mut query = connection.prepare_cached(&kept)?;
    if query.exists(params![flow_id, person])? {
        return Err(StoreError::NotFound("agent"));
    }
    Ok(())
}

/// Ends a run, with what it was doing and waiting with.
fn stop(
    connection: &Connection,
    id: &FlowRunId,
    at: i64,
    stopping: &mut Stopping,
) -> rusqlite::Result<()> {
    run::end(connection, id, RunState::Stopped, at)?;
    stop_turns(connection, id, None, at, stopping)
}

/// Stops the turns of a run, or of one of its steps.
fn stop_turns(
    connection: &Connection,
    id: &FlowRunId,
    step: Option<u32>,
    at: i64,
    stopping: &mut Stopping,
) -> rusqlite::Result<()> {
    stopping
        .cancelled
        .extend(approvals::cancel_run(connection, id, step, at)?);
    let sql = "UPDATE turns SET state = 'stopped', ended_at = ?2
        WHERE run = ?1 AND ifnull(run_step = ?3, 1)
            AND state IN ('queued', 'waiting', 'limit', 'paused')";
    connection.execute(sql, params![id, at, step])?;
    let sql = "SELECT id, conversation_id, agent_id FROM turns
        WHERE run = ?1 AND ifnull(run_step = ?2, 1) AND state = 'running'";
    let mut query = connection.prepare_cached(sql)?;
    let running = query.query_map(params![id, step], |row| {
        Ok((TurnId(row.get(0)?), row.get(1)?, row.get(2)?))
    })?;
    for turn in running {
        stopping.running.push(turn?);
    }
    Ok(())
}

/// Whether another flow of the project, proposed and not yet accepted, is this one.
fn waits_already(connection: &Connection, flow: &Flow) -> rusqlite::Result<bool> {
    let sql = "SELECT id FROM flows WHERE project_id = ?1 AND name = ?2 AND proposed AND id <> ?3";
    let others = connection
        .prepare_cached(sql)?
        .query_map(params![flow.project_id, flow.name, flow.id], |row| {
            row.get(0)
        })?
        .collect::<rusqlite::Result<Vec<FlowId>>>()?;
    for other in others {
        if steps(connection, &other)? == flow.steps {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Keeps the steps of a flow or of a run, with every way written out. `into` is the table and
/// the name of the column of its owner.
fn insert_steps(
    connection: &Connection,
    into: &'static str,
    owner: &impl ToSql,
    steps: &[PathStep],
) -> rusqlite::Result<()> {
    let sql = format!(
        "INSERT INTO {into}, position, agent_id, task, wait, title, ways, back, deadline)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)"
    );
    let mut insert = connection.prepare_cached(&sql)?;
    for (position, step) in (0_u32..).zip(steps) {
        let ways = step.ways.clone();
        insert.execute(params![
            owner,
            position,
            step.agent_id,
            step.task,
            step.wait,
            step.title,
            written(&ways.unwrap_or_else(|| next_in_line(position, steps.len()))),
            step.back.as_ref().map(written),
            step.deadline.as_ref().map(written),
        ])?;
    }
    Ok(())
}

fn steps(connection: &Connection, flow_id: &FlowId) -> rusqlite::Result<Vec<PathStep>> {
    let sql = "SELECT agent_id, task, wait, title, ways, back, deadline FROM flow_steps
        WHERE flow_id = ?1 ORDER BY position";
    let mut steps = connection
        .prepare_cached(sql)?
        .query_map([flow_id], |row| {
            Ok(PathStep {
                agent_id: row.get(0)?,
                task: row.get(1)?,
                wait: row.get(2)?,
                title: row.get(3)?,
                ways: json(row, 4)?,
                back: json(row, 5)?,
                deadline: json(row, 6)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let count = steps.len();
    // A line is told without its ways, so that whoever moves a step changes only the order.
    for (position, step) in (0_u32..).zip(&mut steps) {
        if step.ways == Some(next_in_line(position, count)) {
            step.ways = None;
        }
    }
    Ok(steps)
}

fn read_run(connection: &Connection, row: &Row<'_>) -> rusqlite::Result<FlowRun> {
    let id: FlowRunId = row.get(0)?;
    let state: RunState = row.get(4)?;
    // The turns of a step since it was last entered.
    let turns = "FROM turns t WHERE t.run = s.run_id AND t.run_step = s.position
        AND (s.entered_at IS NULL OR t.started_at IS NULL OR t.started_at >= s.entered_at)";
    let latest = "(SELECT max(id) FROM turns WHERE run = s.run_id AND run_step = s.position)";
    let sql = format!(
        "SELECT s.agent_id, s.task, s.wait, s.title, s.ways, s.chosen, s.state,
            (SELECT t.ended_at - t.started_at {turns} AND t.state = 'done'
                AND t.started_at IS NOT NULL ORDER BY t.id DESC LIMIT 1),
            (SELECT max(t.ended_at) {turns} AND t.state = 'done'),
            s.back, s.deadline, s.late_at IS NOT NULL AND s.state = 'on', s.tries > 0,
            l.state, l.failure,
            EXISTS (SELECT 1 FROM approvals a WHERE a.turn = l.id AND a.answer IS NULL),
            EXISTS (SELECT 1 FROM turns o WHERE o.run = s.run_id AND o.agent_id = s.agent_id
                AND o.run_step <> s.position AND o.state = 'running')
        FROM flow_run_steps s LEFT JOIN turns l ON l.id = {latest}
        WHERE s.run_id = ?1 ORDER BY s.position"
    );
    let mut query = connection.prepare_cached(&sql)?;
    let mut rows = query.query([&id])?;
    let mut steps: Vec<RunStep> = Vec::new();
    while let Some(row) = rows.next()? {
        let stand: Stand = row.get(6)?;
        let ways: Vec<Way> = json(row, 4)?.unwrap_or_default();
        let waiting: bool = row.get(15)?;
        let lined: bool = row.get::<_, Option<String>>(13)?.as_deref() == Some("queued")
            && row.get::<_, bool>(16)?;
        let stands = match stand {
            Stand::Done => StepState::Done,
            Stand::On if waiting => StepState::Waiting,
            Stand::On if lined => StepState::Lined,
            Stand::On => StepState::Doing,
            Stand::Failed => StepState::Failed,
            Stand::Wait if state == RunState::Running => StepState::Next,
            Stand::Wait | Stand::Off | Stand::Stopped => StepState::NotTaken,
        };
        let chosen: Option<u32> = row.get(5)?;
        let only = match ways.as_slice() {
            [only] => Some(only.to),
            _ => None,
        };
        let late: bool = row.get(11)?;
        let why = row
            .get::<_, Option<FailureKind>>(14)?
            .filter(|_| stand == Stand::Failed)
            .map(FailureKind::told);
        let position = u32::try_from(steps.len()).unwrap_or(u32::MAX);
        let heir = if late || stand == Stand::Failed {
            run::heir(connection, &id, position)?
        } else {
            None
        };
        steps.push(RunStep {
            agent_id: row.get(0)?,
            task: row.get(1)?,
            wait: row.get(2)?,
            title: row.get(3)?,
            back: json(row, 9)?,
            deadline: json(row, 10)?,
            taken: chosen.or(only).filter(|_| stand == Stand::Done),
            took_ms: row.get(7)?,
            done_at: row.get(8)?,
            late,
            why,
            tried: row.get(12)?,
            heir,
            state: stands,
            ways,
        });
    }
    Ok(FlowRun {
        paused: row.get(7)?,
        batch: row.get(8)?,
        flow_id: row.get(1)?,
        conversation_id: row.get(2)?,
        name: row.get(3)?,
        state,
        step: row.get(5)?,
        waiting: row.get(6)?,
        steps,
        id,
    })
}
#[cfg(test)]
mod tests {
    use anyhow::Result;

    use super::*;
    use crate::schema::upgraded;

    /// The migrations before this one.
    const BEFORE: usize = 23;

    #[test]
    fn a_flow_and_its_run_of_before_become_a_path() -> Result<()> {
        // Only the rows of the flow matter here, not whom they point to.
        let connection = upgraded(
            BEFORE,
            "PRAGMA foreign_keys = OFF;
             INSERT INTO flows (id, project_id, name) VALUES ('f', 'p', 'Publicar');
             INSERT INTO flow_steps (flow_id, position, agent_id, task, wait)
                 VALUES ('f', 0, 'nina', 'um', 0), ('f', 1, 'ivo', 'dois', 1);
             INSERT INTO flow_run_steps (run_id, position, agent_id, task, wait, added)
                 VALUES ('r', 0, 'nina', 'um', 0, NULL), ('r', 1, 'ivo', 'dois', 1, 'já');",
        )?;

        let flow = steps(&connection, &"f".parse()?)?;
        assert_eq!(flow.len(), 2);
        assert!(flow.iter().all(|step| step.ways.is_none()), "{flow:?}");
        let sql = "SELECT group_concat(ways || ifnull(added, ''), ';') FROM
            (SELECT ways, added FROM flow_run_steps ORDER BY position)";
        let run: String = connection.query_row(sql, [], |row| row.get(0))?;
        assert_eq!(run, r#"[{"to":1}];[]já"#);
        Ok(())
    }
}
