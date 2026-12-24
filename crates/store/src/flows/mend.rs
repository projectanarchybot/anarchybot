//! What the person does, from the screen, with a step that failed or is late. What was ready is
//! never done again.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;

use super::{Stopping, Way, chooses, late::DUE, run, stop_turns};
use crate::{
    AgentId, ConversationId, FlowRunId, PersonId, RunState, Stand, Store, StoreError, TurnState,
    access::used, conversations::join, items::json,
};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "how", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Mend {
    /// The step again, by the bot it has.
    Again,
    /// By another bot.
    Hand { agent_id: AgentId },
    /// The run goes on without it.
    Skip,
    /// One more hour before it is late.
    More,
}

/// The step being mended.
struct Stuck {
    stand: Stand,
    late: bool,
    agent_id: AgentId,
    ways: Vec<Way>,
    chosen: Option<u32>,
    conversation_id: ConversationId,
}

impl Store {
    /// Mends a step of a run that failed, or is late. Returns what was running for it.
    ///
    /// # Errors
    ///
    /// Fails when there is no such step, when it is neither late nor failed, or when the bot is
    /// not one `by` may use.
    pub async fn mend_step(
        &self,
        id: FlowRunId,
        step: u32,
        mend: Mend,
        by: PersonId,
        at: i64,
    ) -> Result<Stopping, StoreError> {
        let change = move |connection: &Connection| {
            let found = stuck(connection, &id, step)?.ok_or(StoreError::NotFound("flow"))?;
            let under_way = found.stand == Stand::On && found.late;
            if !(under_way || found.stand == Stand::Failed && mend != Mend::More) {
                return Err(StoreError::Refused(
                    "the step is neither late nor failed".to_owned(),
                ));
            }
            if mend == Mend::More {
                let sql = format!(
                    "UPDATE flow_run_steps AS s SET extra = extra + max(0, ?3 - ({DUE}))
                        + 3600000, late_at = NULL WHERE run_id = ?1 AND position = ?2"
                );
                connection.execute(&sql, params![id, step, at])?;
                return Ok(Stopping::default());
            }
            let sql = "UPDATE flow_runs SET state = ?2, ended_at = NULL
                WHERE id = ?1 AND state = ?3";
            connection.execute(sql, params![id, RunState::Running, RunState::Failed])?;
            let mut stopping = Stopping::default();
            stop_turns(connection, &id, Some(step), at, &mut stopping)?;
            run::entered(connection, &id, step, at)?;
            mended(connection, &id, step, Stand::On)?;
            match &mend {
                Mend::Again => {
                    usable(connection, &found.agent_id, &by)?;
                    join(connection, &found.conversation_id, &found.agent_id)?;
                    run::insert_turn(
                        connection,
                        &found.conversation_id,
                        &id,
                        step,
                        &found.agent_id,
                        TurnState::Queued,
                    )?;
                }
                Mend::Hand { agent_id } => {
                    usable(connection, agent_id, &by)?;
                    run::hand_over(connection, &found.conversation_id, &id, step, agent_id)?;
                }
                Mend::Skip => {
                    let unchosen = found
                        .chosen
                        .is_none_or(|chosen| found.ways.iter().all(|way| way.to != chosen));
                    if chooses(&found.ways) && unchosen {
                        run::ask_way(connection, &id, step, at)?;
                    } else {
                        mended(connection, &id, step, Stand::Done)?;
                    }
                }
                Mend::More => {}
            }
            run::advance(connection, &id, at)?;
            Ok(stopping)
        };
        self.writer.write(change).await
    }
}

fn stuck(connection: &Connection, id: &FlowRunId, step: u32) -> rusqlite::Result<Option<Stuck>> {
    let sql = "SELECT s.state, s.late_at IS NOT NULL, s.agent_id, s.ways, s.chosen,
            r.conversation_id
        FROM flow_run_steps s JOIN flow_runs r ON r.id = s.run_id
        WHERE r.id = ?1 AND s.position = ?2 AND s.agent_id IS NOT NULL
            AND r.state IN ('running', 'failed')";
    connection
        .prepare_cached(sql)?
        .query_row(params![id, step], |row| {
            Ok(Stuck {
                stand: row.get(0)?,
                late: row.get(1)?,
                agent_id: row.get(2)?,
                ways: json(row, 3)?.unwrap_or_default(),
                chosen: row.get(4)?,
                conversation_id: row.get(5)?,
            })
        })
        .optional()
}

fn mended(
    connection: &Connection,
    id: &FlowRunId,
    step: u32,
    stand: Stand,
) -> rusqlite::Result<()> {
    let sql = "UPDATE flow_run_steps SET state = ?3, wrong = NULL, tries = 0, handed = 0
        WHERE run_id = ?1 AND position = ?2";
    connection.execute(sql, params![id, step, stand])?;
    Ok(())
}

/// Fails when the bot is not there to be given work by `person`.
pub(super) fn usable(
    connection: &Connection,
    agent_id: &AgentId,
    person: &PersonId,
) -> Result<(), StoreError> {
    let sql = format!(
        "SELECT 1 FROM agents a WHERE a.id = ?1 AND a.removed_at IS NULL
            AND a.retired_at IS NULL AND {}",
        used("a", "?2")
    );
    let mut query = connection.prepare_cached(&sql)?;
    if !query.exists(params![agent_id, person])? {
        return Err(StoreError::NotFound("agent"));
    }
    Ok(())
}
