//! Requests of one agent to another: whether one may be made, how it went, and its end.

use rusqlite::{Connection, OptionalExtension, Params, params};
use serde::Serialize;

use crate::{
    AgentId, AskedBy, Ceiling, ConversationId, Errand, FailureKind, ProjectId, Sight, Store,
    StoreError, TurnId, TurnState, access::seen, approvals, conversations::join, limits, meetings,
    spending,
};

/// The requests one turn may make.
const MOST_REQUESTS: u32 = 4;
/// What the list of the day shows at most.
const MOST_SHOWN: u32 = 50;
/// Characters of a task shown to the person.
const SHOWN_TASK: u32 = 200;

/// A request about to be made.
#[derive(Debug, Clone)]
pub struct Handing {
    pub from_turn: TurnId,
    pub from_agent: AgentId,
    pub conversation_id: ConversationId,
    pub to: AgentId,
    pub task: String,
    /// Who was asked first and could not answer.
    pub instead_of: Option<AgentId>,
    pub ceiling: Ceiling,
    pub at: i64,
    /// Nobody waits for it: it goes on beside the talk of who asked.
    pub beside: bool,
}

/// A request that was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandedOff {
    pub turn: TurnId,
    /// The one asked was not in the conversation yet.
    pub joined: bool,
}

/// Why a request is not made.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NoHandoff {
    Gone,
    /// The person paused it.
    Paused,
    TooMany,
    /// The one asked, or someone in the chain, may spend no more.
    OverLimit,
    /// What is left of the usage limit is kept for the person, and they did not ask for this.
    Kept,
    /// What the chain spent reached the lowest limit of those in it.
    OutOfBudget,
}

/// How a request ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// What was answered, cut.
    Done(String),
    /// It waits for the person to allow something.
    Waiting,
    Stopped,
    Failed(FailureKind),
    OverLimit,
    /// The one asked, or the conversation, no longer exists.
    Gone,
}

/// What a stop of requests leaves to be done.
#[derive(Debug, Default)]
pub struct Withdrawn {
    /// Turns only the engine can stop.
    pub running: Vec<TurnId>,
    pub cancelled: Vec<crate::Asked>,
}

/// One request of the day, for the person.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Handoff {
    pub from: AgentId,
    pub to: AgentId,
    pub task: String,
    pub status: TurnState,
    pub at: i64,
    pub conversation_id: ConversationId,
    pub project_id: ProjectId,
}

/// Whose requests are stopped.
#[derive(Debug, Clone)]
pub enum Askers {
    /// Those of one turn.
    Turn(TurnId),
    /// All those made by the turns of an agent in a conversation, and by what they asked.
    Agent(ConversationId, AgentId),
}

