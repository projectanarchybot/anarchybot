//! Takes a run from where it stands to what comes next, inside the transaction that ended a
//! turn or answered a request.

use rusqlite::{Connection, OptionalExtension, params};

use super::{
    CHOICE_TOOL, OnFail, PathStep, STEP_TOOL, SendBack, Way, batches, insert_steps,
    machine::{self, Node, chooses},
    steps,
};
use crate::{
    AgentId, ApprovalId, AutomationState, BatchId, ConversationId, FailureKind, FlowId, FlowRunId,
    Guard, MessageId, NewMessage, RoutineId, RunState, Stand, StepKind, StoreError, TurnId,
    TurnState, access::used, asker::AUTHOR, conversations::join, items::json,
};

/// Longer than other requests: a flow often waits for a person who is away.
const STEP_REQUEST_LASTS: i64 = 7 * 24 * 60 * 60 * 1000;

/// Keeps the steps as they are now, and puts the first one in line.
pub(crate) fn begin_run(
    connection: &Connection,
    run_id: &FlowRunId,
    flow_id: &FlowId,
    conversation_id: &ConversationId,
    request: &NewMessage,
    routine_id: Option<&RoutineId>,
    guard: Option<Guard>,
) -> Result<(), StoreError> {
    let sql = "SELECT name, proposed, retries, hand FROM flows WHERE id = ?1";
    let (name, proposed, on_fail) = connection
        .query_row(sql, [flow_id], |row| {
            let on_fail = OnFail {
                retries: row.get(2)?,
                hand: row.get(3)?,
            };
            Ok((row.get::<_, String>(0)?, row.get::<_, bool>(1)?, on_fail))
        })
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
            on_fail,
            batch: None,
            guard,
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
    pub(crate) on_fail: OnFail,
    /// The list whose item it is done for.
    pub(crate) batch: Option<&'a BatchId>,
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
            state, step, started_at, guard, condition, retries, hand, batch)
        SELECT ?1, ?2, ?3, ?4, seq, ?6, ?7, 0, ?8, ?9, ?10, ?11, ?12, ?13
            FROM messages WHERE id = ?5";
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
            run.condition,
            run.on_fail.retries,
            run.on_fail.hand,
            run.batch,
        ],
    )?;
    insert_steps(connection, "flow_run_steps (run_id", run.run_id, run.steps)?;
    advance(connection, run.run_id, run.request.at)
}

/// The one word a bot answers with when what an automation asks to be so is not.
pub const NOT_SO: &str = "SKIP";

/// Whether an answer says just that, however it dresses the word.
#[must_use]
pub fn is_not_so(answer: &str) -> bool {
    let word = answer.trim_matches(|one: char| !one.is_alphanumeric());
    word.eq_ignore_ascii_case(NOT_SO)
}

/// Looks at every run that goes on, and takes the next step of the ones where a turn ended.
/// Called in the same transaction as whatever ended it, and harmless to call again.
pub(crate) fn settle(connection: &Connection, at: i64) -> Result<(), StoreError> {
    let sql = "SELECT DISTINCT r.id FROM flow_runs r
        JOIN flow_run_steps s ON s.run_id = r.id AND s.state = 'on'
        LEFT JOIN turns t ON t.id = (SELECT max(id) FROM turns
            WHERE run = r.id AND run_step = s.position AND id > s.since)
        LEFT JOIN agents a ON a.id = s.agent_id
        LEFT JOIN agents g ON g.id = t.agent_id
        WHERE r.state = 'running' AND (a.removed_at IS NOT NULL OR g.removed_at IS NOT NULL
            OR t.state IS NULL OR t.state IN ('done', 'failed', 'stopped'))";
    let moved = connection
        .prepare_cached(sql)?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<Vec<FlowRunId>>>()?;
    for id in moved {
        advance(connection, &id, at)?;
    }
    batches::advance(connection, at)
}

/// A step of a run that goes on.
struct Step {
    node: Node,
    agent_id: Option<AgentId>,
    task: String,
    wait: bool,
    back: Option<SendBack>,
    /// Times it already sent back.
    backs: u32,
    /// What its bot says is wrong with what it received.
    wrong: Option<String>,
    tries: u32,
    handed: bool,
    /// Whoever does it, or was doing it, is gone.
    removed: bool,
    turn: Option<(TurnState, Option<FailureKind>)>,
    /// Something was done that may not be done twice.
    touched: bool,
    /// What the first step of an automation answered to what had to be so.
    judged: Option<String>,
}

