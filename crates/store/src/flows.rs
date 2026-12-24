//! Flows: a path of steps, done by bots or by the person. Every step of a bot is an ordinary turn
//! in the conversation of the run, and what comes next is decided from the database, in the
//! transaction that ends the turn: a server that goes down between two steps neither repeats one
//! nor loses it. A way only leads to a later step, so a run cannot go round.

use rusqlite::{Connection, OptionalExtension, Row, ToSql, params};
use serde::{Deserialize, Serialize};

use crate::{
    AgentId, ApprovalId, Asked, AutomationState, ConversationId, FlowId, FlowRunId, Guard,
    MessageId, NewMessage, ProjectId, RoutineId, RunState, Sent, Sight, StepKind, Store,
    StoreError, TurnId, TurnState,
    access::{owner_of_new, seen, used},
    approvals,
    conversations::{author, insert, join, receive, sender},
    items::{json, written},
    proposals::MOST_WAITING,
};

/// Longer than other requests: a flow often waits for a person who is away.
const STEP_REQUEST_LASTS: i64 = 7 * 24 * 60 * 60 * 1000;
/// Stands for the tool in the request to go on, which no tool is: the bot of the step begins.
const STEP_TOOL: &str = "flow_step";
/// The same for a request that the answer itself settles: a step of the person, or a way to
/// choose. Nobody is sent back to work by it.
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
    /// When it is the one to take, in plain words. Set where there is more than one.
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

/// A step of a flow.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
}