impl Store {
    /// Makes a request, when nothing keeps it from being made. The one asking holds no place in
    /// the conversation until [`Store::came_back`], unless the request goes on beside it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn hand_off(
        &self,
        handing: Handing,
    ) -> Result<Result<HandedOff, NoHandoff>, StoreError> {
        let change = move |connection: &Connection| {
            if let Some(refused) = refused(connection, &handing)? {
                return Ok(Err(refused));
            }
            let Handing {
                from_turn,
                from_agent,
                conversation_id,
                to,
                task,
                instead_of,
                ceiling,
                at,
                beside,
            } = handing;
            let joined = join(connection, &conversation_id, &to)?;
            let sql = "INSERT INTO turns (conversation_id, agent_id, state, asked, aside)
                VALUES (?1, ?2, 'queued', 1, iif(?3, 2, 0))";
            connection
                .prepare_cached(sql)?
                .execute(params![conversation_id, to, beside])?;
            let turn = TurnId(connection.last_insert_rowid());
            let sql = "INSERT INTO handoffs
                (turn, from_turn, from_agent, task, instead_of, ceiling, at, beside)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)";
            let ceiling = serde_json::to_string(&ceiling)
                .map_err(|error| rusqlite::Error::ToSqlConversionFailure(error.into()))?;
            connection.prepare_cached(sql)?.execute(params![
                turn.0,
                from_turn.0,
                from_agent,
                task,
                instead_of,
                ceiling,
                at,
                beside
            ])?;
            if !beside {
                let sql = "UPDATE turns SET aside = 1 WHERE id = ?1 AND state = 'running'";
                connection.prepare_cached(sql)?.execute([from_turn.0])?;
            }
            Ok(Ok(HandedOff { turn, joined }))
        };
        self.writer.write(change).await
    }

    /// How a request ended. `None` while it goes on.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn outcome(&self, turn: TurnId) -> Result<Option<Outcome>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT t.state, t.failure, ifnull(h.answer, '')
                FROM turns t JOIN handoffs h ON h.turn = t.id
                JOIN agents a ON a.id = t.agent_id AND a.removed_at IS NULL
                    AND a.retired_at IS NULL
                WHERE t.id = ?1";
            let found = connection
                .prepare_cached(sql)?
                .query_row([turn.0], |row| {
                    let state: TurnState = row.get(0)?;
                    let failure: Option<FailureKind> = row.get(1)?;
                    Ok((state, failure, row.get(2)?))
                })
                .optional()?;
            let Some((state, failure, answer)) = found else {
                return Ok(Some(Outcome::Gone));
            };
            Ok(match state {
                TurnState::Queued | TurnState::Running => None,
                TurnState::Done => Some(Outcome::Done(answer)),
                TurnState::Waiting => Some(Outcome::Waiting),
                TurnState::Stopped => Some(Outcome::Stopped),
                TurnState::Limit => Some(Outcome::OverLimit),
                TurnState::Failed => Some(Outcome::Failed(failure.unwrap_or(FailureKind::Other))),
                // What a teammate asked never waits for a limit: it is told of it at once.
                TurnState::Paused => Some(Outcome::Failed(FailureKind::QuotaExceeded)),
            })
        })
        .await
    }

    /// The turn that took up what `turn` was doing, after the person answered what it asked.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn taken_up(&self, turn: TurnId) -> Result<Option<TurnId>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT min(again.turn) FROM handoffs h JOIN handoffs again
                    ON again.from_turn = h.from_turn AND again.task = h.task
                        AND again.turn > h.turn AND again.waited = 0
                WHERE h.turn = ?1";
            let found: Option<i64> = connection
                .prepare_cached(sql)?
                .query_row([turn.0], |row| row.get(0))?;
            Ok(found.map(TurnId))
        })
        .await
    }

    /// The one who asked has the answer. It takes its place in the conversation again once
    /// nothing else it asked for is going on. Returns false while another has the place, and then
    /// it is to be tried again when a turn ends.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn came_back(&self, from_turn: TurnId, turn: TurnId) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE handoffs SET delivered = 1 WHERE turn = ?1";
            connection.prepare_cached(sql)?.execute([turn.0])?;
            let sql = "SELECT EXISTS (SELECT 1 FROM handoffs h JOIN turns t ON t.id = h.turn
                    WHERE h.from_turn = ?1 AND h.beside = 0
                        AND t.state IN ('queued', 'running')),
                EXISTS (SELECT 1 FROM turns own JOIN turns t USING (conversation_id)
                    WHERE own.id = ?1 AND t.id <> ?1 AND t.state = 'running' AND t.aside = 0)";
            let (asking, taken): (bool, bool) = connection
                .prepare_cached(sql)?
                .query_row([from_turn.0], |row| Ok((row.get(0)?, row.get(1)?)))?;
            if asking {
                return Ok(true);
            }
            if !taken {
                let sql = "UPDATE turns SET aside = 0 WHERE id = ?1";
                connection.prepare_cached(sql)?.execute([from_turn.0])?;
            }
            Ok(!taken)
        };
        self.writer.write(change).await
    }

    /// Keeps what a turn that was asked for answered, for the one waiting.
    pub fn keep_answer(&self, turn: TurnId, answer: String) {
        self.writer.write_later(move |connection| {
            let sql = "UPDATE handoffs SET answer = ?2 WHERE turn = ?1";
            connection
                .prepare_cached(sql)?
                .execute(params![turn.0, answer])?;
            Ok(())
        });
    }

    /// Stops what was asked for and has not ended, and ends what it asked the person.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn withdraw(&self, askers: Askers, at: i64) -> Result<Withdrawn, StoreError> {
        let change = move |connection: &Connection| match &askers {
            // What was left to be done beside goes on without the turn that asked.
            Askers::Turn(turn) => withdraw(
                connection,
                "SELECT turn FROM handoffs WHERE from_turn = ?1 AND beside = 0",
                [turn.0],
                at,
            ),
            Askers::Agent(conversation_id, agent_id) => withdraw(
                connection,
                "WITH RECURSIVE asked (id) AS (
                    SELECT h.turn FROM handoffs h JOIN turns t ON t.id = h.from_turn
                        WHERE t.conversation_id = ?1 AND t.agent_id = ?2
                    UNION SELECT h.turn FROM handoffs h JOIN asked ON h.from_turn = asked.id)
                SELECT id FROM asked",
                params![conversation_id, agent_id],
                at,
            ),
        };
        self.writer.write(change).await
    }

    /// The requests made since a moment, the latest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn handoffs(&self, since: i64, sight: Sight) -> Result<Vec<Handoff>, StoreError> {
        self.read(move |connection| {
            let seen = seen("c", 4);
            let sql = format!(
                "SELECT h.from_agent, t.agent_id, substr(h.task, 1, ?2), t.state, h.at,
                    c.id, c.project_id
                FROM handoffs h JOIN turns t ON t.id = h.turn
                JOIN conversations c ON c.id = t.conversation_id AND c.removed_at IS NULL
                    AND c.unkept_of IS NULL AND {seen}
                WHERE h.at >= ?1 AND h.waited = 1 AND h.from_agent <> t.agent_id
                ORDER BY h.at DESC, h.turn DESC LIMIT ?3"
            );
            let mut query = connection.prepare_cached(&sql)?;
            let found = query.query_map(params![since, SHOWN_TASK, MOST_SHOWN, sight], |row| {
                Ok(Handoff {
                    from: row.get(0)?,
                    to: row.get(1)?,
                    task: row.get(2)?,
                    status: row.get(3)?,
                    at: row.get(4)?,
                    conversation_id: row.get(5)?,
                    project_id: row.get(6)?,
                })
            })?;
            Ok(found.collect::<Result<_, _>>()?)
        })
        .await
    }
}

