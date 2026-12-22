//! Flows: steps in order, one agent in each. Every step is an ordinary turn in the conversation
//! of the run, and what comes next is decided from the database, in the transaction that ends the
//! turn: a server that goes down between two steps neither repeats one nor loses it.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use crate::{
    AgentId, ApprovalId, Asked, AutomationState, ConversationId, FlowId, FlowRunId, Guard,
    MessageId, NewMessage, ProjectId, RoutineId, RunState, Sent, StepKind, Store, StoreError,
    TurnId, TurnState, approvals,
    conversations::{author, insert, join, receive},
};

/// Longer than other requests: a flow often waits for a person who is away.
const STEP_REQUEST_LASTS: i64 = 7 * 24 * 60 * 60 * 1000;
/// Stands for the tool in the request to go on, which no tool is.
const STEP_TOOL: &str = "flow_step";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowStep {
    pub agent_id: AgentId,
    pub task: String,
    /// The person is asked before it begins.
    pub wait: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Flow {
    pub id: FlowId,
    pub project_id: ProjectId,
    pub name: String,
    pub steps: Vec<FlowStep>,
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
    pub steps: Vec<RunStep>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunStep {
    pub agent_id: AgentId,
    pub task: String,
    pub wait: bool,
    /// Of a step already done.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub took_ms: Option<i64>,
}

/// What the turn of a step is given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepBrief {
    pub flow: String,
    /// What the person asked, which opened the run.
    pub request: String,
    /// Who did each step before, and the last thing they said.
    pub delivered: Vec<(String, String)>,
    pub task: String,
    /// What the person added when letting it go on.
    pub added: Option<String>,
    /// Nothing comes after it.
    pub last: bool,
    /// Set for the run of an automation.
    pub guard: Option<Guard>,
    /// What has to be so for anything to be done, told to the first step.
    pub condition: Option<String>,
}

impl Store {
    /// The flows of a project, by name.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn flows(&self, project_id: ProjectId) -> Result<Vec<Flow>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT id, name FROM flows WHERE project_id = ?1
                ORDER BY name COLLATE NOCASE, id";
            let mut query = connection.prepare_cached(sql)?;
            let flows = query.query_map([&project_id], |row| {
                let id = row.get(0)?;
                Ok(Flow {
                    steps: steps(connection, &id)?,
                    name: row.get(1)?,
                    project_id: project_id.clone(),
                    id,
                })
            })?;
            Ok(flows.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Creates the flow, or changes it. It stays in its project.
    ///
    /// # Errors
    ///
    /// Fails when there is no such project or agent.
    pub async fn put_flow(&self, flow: Flow) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO flows (id, project_id, name) VALUES (?1, ?2, ?3)
                ON CONFLICT (id) DO UPDATE SET name = excluded.name";
            connection.execute(sql, params![flow.id, flow.project_id, flow.name])?;
            connection.execute("DELETE FROM flow_steps WHERE flow_id = ?1", [&flow.id])?;
            let sql = "INSERT INTO flow_steps (flow_id, position, agent_id, task, wait)
                VALUES (?1, ?2, ?3, ?4, ?5)";
            let mut insert = connection.prepare_cached(sql)?;
            for (position, step) in (0_u32..).zip(&flow.steps) {
                insert.execute(params![
                    flow.id,
                    position,
                    step.agent_id,
                    step.task,
                    step.wait
                ])?;
            }
            if let Some(first) = flow.steps.first() {
                let sql = "UPDATE routines SET agent_id = ?2 WHERE flow_id = ?1";
                connection.execute(sql, params![flow.id, first.agent_id])?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Takes the flow away. What is running goes on, and the routines that ran it turn off.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_flow(&self, id: FlowId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            for sql in [
                "DELETE FROM flows WHERE id = ?1",
                "UPDATE routines SET enabled = 0, off_reason = 'flow', next_at = NULL
                    WHERE flow_id = ?1",
            ] {
                connection.execute(sql, [&id])?;
            }
            Ok(())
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
            insert(connection, conversation_id, &project_id, title, message.at)?;
            if matches!(
                receive(connection, conversation_id, message, &[], author(message))?,
                Sent::Repeated
            ) {
                return Ok(());
            }
            begin_run(connection, run_id, flow_id, conversation_id, message, None)
        };
        self.writer.write(change).await
    }

    /// Ends a run where it is. Returns its running turn, which only the engine can stop, with
    /// where and whose it is, and the request it was waiting with.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn stop_flow(
        &self,
        id: FlowRunId,
        at: i64,
    ) -> Result<(Option<(TurnId, ConversationId, AgentId)>, Vec<Asked>), StoreError> {
        let change = move |connection: &Connection| {
            end(connection, &id, RunState::Stopped, at)?;
            let cancelled = approvals::cancel_run(connection, &id, at)?;
            let sql = "UPDATE turns SET state = 'stopped', ended_at = ?2
                WHERE run = ?1 AND state IN ('queued', 'waiting', 'limit', 'paused')";
            connection.execute(sql, params![id, at])?;
            let sql = "SELECT id, conversation_id, agent_id FROM turns
                WHERE run = ?1 AND state = 'running'";
            let running = connection
                .query_row(sql, [&id], |row| {
                    Ok((TurnId(row.get(0)?), row.get(1)?, row.get(2)?))
                })
                .optional()?;
            Ok((running, cancelled))
        };
        self.writer.write(change).await
    }

    /// Keeps what the person added when letting a step go on. Nothing happens to a request that
    /// is not one of a step still waiting.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn add_to_step(&self, id: ApprovalId, added: String) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE flow_run_steps SET added = ?2 WHERE (run_id, position) =
                (SELECT t.run, t.run_step FROM approvals a JOIN turns t ON t.id = a.turn
                    WHERE a.id = ?1 AND a.kind = ?3 AND a.answer IS NULL)";
            connection.execute(sql, params![id, added, StepKind::Step])?;
            Ok(())
        };
        self.writer.write(change).await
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
    pub async fn flow_runs(&self, project_id: ProjectId) -> Result<Vec<FlowRun>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT r.id, r.flow_id, r.conversation_id, r.name, r.state, r.step,
                    EXISTS (SELECT 1 FROM turns t JOIN approvals a ON a.turn = t.id
                        WHERE t.run = r.id AND a.answer IS NULL)
                FROM flow_runs r JOIN conversations c ON c.id = r.conversation_id
                WHERE c.project_id = ?1 AND c.removed_at IS NULL
                    AND r.rowid = (SELECT max(rowid) FROM flow_runs
                        WHERE conversation_id = r.conversation_id)
                    AND (r.state = 'running' OR r.state <> 'done' AND NOT EXISTS (
                        SELECT 1 FROM messages m WHERE m.conversation_id = r.conversation_id
                            AND m.agent_id IS NULL AND m.seq > r.request))";
            let mut query = connection.prepare_cached(sql)?;
            let runs = query.query_map([&project_id], |row| read_run(connection, row))?;
            Ok(runs.collect::<Result<_, _>>()?)
        })
        .await
    }
}