struct Going<'a> {
    id: &'a FlowRunId,
    conversation_id: ConversationId,
    on_fail: OnFail,
    /// The bot gave up on the item the run is done for.
    given_up: bool,
    steps: Vec<Step>,
    at: i64,
}

fn going<'a>(
    connection: &Connection,
    id: &'a FlowRunId,
    at: i64,
) -> rusqlite::Result<Option<Going<'a>>> {
    let sql = "SELECT conversation_id, retries, hand, why IS NOT NULL FROM flow_runs
        WHERE id = ?1 AND state = 'running'";
    let found = connection
        .prepare_cached(sql)?
        .query_row([id], |row| {
            Ok(Going {
                id,
                conversation_id: row.get(0)?,
                on_fail: OnFail {
                    retries: row.get(1)?,
                    hand: row.get(2)?,
                },
                given_up: row.get(3)?,
                steps: Vec::new(),
                at,
            })
        })
        .optional()?;
    let Some(mut run) = found else {
        return Ok(None);
    };
    let sql = "SELECT s.ways, s.state, s.chosen, s.agent_id, s.task, s.wait, s.back, s.backs,
            s.wrong, s.tries, s.handed,
            g.removed_at IS NOT NULL OR a.removed_at IS NOT NULL
                AND (t.id IS NULL OR t.agent_id = s.agent_id),
            t.state, t.failure,
            EXISTS (SELECT 1 FROM turns d WHERE d.run = s.run_id AND d.run_step = s.position
                AND d.id > s.since AND d.touched),
            CASE WHEN s.position = 0 AND r.condition IS NOT NULL AND r.guard <> 'test' THEN
                (SELECT text FROM messages WHERE seq = t.answer) END
        FROM flow_run_steps s JOIN flow_runs r ON r.id = s.run_id
        LEFT JOIN turns t ON t.id = (SELECT max(id) FROM turns
            WHERE run = s.run_id AND run_step = s.position AND id > s.since)
        LEFT JOIN agents a ON a.id = s.agent_id
        LEFT JOIN agents g ON g.id = t.agent_id
        WHERE s.run_id = ?1 ORDER BY s.position";
    run.steps = connection
        .prepare_cached(sql)?
        .query_map([id], |row| {
            let turn: Option<TurnState> = row.get(12)?;
            Ok(Step {
                node: Node {
                    ways: json(row, 0)?.unwrap_or_default(),
                    stand: row.get(1)?,
                    chosen: row.get(2)?,
                },
                agent_id: row.get(3)?,
                task: row.get(4)?,
                wait: row.get(5)?,
                back: json(row, 6)?,
                backs: row.get(7)?,
                wrong: row.get(8)?,
                tries: row.get(9)?,
                handed: row.get(10)?,
                removed: row.get(11)?,
                turn: match turn {
                    Some(state) => Some((state, row.get(13)?)),
                    None => None,
                },
                touched: row.get(14)?,
                judged: row.get(15)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Some(run))
}

/// Acts on the steps whose turn ended, begins what can begin and sees whether the run is over.
/// Harmless on a run that has nothing to do.
pub(super) fn advance(connection: &Connection, id: &FlowRunId, at: i64) -> Result<(), StoreError> {
    let Some(mut run) = going(connection, id, at)? else {
        return Ok(());
    };
    for position in (0..).take(run.steps.len()) {
        let step = &run.steps[position as usize];
        if step.node.stand != Stand::On {
            continue;
        }
        match step.turn {
            _ if step.removed => run.stands(connection, position, Stand::Failed)?,
            // A turn taken out of the line is one that will not run.
            None | Some((TurnState::Stopped, _)) => {
                run.stands(connection, position, Stand::Stopped)?;
            }
            Some((TurnState::Failed, failure)) => run.failed(connection, position, failure)?,
            // What it asked to be so was not: nothing comes after.
            Some((TurnState::Done, _)) if step.judged.as_deref().is_some_and(is_not_so) => {
                let sql = "UPDATE automation_runs SET state = ?2 WHERE run = ?1";
                connection
                    .prepare_cached(sql)?
                    .execute(params![id, AutomationState::Skipped])?;
                return Ok(end(connection, id, RunState::Done, at)?);
            }
            Some((TurnState::Done, _)) if run.given_up => {
                return Ok(end(connection, id, RunState::Failed, at)?);
            }
            Some((TurnState::Done, _)) => run.leave(connection, position)?,
            // It goes on, or waits: for the person, or for a limit, as any turn does.
            Some((
                TurnState::Queued
                | TurnState::Running
                | TurnState::Waiting
                | TurnState::Paused
                | TurnState::Limit,
                _,
            )) => {}
        }
    }
    let nodes: Vec<Node> = run.steps.iter().map(|step| step.node.clone()).collect();
    let next = machine::next(&nodes);
    for position in next.off {
        run.stands(connection, position, Stand::Off)?;
    }
    for position in next.begin {
        run.enter(connection, position)?;
    }
    let sql = "UPDATE flow_runs SET step = coalesce(
            (SELECT min(position) FROM flow_run_steps WHERE run_id = ?1 AND state = 'on'),
            (SELECT min(position) FROM flow_run_steps
                WHERE run_id = ?1 AND state IN ('failed', 'stopped')),
            step)
        WHERE id = ?1";
    connection.prepare_cached(sql)?.execute([id])?;
    if let Some(state) = machine::ended(run.steps.iter().map(|step| step.node.stand)) {
        end(connection, id, state, at)?;
    }
    Ok(())
}

impl Going<'_> {
    fn stands(
        &mut self,
        connection: &Connection,
        position: u32,
        stand: Stand,
    ) -> rusqlite::Result<()> {
        self.steps[position as usize].node.stand = stand;
        let sql = "UPDATE flow_run_steps SET state = ?3 WHERE run_id = ?1 AND position = ?2";
        connection
            .prepare_cached(sql)?
            .execute(params![self.id, position, stand])?;
        Ok(())
    }

    /// Goes on from a step whose turn is done.
    fn leave(&mut self, connection: &Connection, position: u32) -> Result<(), StoreError> {
        let step = &self.steps[position as usize];
        if let (Some(wrong), Some(back)) = (step.wrong.clone(), step.back) {
            if step.backs < back.times {
                return Ok(self.go_back(connection, position, back.to, &wrong)?);
            }
            // As many times as the person allows: they say whether it goes on as it is.
            let sql = "UPDATE flow_run_steps SET wrong = NULL
                WHERE run_id = ?1 AND position = ?2";
            connection
                .prepare_cached(sql)?
                .execute(params![self.id, position])?;
            return self.ask_last_bot(connection, position, Some(&wrong));
        }
        let ways = &step.node.ways;
        let unchosen = step
            .node
            .chosen
            .is_none_or(|chosen| ways.iter().all(|way| way.to != chosen));
        if chooses(ways) && unchosen {
            // The bot ended its turn without choosing. Guessing from its words, or taking a way
            // by default, could do what nobody wanted, and ending the run would lose what was
            // done: the person is asked, as before a step.
            return self.ask_last_bot(connection, position, None);
        }
        Ok(self.stands(connection, position, Stand::Done)?)
    }

    /// Sends what `from` found wrong to the step `to`, and does again what is between them.
    fn go_back(
        &mut self,
        connection: &Connection,
        from: u32,
        to: u32,
        wrong: &str,
    ) -> rusqlite::Result<()> {
        let nodes: Vec<Node> = self.steps.iter().map(|step| step.node.clone()).collect();
        let sql = "UPDATE flow_run_steps SET state = 'wait', chosen = NULL, wrong = NULL,
                tries = 0, handed = 0, entered_at = NULL, late_at = NULL, extra = 0
            WHERE run_id = ?1 AND position = ?2";
        let mut reset = connection.prepare_cached(sql)?;
        for position in machine::again(&nodes, from, to) {
            reset.execute(params![self.id, position])?;
            let node = &mut self.steps[position as usize].node;
            node.stand = Stand::Wait;
            node.chosen = None;
        }
        let sql = "UPDATE flow_run_steps SET returned = ?3, returned_by = ?4
            WHERE run_id = ?1 AND position = ?2";
        connection.prepare_cached(sql)?.execute(params![
            self.id,
            to,
            wrong,
            self.steps[from as usize].agent_id
        ])?;
        let sql = "UPDATE flow_run_steps SET backs = backs + 1
            WHERE run_id = ?1 AND position = ?2";
        connection
            .prepare_cached(sql)?
            .execute(params![self.id, from])?;
        Ok(())
    }

    /// Tries a step that failed again, hands it to another bot, or leaves it failed.
    fn failed(
        &mut self,
        connection: &Connection,
        position: u32,
        failure: Option<FailureKind>,
    ) -> Result<(), StoreError> {
        let step = &self.steps[position as usize];
        // What was done out in the world is never done twice, and a server that went down
        // cannot say whether something was.
        let safe = !step.touched
            && !matches!(
                failure,
                Some(
                    FailureKind::ServerStopped
                        | FailureKind::Unasked
                        | FailureKind::Off
                        | FailureKind::Kept
                )
            );
        let of_service = matches!(
            failure,
            Some(FailureKind::Overloaded | FailureKind::Silent | FailureKind::Other)
        );
        if safe && of_service && !step.handed && step.tries < self.on_fail.retries {
            let sql = "UPDATE flow_run_steps SET tries = tries + 1
                WHERE run_id = ?1 AND position = ?2";
            connection
                .prepare_cached(sql)?
                .execute(params![self.id, position])?;
            if let Some(agent_id) = &step.agent_id {
                insert_turn(
                    connection,
                    &self.conversation_id,
                    self.id,
                    position,
                    agent_id,
                    TurnState::Queued,
                )?;
                return Ok(());
            }
        }
        if safe
            && self.on_fail.hand
            && !step.handed
            && let Some(heir) = heir(connection, self.id, position)?
        {
            hand_over(connection, &self.conversation_id, self.id, position, &heir)?;
            return Ok(());
        }
        Ok(self.stands(connection, position, Stand::Failed)?)
    }

    /// Puts a step in line, or asks the person first, or asks the person to do it.
    fn enter(&mut self, connection: &Connection, position: u32) -> Result<(), StoreError> {
        self.stands(connection, position, Stand::On)?;
        entered(connection, self.id, position, self.at)?;
        let step = &self.steps[position as usize];
        let Some(agent_id) = &step.agent_id else {
            return self.ask_last_bot(connection, position, None);
        };
        if step.removed {
            return Ok(self.stands(connection, position, Stand::Failed)?);
        }
        join(connection, &self.conversation_id, agent_id)?;
        if step.wait {
            let request = Request {
                conversation_id: &self.conversation_id,
                run_id: self.id,
                position,
                tool: STEP_TOOL,
                task: &step.task,
                reason: None,
                at: self.at,
            };
            return ask(connection, &request, agent_id);
        }
        insert_turn(
            connection,
            &self.conversation_id,
            self.id,
            position,
            agent_id,
            TurnState::Queued,
        )?;
        Ok(())
    }

    /// What is of the person has no bot of its own: the bot of the step asks, or whoever worked
    /// last on the run.
    fn ask_last_bot(
        &mut self,
        connection: &Connection,
        position: u32,
        reason: Option<&str>,
    ) -> Result<(), StoreError> {
        let sql = "SELECT t.agent_id FROM turns t JOIN agents a ON a.id = t.agent_id
            WHERE t.run = ?1 AND a.removed_at IS NULL
            ORDER BY t.run_step = ?2 DESC, t.id DESC LIMIT 1";
        let found: Option<AgentId> = connection
            .prepare_cached(sql)?
            .query_row(params![self.id, position], |row| row.get(0))
            .optional()?;
        let Some(agent_id) = found else {
            return Ok(self.stands(connection, position, Stand::Failed)?);
        };
        let request = Request {
            conversation_id: &self.conversation_id,
            run_id: self.id,
            position,
            tool: CHOICE_TOOL,
            task: &self.steps[position as usize].task,
            reason,
            at: self.at,
        };
        ask(connection, &request, &agent_id)
    }
}