fn refused(connection: &Connection, handing: &Handing) -> Result<Option<NoHandoff>, StoreError> {
    let sql = "SELECT EXISTS (SELECT 1 FROM agents WHERE id = ?1 AND removed_at IS NULL
        AND retired_at IS NULL)";
    let there: bool = connection
        .prepare_cached(sql)?
        .query_row([&handing.to], |row| row.get(0))?;
    let sql = "SELECT EXISTS (SELECT 1 FROM turns WHERE id = ?1 AND state = 'running')";
    let asking: bool = connection
        .prepare_cached(sql)?
        .query_row([handing.from_turn.0], |row| row.get(0))?;
    if !there || !asking {
        return Ok(Some(NoHandoff::Gone));
    }
    let sql = "SELECT paused_until > ?2 FROM agents WHERE id = ?1";
    let paused: Option<bool> = connection
        .prepare_cached(sql)?
        .query_row(params![handing.to, handing.at], |row| row.get(0))?;
    if paused == Some(true) {
        return Ok(Some(NoHandoff::Paused));
    }
    // One taking the place of another is the same request.
    let sql = "SELECT count(*) FROM handoffs
        WHERE from_turn = ?1 AND waited = 1 AND instead_of IS NULL";
    let made: u32 = connection
        .prepare_cached(sql)?
        .query_row([handing.from_turn.0], |row| row.get(0))?;
    if handing.instead_of.is_none() && made >= MOST_REQUESTS {
        return Ok(Some(NoHandoff::TooMany));
    }
    let sql = "SELECT conversation_id FROM turns WHERE id = ?1";
    let conversation_id = connection
        .prepare_cached(sql)?
        .query_row([handing.from_turn.0], |row| row.get(0))?;
    if limits::held(connection, &conversation_id, &handing.to, handing.at, None)?.is_some() {
        return Ok(Some(NoHandoff::Kept));
    }
    let involved = handing.ceiling.chain.iter().chain([&handing.to]);
    let sql = "SELECT limit_usd FROM agents WHERE id = ?1";
    let mut budget: Option<f64> = None;
    for agent_id in involved {
        if spending::over(connection, Some(agent_id), handing.at)?.is_some() {
            return Ok(Some(NoHandoff::OverLimit));
        }
        let limit: Option<f64> = connection
            .prepare_cached(sql)?
            .query_row([agent_id], |row| row.get(0))?;
        budget = match (budget, limit) {
            (Some(budget), Some(limit)) => Some(budget.min(limit)),
            (budget, limit) => budget.or(limit),
        };
    }
    let sql = "WITH RECURSIVE chain (id) AS (
            SELECT ?1 UNION SELECT h.turn FROM handoffs h JOIN chain ON h.from_turn = chain.id)
        SELECT total(cost_usd) FROM turns WHERE id IN (SELECT id FROM chain)";
    let spent: f64 = connection
        .prepare_cached(sql)?
        .query_row([handing.ceiling.root.0], |row| row.get(0))?;
    Ok(budget
        .is_some_and(|budget| spent >= budget)
        .then_some(NoHandoff::OutOfBudget))
}