/// Keeps the steps as they are now, and puts the first one in line.
pub(crate) fn begin_run(
    connection: &Connection,
    run_id: &FlowRunId,
    flow_id: &FlowId,
    conversation_id: &ConversationId,
    request: &NewMessage,
    routine_id: Option<&RoutineId>,
) -> Result<(), StoreError> {
    let sql = "SELECT name FROM flows WHERE id = ?1";
    let name: String = connection
        .query_row(sql, [flow_id], |row| row.get(0))
        .optional()?
        .ok_or(StoreError::NotFound("flow"))?;
    let steps = steps(connection, flow_id)?;
    open_run(
        connection,
        &Opening {
            run_id,
            flow_id,
            name: &name,
            conversation_id,
            request,
            routine_id,
            steps: &steps,
            guard: None,
            condition: None,
        },
    )
}

/// A run about to be kept: of a flow, or of an automation, which keeps its steps with itself.
pub(crate) struct Opening<'a> {
    pub(crate) run_id: &'a FlowRunId,
    pub(crate) flow_id: &'a FlowId,
    pub(crate) name: &'a str,
    pub(crate) conversation_id: &'a ConversationId,
    /// The message that asked for it, already kept.
    pub(crate) request: &'a NewMessage,
    pub(crate) routine_id: Option<&'a RoutineId>,
    pub(crate) steps: &'a [FlowStep],
    pub(crate) guard: Option<Guard>,
    pub(crate) condition: Option<&'a str>,
}