/// Asks the person which way to take from a step that was not left by any.
pub(super) fn ask_way(
    connection: &Connection,
    id: &FlowRunId,
    position: u32,
    at: i64,
) -> Result<(), StoreError> {
    match going(connection, id, at)? {
        Some(mut run) => run.ask_last_bot(connection, position, None),
        None => Ok(()),
    }
}

/// Notes when a step began, and that only the turns from now on are of this time.
pub(super) fn entered(
    connection: &Connection,
    run_id: &FlowRunId,
    position: u32,
    at: i64,
) -> rusqlite::Result<()> {
    let sql = "UPDATE flow_run_steps SET entered_at = iif(?3 > 0, ?3, unixepoch() * 1000),
            since = (SELECT ifnull(max(id), 0) FROM turns), late_at = NULL, extra = 0
        WHERE run_id = ?1 AND position = ?2";
    connection
        .prepare_cached(sql)?
        .execute(params![run_id, position, at])?;
    Ok(())
}

/// Gives a step to another bot, which begins it now.
pub(super) fn hand_over(
    connection: &Connection,
    conversation_id: &ConversationId,
    run_id: &FlowRunId,
    position: u32,
    agent_id: &AgentId,
) -> rusqlite::Result<()> {
    let sql = "UPDATE flow_run_steps SET agent_id = ?3, handed = 1
        WHERE run_id = ?1 AND position = ?2";
    connection
        .prepare_cached(sql)?
        .execute(params![run_id, position, agent_id])?;
    join(connection, conversation_id, agent_id)?;
    insert_turn(
        connection,
        conversation_id,
        run_id,
        position,
        agent_id,
        TurnState::Queued,
    )?;
    Ok(())
}