fn withdraw(
    connection: &Connection,
    which: &str,
    params_of: impl Params,
    at: i64,
) -> Result<Withdrawn, StoreError> {
    let sql = format!(
        "SELECT id, conversation_id, agent_id, state FROM turns
            WHERE id IN ({which}) AND state IN ('queued', 'running', 'waiting', 'limit')"
    );
    let found = connection
        .prepare_cached(&sql)?
        .query_map(params_of, |row| {
            Ok((
                TurnId(row.get(0)?),
                row.get::<_, ConversationId>(1)?,
                row.get::<_, AgentId>(2)?,
                row.get::<_, TurnState>(3)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut withdrawn = Withdrawn::default();
    for (turn, conversation_id, agent_id, state) in found {
        if state == TurnState::Running {
            withdrawn.running.push(turn);
        } else {
            let sql = "UPDATE turns SET state = 'stopped', ended_at = ?2 WHERE id = ?1";
            connection
                .prepare_cached(sql)?
                .execute(params![turn.0, at])?;
        }
        let cancelled = approvals::cancel(connection, Some(&conversation_id), &agent_id, at)?;
        withdrawn.cancelled.extend(cancelled);
    }
    Ok(withdrawn)
}

/// What a bot did beside its own talk and was not yet told of, which it now is: what a teammate
/// did beside it comes with the news of the conversation, and its own messages never do.
pub(crate) fn take_beside(
    connection: &Connection,
    conversation_id: &ConversationId,
    agent_id: &AgentId,
) -> rusqlite::Result<Vec<String>> {
    let sql = "UPDATE handoffs SET delivered = 1
        WHERE from_agent = ?2 AND beside = 1 AND delivered = 0 AND answer IS NOT NULL
            AND turn IN (SELECT id FROM turns
                WHERE conversation_id = ?1 AND agent_id = ?2 AND state = 'done')
        RETURNING answer";
    connection
        .prepare_cached(sql)?
        .query_map(params![conversation_id, agent_id], |row| row.get(0))?
        .collect()
}

/// Says which message answers a request, once its turn begins.
pub(crate) fn answers(connection: &Connection, turn: TurnId, seq: i64) -> rusqlite::Result<()> {
    let sql = "UPDATE handoffs SET message = ?2 WHERE turn = ?1";
    connection
        .prepare_cached(sql)?
        .execute(params![turn.0, seq])?;
    Ok(())
}

/// What a turn that a teammate asked for is told and held to.
pub(crate) fn errand(connection: &Connection, turn: TurnId) -> rusqlite::Result<Option<Errand>> {
    let sql = "SELECT a.name, h.task, h.ceiling, h.from_agent = t.agent_id FROM handoffs h
        JOIN turns t ON t.id = h.turn
        JOIN agents a ON a.id = h.from_agent WHERE h.turn = ?1";
    connection
        .prepare_cached(sql)?
        .query_row([turn.0], |row| {
            let ceiling: String = row.get(2)?;
            let ceiling = serde_json::from_str(&ceiling).map_err(|error| {
                rusqlite::Error::FromSqlConversionFailure(
                    2,
                    rusqlite::types::Type::Text,
                    error.into(),
                )
            })?;
            Ok(Errand {
                from: row.get(0)?,
                task: row.get(1)?,
                ceiling,
                outside: false,
                own: row.get(3)?,
            })
        })
        .optional()
}

/// The line over an answer a teammate asked for, by the place of the message.
pub(crate) fn asked_by(connection: &Connection, seq: i64) -> rusqlite::Result<Option<AskedBy>> {
    let sql = "SELECT h.from_agent, substr(h.task, 1, ?2), h.instead_of
        FROM handoffs h JOIN turns t ON t.id = h.turn
        WHERE h.message = ?1 AND h.from_agent <> t.agent_id";
    connection
        .prepare_cached(sql)?
        .query_row(params![seq, SHOWN_TASK], |row| {
            Ok(AskedBy {
                agent_id: row.get(0)?,
                task: row.get(1)?,
                instead_of: row.get(2)?,
            })
        })
        .optional()
}

/// Puts an agent back in line to go on with what the turn `from` was about. What a teammate asked
/// for stays held to the same ceiling: taking it up never gives it more.
pub(crate) fn again(
    connection: &Connection,
    from: TurnId,
    conversation_id: &ConversationId,
    agent_id: &AgentId,
) -> rusqlite::Result<()> {
    let sql = "SELECT EXISTS (SELECT 1 FROM handoffs WHERE turn = ?1)";
    let asked: bool = connection
        .prepare_cached(sql)?
        .query_row([from.0], |row| row.get(0))?;
    if !asked {
        if meetings::take_up(connection, from, conversation_id, agent_id)? {
            return Ok(());
        }
        let sql = "INSERT INTO turns (conversation_id, agent_id, state, run, run_step)
            SELECT conversation_id, agent_id, 'queued', run, run_step FROM turns
            WHERE id = ?1 AND run IN (SELECT id FROM flow_runs WHERE state = 'running')";
        let step = connection.prepare_cached(sql)?.execute([from.0])?;
        if step > 0 {
            return Ok(());
        }
        let sql = "SELECT asker FROM turns WHERE id = ?1";
        let asker: String = connection
            .prepare_cached(sql)?
            .query_row([from.0], |row| row.get(0))?;
        crate::turns::enqueue(connection, conversation_id, agent_id, &asker)?;
        let sql = "UPDATE turns SET (wake, wake_marks) = (SELECT wake, wake_marks FROM turns
                WHERE id = ?3)
            WHERE conversation_id = ?1 AND agent_id = ?2 AND state = 'queued' AND asked = 0
                AND wake IS NULL";
        connection
            .prepare_cached(sql)?
            .execute(params![conversation_id, agent_id, from.0])?;
        return Ok(());
    }
    let sql = "INSERT INTO turns (conversation_id, agent_id, state, asked, aside)
        SELECT ?1, ?2, 'queued', 1,
            iif((SELECT beside FROM handoffs WHERE turn = ?3), 2, 0)
        WHERE NOT EXISTS (SELECT 1 FROM turns
            WHERE conversation_id = ?1 AND agent_id = ?2 AND state = 'queued' AND asked = 1)";
    let added =
        connection
            .prepare_cached(sql)?
            .execute(params![conversation_id, agent_id, from.0])?;
    if added > 0 {
        let sql = "INSERT INTO handoffs
            (turn, from_turn, from_agent, task, instead_of, ceiling, at, waited, beside)
            SELECT ?2, from_turn, from_agent, task, instead_of, ceiling, at, 0, beside
            FROM handoffs WHERE turn = ?1";
        connection
            .prepare_cached(sql)?
            .execute(params![from.0, connection.last_insert_rowid()])?;
    }
    Ok(())
}