impl From<FlowStep> for PathStep {
    fn from(step: FlowStep) -> Self {
        Self {
            agent_id: Some(step.agent_id),
            task: step.task,
            wait: step.wait,
            title: None,
            ways: None,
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
    /// A bot proposed it: it does not run until the person accepts it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub proposed: bool,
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
}

/// Where a step of a run stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum StepState {
    Done,
    Doing,
    /// For the person.
    Waiting,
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
}

/// What the turn of a step is given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepBrief {
    pub flow: String,
    /// What the person asked, which opened the run.
    pub request: String,
    /// What the steps on the way here delivered: who did one and the last thing they said.
    /// Nobody named is the person.
    pub delivered: Vec<(Option<String>, String)>,
    pub task: String,
    /// What the person added when letting it go on.
    pub added: Option<String>,
    /// The ways to choose from, when there is more than one.
    pub ways: Vec<Way>,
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
            let sql = "SELECT id, name, proposed FROM flows WHERE project_id = ?1
                ORDER BY name COLLATE NOCASE, id";
            let mut query = connection.prepare_cached(sql)?;
            let flows = query.query_map([&project_id], |row| {
                let id = row.get(0)?;
                Ok(Flow {
                    steps: steps(connection, &id)?,
                    name: row.get(1)?,
                    proposed: row.get(2)?,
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
    /// Fails when there is no such project or agent, or with [`StoreError::NoRoom`] when too many
    /// proposals already wait.
    pub async fn put_flow(&self, flow: Flow) -> Result<(), StoreError> {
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
            let sql = "INSERT INTO flows (id, project_id, name, proposed) VALUES (?1, ?2, ?3, ?4)
                ON CONFLICT (id) DO UPDATE SET name = excluded.name, proposed = excluded.proposed";
            connection.execute(
                sql,
                params![flow.id, flow.project_id, flow.name, flow.proposed],
            )?;
            connection.execute("DELETE FROM flow_steps WHERE flow_id = ?1", [&flow.id])?;
            insert_steps(connection, "flow_steps (flow_id", &flow.id, &flow.steps)?;
            if let Some(first) = flow.steps.first().and_then(|step| step.agent_id.as_ref()) {
                let sql = "UPDATE routines SET agent_id = ?2 WHERE flow_id = ?1";
                connection.execute(sql, params![flow.id, first])?;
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

    /// Accepts a flow a bot proposed.
    ///
    /// # Errors
    ///
    /// Fails when there is no such flow.
    pub async fn accept_flow(&self, id: FlowId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE flows SET proposed = 0 WHERE id = ?1";
            match connection.execute(sql, [&id])? {
                0 => Err(StoreError::NotFound("flow")),
                _ => Ok(()),
            }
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
            let kept = format!(
                "SELECT 1 FROM flow_steps s JOIN agents a ON a.id = s.agent_id
                    WHERE s.flow_id = ?1 AND NOT {} LIMIT 1",
                used("a", "?2")
            );
            let mut query = connection.prepare_cached(&kept)?;
            if query.exists(params![flow_id, by])? {
                return Err(StoreError::NotFound("agent"));
            }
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
            let Some((run_id, position, ways)) = asked_ways(connection, &id)? else {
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
            let asked = asked_ways(connection, &id)?;
            let ways = asked.map(|(.., ways)| ways).unwrap_or_default();
            Ok(if ways.len() > 1 { ways } else { Vec::new() })
        })
        .await
    }

    /// Keeps the way the bot of a turn chose for its step.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn take_way(&self, turn: TurnId, to: u32) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE flow_run_steps SET chosen = ?2 WHERE (run_id, position) =
                (SELECT run, run_step FROM turns WHERE id = ?1)";
            connection.execute(sql, params![turn.0, to])?;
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
                        WHERE t.run = r.id AND a.answer IS NULL)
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

/// Keeps the steps as they are now, and puts the first one in line.
pub(crate) fn begin_run(
    connection: &Connection,
    run_id: &FlowRunId,
    flow_id: &FlowId,
    conversation_id: &ConversationId,
    request: &NewMessage,
    routine_id: Option<&RoutineId>,
) -> Result<(), StoreError> {
    let sql = "SELECT name, proposed FROM flows WHERE id = ?1";
    let (name, proposed): (String, bool) = connection
        .query_row(sql, [flow_id], |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?
        .ok_or(StoreError::NotFound("flow"))?;
    if proposed {
        return Err(StoreError::Refused(
            "the flow waits to be accepted".to_owned(),
        ));
    }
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
    pub(crate) steps: &'a [PathStep],
    pub(crate) guard: Option<Guard>,
    pub(crate) condition: Option<&'a str>,
}

/// Keeps a run with its steps, and puts the first one in line.
pub(crate) fn open_run(connection: &Connection, run: &Opening<'_>) -> Result<(), StoreError> {
    let sql = "SELECT EXISTS (SELECT 1 FROM agents WHERE id = ?1 AND removed_at IS NULL
        AND retired_at IS NULL)";
    for agent_id in run.steps.iter().filter_map(|step| step.agent_id.as_ref()) {
        if !connection.query_row(sql, [agent_id], |row| row.get::<_, bool>(0))? {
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
    insert_steps(connection, "flow_run_steps (run_id", run.run_id, run.steps)?;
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

/// Keeps the steps of a flow or of a run, with every way written out. `into` is the table and
/// the name of the column of its owner.
fn insert_steps(
    connection: &Connection,
    into: &'static str,
    owner: &impl ToSql,
    steps: &[PathStep],
) -> rusqlite::Result<()> {
    let sql = format!(
        "INSERT INTO {into}, position, agent_id, task, wait, title, ways)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)"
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
            written(&ways.unwrap_or_else(|| next_in_line(position, steps.len())))
        ])?;
    }
    Ok(())
}

/// A run that goes on.
struct Going {
    id: FlowRunId,
    step: u32,
    /// Whoever does its step, or asked for it to be done, is gone.
    removed: bool,
    turn: Option<TurnState>,
    /// What the first step of an automation answered to what had to be so.
    judged: Option<String>,
    ways: Vec<Way>,
    chosen: Option<u32>,
}

/// Looks at every run that goes on, and takes the next step of the ones whose turn ended. Called
/// in the same transaction as whatever ended it, and harmless to call again.
pub(crate) fn settle(connection: &Connection, at: i64) -> Result<(), StoreError> {
    let sql = "SELECT r.id, r.step, a.removed_at IS NOT NULL OR g.removed_at IS NOT NULL,
            t.state,
            CASE WHEN r.step = 0 AND r.condition IS NOT NULL AND r.guard <> 'test' THEN
                (SELECT text FROM messages WHERE seq = t.answer) END,
            s.ways, s.chosen
        FROM flow_runs r
        JOIN flow_run_steps s ON s.run_id = r.id AND s.position = r.step
        LEFT JOIN turns t ON t.id = (SELECT max(id) FROM turns
            WHERE run = r.id AND run_step = r.step)
        LEFT JOIN agents a ON a.id = s.agent_id
        LEFT JOIN agents g ON g.id = t.agent_id
        WHERE r.state = 'running'";
    let going = connection
        .prepare_cached(sql)?
        .query_map([], |row| {
            Ok(Going {
                id: row.get(0)?,
                step: row.get(1)?,
                removed: row.get(2)?,
                turn: row.get(3)?,
                judged: row.get(4)?,
                ways: json(row, 5)?.unwrap_or_default(),
                chosen: row.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for run in going {
        let id = &run.id;
        match run.turn {
            // A turn taken out of the line is one that will not run.
            _ if run.removed => end(connection, id, RunState::Failed, at)?,
            None | Some(TurnState::Stopped) => end(connection, id, RunState::Stopped, at)?,
            Some(TurnState::Failed) => end(connection, id, RunState::Failed, at)?,
            // What it asked to be so was not: nothing comes after.
            Some(TurnState::Done) if run.judged.as_deref().is_some_and(is_not_so) => {
                let sql = "UPDATE automation_runs SET state = ?2 WHERE run = ?1";
                connection
                    .prepare_cached(sql)?
                    .execute(params![id, AutomationState::Skipped])?;
                end(connection, id, RunState::Done, at)?;
            }
            Some(TurnState::Done) => leave(connection, &run, at)?,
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

/// Goes on from a step that is done.
fn leave(connection: &Connection, run: &Going, at: i64) -> Result<(), StoreError> {
    let to = match run.ways.as_slice() {
        [] => return Ok(end(connection, &run.id, RunState::Done, at)?),
        [only] => Some(only.to),
        ways => run
            .chosen
            .filter(|chosen| ways.iter().any(|way| way.to == *chosen)),
    };
    let Some(to) = to else {
        // The bot ended its turn without choosing. Guessing from its words, or taking a way by
        // default, could do what nobody wanted, and ending the run would lose what was done: the
        // person is asked, as before a step.
        let sql = "SELECT s.task, r.conversation_id FROM flow_run_steps s
            JOIN flow_runs r ON r.id = s.run_id WHERE s.run_id = ?1 AND s.position = ?2";
        let (task, conversation_id): (String, ConversationId) = connection
            .prepare_cached(sql)?
            .query_row(params![run.id, run.step], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })?;
        let request = Request {
            conversation_id: &conversation_id,
            run_id: &run.id,
            position: run.step,
            tool: CHOICE_TOOL,
            task: &task,
            at,
        };
        return ask_last_bot(connection, &request);
    };
    enter(connection, &run.id, to, at)
}

/// Puts a step in line, or asks the person first, or asks the person to do it.
fn enter(
    connection: &Connection,
    run_id: &FlowRunId,
    position: u32,
    at: i64,
) -> Result<(), StoreError> {
    let sql = "SELECT s.agent_id, s.task, s.wait, a.removed_at IS NOT NULL, r.conversation_id
        FROM flow_run_steps s LEFT JOIN agents a ON a.id = s.agent_id
        JOIN flow_runs r ON r.id = s.run_id WHERE s.run_id = ?1 AND s.position = ?2";
    let next = connection
        .prepare_cached(sql)?
        .query_row(params![run_id, position], |row| {
            Ok((
                row.get::<_, Option<AgentId>>(0)?,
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
    let mut request = Request {
        conversation_id: &conversation_id,
        run_id,
        position,
        tool: CHOICE_TOOL,
        task: &task,
        at,
    };
    let Some(agent_id) = agent_id else {
        return ask_last_bot(connection, &request);
    };
    if removed {
        return Ok(end(connection, run_id, RunState::Failed, at)?);
    }
    join(connection, &conversation_id, &agent_id)?;
    if wait {
        request.tool = STEP_TOOL;
        return ask(connection, &request, &agent_id);
    }
    insert_turn(connection, &request, &agent_id, TurnState::Queued)?;
    Ok(())
}

/// What a step asks the person.
struct Request<'a> {
    conversation_id: &'a ConversationId,
    run_id: &'a FlowRunId,
    position: u32,
    tool: &'static str,
    task: &'a str,
    at: i64,
}

/// What is of the person has no bot of its own: whoever worked last on the run asks for it.
fn ask_last_bot(connection: &Connection, request: &Request<'_>) -> Result<(), StoreError> {
    let sql = "SELECT t.agent_id FROM turns t JOIN agents a ON a.id = t.agent_id
        WHERE t.run = ?1 AND a.removed_at IS NULL ORDER BY t.id DESC LIMIT 1";
    let found: Option<AgentId> = connection
        .prepare_cached(sql)?
        .query_row([request.run_id], |row| row.get(0))
        .optional()?;
    match found {
        Some(agent_id) => ask(connection, request, &agent_id),
        None => Ok(end(
            connection,
            request.run_id,
            RunState::Failed,
            request.at,
        )?),
    }
}

fn insert_turn(
    connection: &Connection,
    request: &Request<'_>,
    agent_id: &AgentId,
    state: TurnState,
) -> rusqlite::Result<TurnId> {
    let sql = "INSERT INTO turns (conversation_id, agent_id, state, run, run_step)
        VALUES (?1, ?2, ?3, ?4, ?5)";
    connection.prepare_cached(sql)?.execute(params![
        request.conversation_id,
        agent_id,
        state,
        request.run_id,
        request.position
    ])?;
    Ok(TurnId(connection.last_insert_rowid()))
}

/// The request goes on an empty message of the agent, as any request of a turn does.
fn ask(
    connection: &Connection,
    request: &Request<'_>,
    agent_id: &AgentId,
) -> Result<(), StoreError> {
    let turn = insert_turn(connection, request, agent_id, TurnState::Waiting)?;
    let sql = "INSERT INTO messages (id, conversation_id, agent_id, at, text)
        VALUES (?1, ?2, ?3, ?4, '')";
    connection.prepare_cached(sql)?.execute(params![
        MessageId::random(),
        request.conversation_id,
        agent_id,
        request.at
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
        request.conversation_id,
        agent_id,
        turn.0,
        request.tool,
        StepKind::Step,
        request.task,
        request.at,
        request.at.saturating_add(STEP_REQUEST_LASTS),
    ])?;
    Ok(())
}

/// The run, the step and the ways of a request still waiting that its answer settles.
fn asked_ways(
    connection: &Connection,
    id: &ApprovalId,
) -> rusqlite::Result<Option<(FlowRunId, u32, Vec<Way>)>> {
    let sql = "SELECT s.run_id, s.position, s.ways FROM approvals a
        JOIN turns t ON t.id = a.turn
        JOIN flow_run_steps s ON s.run_id = t.run AND s.position = t.run_step
        WHERE a.id = ?1 AND a.tool = ?2 AND a.answer IS NULL";
    connection
        .prepare_cached(sql)?
        .query_row(params![id, CHOICE_TOOL], |row| {
            Ok((row.get(0)?, row.get(1)?, json(row, 2)?.unwrap_or_default()))
        })
        .optional()
}

/// Whether a yes to this request would leave unsaid which way to go.
pub(crate) fn undecided(connection: &Connection, id: &ApprovalId) -> rusqlite::Result<bool> {
    let Some((run_id, position, ways)) = asked_ways(connection, id)? else {
        return Ok(false);
    };
    let sql = "SELECT chosen IS NULL FROM flow_run_steps WHERE run_id = ?1 AND position = ?2";
    let unchosen: bool = connection
        .prepare_cached(sql)?
        .query_row(params![run_id, position], |row| row.get(0))?;
    Ok(unchosen && ways.len() > 1)
}

/// Ends the waiting turn of a request the answer settles. Says whether it was one.
pub(crate) fn settled_by_answer(
    connection: &Connection,
    id: &ApprovalId,
    at: i64,
) -> rusqlite::Result<bool> {
    let sql = "UPDATE turns SET state = 'done', ended_at = ?3
        WHERE id = (SELECT turn FROM approvals WHERE id = ?1 AND tool = ?2)";
    let changed = connection
        .prepare_cached(sql)?
        .execute(params![id, CHOICE_TOOL, at])?;
    Ok(changed > 0)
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
    let sql = "SELECT r.id, r.name, m.text, s.task, s.added, t.run_step, s.ways,
            r.guard, iif(t.run_step = 0, r.condition, NULL)
        FROM turns t JOIN flow_runs r ON r.id = t.run
        JOIN flow_run_steps s ON s.run_id = r.id AND s.position = t.run_step
        JOIN messages m ON m.seq = r.request WHERE t.id = ?1";
    connection
        .prepare_cached(sql)?
        .query_row([turn.0], |row| {
            let run_id: FlowRunId = row.get(0)?;
            let ways: Vec<Way> = json(row, 6)?.unwrap_or_default();
            Ok(StepBrief {
                flow: row.get(1)?,
                request: row.get(2)?,
                task: row.get(3)?,
                added: row.get(4)?,
                delivered: delivered(connection, &run_id, row.get(5)?)?,
                last: ways.is_empty(),
                ways: if ways.len() > 1 { ways } else { Vec::new() },
                guard: row.get(7)?,
                condition: row.get(8)?,
            })
        })
        .optional()
}

/// What each step that ran before `position` delivered. Those of ways not taken never ran.
fn delivered(
    connection: &Connection,
    run_id: &FlowRunId,
    position: u32,
) -> rusqlite::Result<Vec<(Option<String>, String)>> {
    // A turn that never started is a request, which delivers nothing.
    let sql = "SELECT a.name, m.text, s.said FROM flow_run_steps s
        LEFT JOIN agents a ON a.id = s.agent_id
        LEFT JOIN messages m ON m.seq = (SELECT answer FROM turns
            WHERE run = s.run_id AND run_step = s.position AND state = 'done'
                AND started_at IS NOT NULL
            ORDER BY id DESC LIMIT 1)
        WHERE s.run_id = ?1 AND s.position < ?2 ORDER BY s.position";
    let mut query = connection.prepare_cached(sql)?;
    let mut rows = query.query(params![run_id, position])?;
    let mut delivered = Vec::new();
    while let Some(row) = rows.next()? {
        if let Some(text) = row.get(1)? {
            delivered.push((row.get(0)?, text));
        }
        if let Some(said) = row.get(2)? {
            delivered.push((None, said));
        }
    }
    Ok(delivered)
}

fn steps(connection: &Connection, flow_id: &FlowId) -> rusqlite::Result<Vec<PathStep>> {
    let sql = "SELECT agent_id, task, wait, title, ways FROM flow_steps WHERE flow_id = ?1
        ORDER BY position";
    let mut steps = connection
        .prepare_cached(sql)?
        .query_map([flow_id], |row| {
            Ok(PathStep {
                agent_id: row.get(0)?,
                task: row.get(1)?,
                wait: row.get(2)?,
                title: row.get(3)?,
                ways: json(row, 4)?,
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
    let current: u32 = row.get(5)?;
    let waiting: bool = row.get(6)?;
    let sql = "SELECT s.agent_id, s.task, s.wait, s.title, s.ways, s.chosen,
            EXISTS (SELECT 1 FROM turns t WHERE t.run = s.run_id AND t.run_step = s.position
                AND t.state = 'done'),
            (SELECT t.ended_at - t.started_at FROM turns t
                WHERE t.run = s.run_id AND t.run_step = s.position AND t.state = 'done'
                    AND t.started_at IS NOT NULL
                ORDER BY t.id DESC LIMIT 1),
            (SELECT max(t.ended_at) FROM turns t
                WHERE t.run = s.run_id AND t.run_step = s.position AND t.state = 'done')
        FROM flow_run_steps s WHERE s.run_id = ?1 ORDER BY s.position";
    let mut query = connection.prepare_cached(sql)?;
    let mut rows = query.query([&id])?;
    let mut steps: Vec<RunStep> = Vec::new();
    // The positions a run that goes on may still get to. Ways only lead forward, so one pass
    // over the steps finds them all.
    let mut ahead = vec![current];
    while let Some(row) = rows.next()? {
        let position = u32::try_from(steps.len()).unwrap_or(u32::MAX);
        let ways: Vec<Way> = json(row, 4)?.unwrap_or_default();
        let ran: bool = row.get(6)?;
        let reached = state == RunState::Running && ahead.contains(&position);
        if reached {
            ahead.extend(ways.iter().map(|way| way.to));
        }
        let stands = if reached && position == current {
            match waiting {
                true => StepState::Waiting,
                false => StepState::Doing,
            }
        } else if ran {
            StepState::Done
        } else if reached {
            StepState::Next
        } else {
            StepState::NotTaken
        };
        let chosen: Option<u32> = row.get(5)?;
        let only = match ways.as_slice() {
            [only] => Some(only.to),
            _ => None,
        };
        let left = ran && position < current;
        steps.push(RunStep {
            agent_id: row.get(0)?,
            task: row.get(1)?,
            wait: row.get(2)?,
            title: row.get(3)?,
            taken: chosen.or(only).filter(|_| left),
            took_ms: row.get(7)?,
            done_at: row.get(8)?,
            state: stands,
            ways,
        });
    }
    let sql = "SELECT paused FROM flow_runs WHERE id = ?1";
    let paused = connection
        .prepare_cached(sql)?
        .query_row([&id], |row| row.get(0))?;
    Ok(FlowRun {
        paused,
        flow_id: row.get(1)?,
        conversation_id: row.get(2)?,
        name: row.get(3)?,
        state,
        step: current,
        waiting,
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