/// Another bot that may do a step: one whoever asked for the run may use, those of the run
/// first, then those already in its conversation.
pub(super) fn heir(
    connection: &Connection,
    run_id: &FlowRunId,
    position: u32,
) -> rusqlite::Result<Option<AgentId>> {
    let sql = format!(
        "SELECT a.id FROM flow_runs r
            JOIN flow_run_steps s ON s.run_id = r.id AND s.position = ?2
            JOIN messages m ON m.seq = r.request
            JOIN agents a ON a.id <> s.agent_id
        WHERE r.id = ?1 AND a.removed_at IS NULL AND a.retired_at IS NULL
            AND a.paused_until IS NULL AND {}
        ORDER BY EXISTS (SELECT 1 FROM flow_run_steps o
                WHERE o.run_id = r.id AND o.agent_id = a.id) DESC,
            EXISTS (SELECT 1 FROM participants p
                WHERE p.conversation_id = r.conversation_id AND p.agent_id = a.id) DESC,
            a.rowid
        LIMIT 1",
        used("a", AUTHOR)
    );
    connection
        .prepare_cached(&sql)?
        .query_row(params![run_id, position], |row| row.get(0))
        .optional()
}

/// What a step asks the person.
struct Request<'a> {
    conversation_id: &'a ConversationId,
    run_id: &'a FlowRunId,
    position: u32,
    tool: &'static str,
    task: &'a str,
    /// What is still wrong, when the question is whether to go on anyway.
    reason: Option<&'a str>,
    at: i64,
}