/// Keeps a run with its steps, and puts the first one in line.
pub(crate) fn open_run(connection: &Connection, run: &Opening<'_>) -> Result<(), StoreError> {
    let sql = "SELECT EXISTS (SELECT 1 FROM agents WHERE id = ?1 AND removed_at IS NULL)";
    for step in run.steps {
        if !connection.query_row(sql, [&step.agent_id], |row| row.get::<_, bool>(0))? {
            return Err(StoreError::NotFound("agent"));
        }
    }
    let sql = "INSERT INTO flow_runs (id, flow_id, conversation_id, name, request, routine_id,
            state, step, started_at, guard, condition)
        SELECT ?1, ?2, ?3, ?4, seq, ?6, ?7, 0, ?8, ?9, ?10 FROM messages WHERE id = ?5";
    connection.execute(
        sql,
        params![
            run.run_id,
            run.flow_id,
            run.conversation_id,
            run.name,
            run.request.id,
            run.routine_id,
            RunState::Running,
            run.request.at,
            run.guard,
            run.condition
        ],
    )?;
    let sql = "INSERT INTO flow_run_steps (run_id, position, agent_id, task, wait)
        VALUES (?1, ?2, ?3, ?4, ?5)";
    let mut insert = connection.prepare_cached(sql)?;
    for (position, step) in (0_u32..).zip(run.steps) {
        insert.execute(params![
            run.run_id,
            position,
            step.agent_id,
            step.task,
            step.wait
        ])?;
    }
    enter(connection, run.run_id, 0, run.request.at)
}

/// The one word a bot answers with when what an automation asks to be so is not.
pub const NOT_SO: &str = "SKIP";

/// Whether an answer says just that, however it dresses the word.
#[must_use]
pub fn is_not_so(answer: &str) -> bool {
    let word = answer.trim_matches(|one: char| !one.is_alphanumeric());
    word.eq_ignore_ascii_case(NOT_SO)
}

/// A run that goes on: its step, whether its agent is gone, its turn and what it judged.
type Going = (FlowRunId, u32, bool, Option<TurnState>, Option<String>);

