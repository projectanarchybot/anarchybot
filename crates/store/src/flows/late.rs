//! Steps past their deadline. What a step waits for the person does not count, nor the time the
//! person holds the run.

use rusqlite::{Connection, params};

use super::{Stopping, run, stop_turns};
use crate::{
    AgentId, ConversationId, FlowRunId, Late, PersonId, Store, StoreError, TurnId, asker::AUTHOR,
    items::json,
};

/// When a step `s` is past its deadline.
pub(super) const DUE: &str = "s.entered_at + json_extract(s.deadline, '$.minutes') * 60000
    + s.extra + ifnull((SELECT sum(a.answered_at - a.asked_at) FROM approvals a
        JOIN turns w ON w.id = a.turn
        WHERE w.run = s.run_id AND w.run_step = s.position AND w.id > s.since), 0)";

/// The steps under way that the clock is counting, with their latest turn.
const TIMED: &str = "FROM flow_runs r JOIN messages m ON m.seq = r.request
    JOIN flow_run_steps s ON s.run_id = r.id AND s.state = 'on'
    JOIN turns t ON t.id = (SELECT max(id) FROM turns
        WHERE run = s.run_id AND run_step = s.position AND id > s.since)
    WHERE r.state = 'running' AND NOT r.paused AND s.late_at IS NULL AND s.deadline IS NOT NULL
        AND t.state IN ('queued', 'running')
        AND NOT EXISTS (SELECT 1 FROM approvals a JOIN turns w ON w.id = a.turn
            WHERE w.run = s.run_id AND w.run_step = s.position AND a.answer IS NULL)";

/// A step found past its deadline.
#[derive(Debug, Clone)]
pub struct Overdue {
    /// What is done about it now.
    pub then: Late,
    pub conversation_id: ConversationId,
    /// Who was on it.
    pub agent_id: AgentId,
    /// Who asked for the run.
    pub person: PersonId,
    pub flow: String,
    pub step: String,
    /// The turn that was answering: to be reminded, or stopped when the step was handed over.
    pub turn: Option<TurnId>,
}

impl Store {
    /// When the next step is past its deadline.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn next_deadline(&self) -> Result<Option<i64>, StoreError> {
        self.read(|connection| {
            let sql = format!("SELECT min({DUE}) {TIMED}");
            let mut query = connection.prepare_cached(&sql)?;
            Ok(query.query_row([], |row| row.get(0))?)
        })
        .await
    }

    /// The steps that are past their deadline at `at`, each given once, with what the flow says
    /// to do already done when it is to hand the step over.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn take_overdue(&self, at: i64) -> Result<Vec<Overdue>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = format!(
                "SELECT r.id, s.position, s.deadline, r.conversation_id, s.agent_id, {AUTHOR},
                    r.name, coalesce(s.title, s.task), iif(t.state = 'running', t.id, NULL),
                    s.handed OR EXISTS (SELECT 1 FROM turns d WHERE d.run = s.run_id
                        AND d.run_step = s.position AND d.id > s.since AND d.touched)
                {TIMED} AND {DUE} <= ?1"
            );
            let found = connection
                .prepare_cached(&sql)?
                .query_map([at], |row| {
                    let deadline: Option<super::Deadline> = json(row, 2)?;
                    let overdue = Overdue {
                        then: deadline.map_or(Late::Tell, |deadline| deadline.then),
                        conversation_id: row.get(3)?,
                        agent_id: row.get(4)?,
                        person: row.get(5)?,
                        flow: row.get(6)?,
                        step: row.get(7)?,
                        turn: row.get::<_, Option<i64>>(8)?.map(TurnId),
                    };
                    let kept: bool = row.get(9)?;
                    Ok((row.get(0)?, row.get(1)?, kept, overdue))
                })?
                .collect::<rusqlite::Result<Vec<(FlowRunId, u32, bool, Overdue)>>>()?;
            let mut all = Vec::with_capacity(found.len());
            for (run_id, position, kept, mut overdue) in found {
                let passed = overdue.then == Late::Hand
                    && !kept
                    && pass_on(connection, &run_id, position, &mut overdue, at)?;
                if !passed {
                    if overdue.then == Late::Hand {
                        overdue.then = Late::Tell;
                    }
                    let sql = "UPDATE flow_run_steps SET late_at = ?3
                        WHERE run_id = ?1 AND position = ?2";
                    connection
                        .prepare_cached(sql)?
                        .execute(params![run_id, position, at])?;
                }
                all.push(overdue);
            }
            Ok(all)
        };
        self.writer.write(change).await
    }
}

/// Hands a late step to another bot, which has the whole time again. Says whether there was one.
fn pass_on(
    connection: &Connection,
    run_id: &FlowRunId,
    position: u32,
    overdue: &mut Overdue,
    at: i64,
) -> Result<bool, StoreError> {
    let Some(heir) = run::heir(connection, run_id, position)? else {
        return Ok(false);
    };
    stop_turns(
        connection,
        run_id,
        Some(position),
        at,
        &mut Stopping::default(),
    )?;
    run::entered(connection, run_id, position, at)?;
    run::hand_over(
        connection,
        &overdue.conversation_id,
        run_id,
        position,
        &heir,
    )?;
    Ok(true)
}