pub(super) fn insert_turn(
    connection: &Connection,
    conversation_id: &ConversationId,
    run_id: &FlowRunId,
    position: u32,
    agent_id: &AgentId,
    state: TurnState,
) -> rusqlite::Result<TurnId> {
    let sql = "INSERT INTO turns (conversation_id, agent_id, state, run, run_step)
        VALUES (?1, ?2, ?3, ?4, ?5)";
    connection.prepare_cached(sql)?.execute(params![
        conversation_id,
        agent_id,
        state,
        run_id,
        position
    ])?;
    Ok(TurnId(connection.last_insert_rowid()))
}

/// The request goes on an empty message of the agent, as any request of a turn does.
fn ask(
    connection: &Connection,
    request: &Request<'_>,
    agent_id: &AgentId,
) -> Result<(), StoreError> {
    let turn = insert_turn(
        connection,
        request.conversation_id,
        request.run_id,
        request.position,
        agent_id,
        TurnState::Waiting,
    )?;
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
            tool, input, kind, target, reason, asked_at, expires_at, announced)
        VALUES (?1, ?2, ?3, ?4, ?5, '', ?6, '', ?7, ?8, ?9, ?10, ?11, 0)";
    connection.prepare_cached(sql)?.execute(params![
        ApprovalId::random(),
        message,
        request.conversation_id,
        agent_id,
        turn.0,
        request.tool,
        StepKind::Step,
        request.task,
        request.reason,
        request.at,
        request.at.saturating_add(STEP_REQUEST_LASTS),
    ])?;
    Ok(())
}

/// The run, the step and the ways of a request still waiting that its answer settles.
pub(super) fn asked_ways(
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
    Ok(unchosen && chooses(&ways))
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

pub(super) fn end(
    connection: &Connection,
    id: &FlowRunId,
    state: RunState,
    at: i64,
) -> rusqlite::Result<()> {
    let sql = "UPDATE flow_runs SET state = ?2, ended_at = ?3 WHERE id = ?1 AND state = 'running'";
    connection
        .prepare_cached(sql)?
        .execute(params![id, state, at])?;
    Ok(())
}