/// Looks at every run that goes on, and takes the next step of the ones whose turn ended. Called
/// in the same transaction as whatever ended it, and harmless to call again.
pub(crate) fn settle(connection: &Connection, at: i64) -> Result<(), StoreError> {
    let sql = "SELECT r.id, r.step, a.removed_at IS NOT NULL,
            (SELECT state FROM turns WHERE run = r.id AND run_step = r.step
                ORDER BY id DESC LIMIT 1),
            CASE WHEN r.step = 0 AND r.condition IS NOT NULL AND r.guard <> 'test' THEN
                (SELECT m.text FROM turns t JOIN messages m ON m.seq = t.answer
                    WHERE t.run = r.id AND t.run_step = 0 ORDER BY t.id DESC LIMIT 1) END
        FROM flow_runs r
        JOIN flow_run_steps s ON s.run_id = r.id AND s.position = r.step
        JOIN agents a ON a.id = s.agent_id
        WHERE r.state = 'running'";
    let going = connection
        .prepare_cached(sql)?
        .query_map([], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<Going>>>()?;
    for (id, step, removed, turn, judged) in going {
        match turn {
            // A turn taken out of the line is one that will not run.
            _ if removed => end(connection, &id, RunState::Failed, at)?,
            None | Some(TurnState::Stopped) => end(connection, &id, RunState::Stopped, at)?,
            Some(TurnState::Failed) => end(connection, &id, RunState::Failed, at)?,
            // What it asked to be so was not: nothing comes after.
            Some(TurnState::Done) if judged.as_deref().is_some_and(is_not_so) => {
                let sql = "UPDATE automation_runs SET state = ?2 WHERE run = ?1";
                connection
                    .prepare_cached(sql)?
                    .execute(params![id, AutomationState::Skipped])?;
                end(connection, &id, RunState::Done, at)?;
            }
            Some(TurnState::Done) => enter(connection, &id, step + 1, at)?,
            // It goes on, or waits: for the person, or for a limit, as any turn does.
            Some(
                TurnState::Queued
                | TurnState::Running
                | TurnState::Waiting
                | TurnState::Paused
                | TurnState::Limit,
            ) => {}
        }
    }
    Ok(())
}

/// Puts a step in line, or asks the person first. After the last one, the run is done.
fn enter(
    connection: &Connection,
    run_id: &FlowRunId,
    position: u32,
    at: i64,
) -> Result<(), StoreError> {
    let sql = "SELECT s.agent_id, s.task, s.wait, a.removed_at IS NOT NULL, r.conversation_id
        FROM flow_run_steps s JOIN agents a ON a.id = s.agent_id
        JOIN flow_runs r ON r.id = s.run_id WHERE s.run_id = ?1 AND s.position = ?2";
    let next = connection
        .prepare_cached(sql)?
        .query_row(params![run_id, position], |row| {
            Ok((
                row.get::<_, AgentId>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, bool>(2)?,
                row.get::<_, bool>(3)?,
                row.get::<_, ConversationId>(4)?,
            ))
        })
        .optional()?;
    let Some((agent_id, task, wait, removed, conversation_id)) = next else {
        return Ok(end(connection, run_id, RunState::Done, at)?);
    };
    let sql = "UPDATE flow_runs SET step = ?2 WHERE id = ?1";
    connection
        .prepare_cached(sql)?
        .execute(params![run_id, position])?;
    if removed {
        return Ok(end(connection, run_id, RunState::Failed, at)?);
    }
    join(connection, &conversation_id, &agent_id)?;
    let sql = "INSERT INTO turns (conversation_id, agent_id, state, run, run_step)
        VALUES (?1, ?2, ?3, ?4, ?5)";
    let state = if wait {
        TurnState::Waiting
    } else {
        TurnState::Queued
    };
    connection.prepare_cached(sql)?.execute(params![
        conversation_id,
        agent_id,
        state,
        run_id,
        position
    ])?;
    if wait {
        let turn = TurnId(connection.last_insert_rowid());
        // The request goes on an empty message of the agent, as any request of a turn does.
        let sql = "INSERT INTO messages (id, conversation_id, agent_id, at, text)
            VALUES (?1, ?2, ?3, ?4, '')";
        connection.prepare_cached(sql)?.execute(params![
            MessageId::random(),
            conversation_id,
            agent_id,
            at
        ])?;
        let message = connection.last_insert_rowid();
        let sql = "UPDATE turns SET answer = ?2 WHERE id = ?1";
        connection
            .prepare_cached(sql)?
            .execute(params![turn.0, message])?;
        let sql = "INSERT INTO approvals (id, message, conversation_id, agent_id, turn, folder,
                tool, input, kind, target, asked_at, expires_at, announced)
            VALUES (?1, ?2, ?3, ?4, ?5, '', ?6, '', ?7, ?8, ?9, ?10, 0)";
        connection.prepare_cached(sql)?.execute(params![
            ApprovalId::random(),
            message,
            conversation_id,
            agent_id,
            turn.0,
            STEP_TOOL,
            StepKind::Step,
            task,
            at,
            at.saturating_add(STEP_REQUEST_LASTS),
        ])?;
    }
    Ok(())
}

fn end(connection: &Connection, id: &FlowRunId, state: RunState, at: i64) -> rusqlite::Result<()> {
    let sql = "UPDATE flow_runs SET state = ?2, ended_at = ?3 WHERE id = ?1 AND state = 'running'";
    connection
        .prepare_cached(sql)?
        .execute(params![id, state, at])?;
    Ok(())
}

/// What the turn is given, when it is a step of a run.
pub(crate) fn brief(connection: &Connection, turn: TurnId) -> rusqlite::Result<Option<StepBrief>> {
    let sql = "SELECT r.id, r.name, m.text, s.task, s.added, t.run_step,
            NOT EXISTS (SELECT 1 FROM flow_run_steps
                WHERE run_id = r.id AND position > t.run_step),
            r.guard, iif(t.run_step = 0, r.condition, NULL)
        FROM turns t JOIN flow_runs r ON r.id = t.run
        JOIN flow_run_steps s ON s.run_id = r.id AND s.position = t.run_step
        JOIN messages m ON m.seq = r.request WHERE t.id = ?1";
    connection
        .prepare_cached(sql)?
        .query_row([turn.0], |row| {
            let run_id: FlowRunId = row.get(0)?;
            Ok(StepBrief {
                flow: row.get(1)?,
                request: row.get(2)?,
                task: row.get(3)?,
                added: row.get(4)?,
                delivered: delivered(connection, &run_id, row.get(5)?)?,
                last: row.get(6)?,
                guard: row.get(7)?,
                condition: row.get(8)?,
            })
        })
        .optional()
}

/// The last thing each step before `position` said.
fn delivered(
    connection: &Connection,
    run_id: &FlowRunId,
    position: u32,
) -> rusqlite::Result<Vec<(String, String)>> {
    let sql = "SELECT a.name, m.text FROM flow_run_steps s
        JOIN agents a ON a.id = s.agent_id
        JOIN messages m ON m.seq = (SELECT answer FROM turns
            WHERE run = s.run_id AND run_step = s.position AND state = 'done'
            ORDER BY id DESC LIMIT 1)
        WHERE s.run_id = ?1 AND s.position < ?2 ORDER BY s.position";
    connection
        .prepare_cached(sql)?
        .query_map(params![run_id, position], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?
        .collect()
}

fn steps(connection: &Connection, flow_id: &FlowId) -> rusqlite::Result<Vec<FlowStep>> {
    let sql = "SELECT agent_id, task, wait FROM flow_steps WHERE flow_id = ?1 ORDER BY position";
    connection
        .prepare_cached(sql)?
        .query_map([flow_id], |row| {
            Ok(FlowStep {
                agent_id: row.get(0)?,
                task: row.get(1)?,
                wait: row.get(2)?,
            })
        })?
        .collect()
}

fn read_run(connection: &Connection, row: &Row<'_>) -> rusqlite::Result<FlowRun> {
    let id: FlowRunId = row.get(0)?;
    let sql = "SELECT s.agent_id, s.task, s.wait,
            (SELECT t.ended_at - t.started_at FROM turns t
                WHERE t.run = s.run_id AND t.run_step = s.position AND t.state = 'done'
                ORDER BY t.id DESC LIMIT 1)
        FROM flow_run_steps s WHERE s.run_id = ?1 ORDER BY s.position";
    let steps = connection
        .prepare_cached(sql)?
        .query_map([&id], |row| {
            Ok(RunStep {
                agent_id: row.get(0)?,
                task: row.get(1)?,
                wait: row.get(2)?,
                took_ms: row.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(FlowRun {
        flow_id: row.get(1)?,
        conversation_id: row.get(2)?,
        name: row.get(3)?,
        state: row.get(4)?,
        step: row.get(5)?,
        waiting: row.get(6)?,
        steps,
        id,
    })
}
