//! Turns that answer in one request what several routines asked at the same time.

use rusqlite::{Connection, params};

use crate::{
    ConversationId, MessageId, StartedTurn, Store, StoreError, TurnId, TurnState, Usage, turns,
};

/// The turns that were to be answered with `lead`, begun beside it. One the person wrote to
/// meanwhile is left to answer by itself.
pub(crate) fn begin_joined(
    connection: &Connection,
    lead: &StartedTurn,
    at: i64,
    codex_models: Option<&[String]>,
) -> Result<Vec<StartedTurn>, StoreError> {
    let sql = "SELECT t.id, t.conversation_id FROM turns t
        JOIN conversations c ON c.id = t.conversation_id
        WHERE t.joined = ?1 AND t.state = 'queued' AND c.removed_at IS NULL
            AND (SELECT count(*) FROM messages m WHERE m.conversation_id = t.conversation_id) = 1
        ORDER BY t.id";
    let joined: Vec<(i64, ConversationId)> = connection
        .prepare_cached(sql)?
        .query_map([lead.id.0], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    joined
        .into_iter()
        .map(|(id, conversation_id)| {
            turns::begin(
                connection,
                TurnId(id),
                conversation_id,
                lead.agent.id.clone(),
                MessageId::random(),
                at,
                codex_models,
            )
        })
        .collect()
}

impl Store {
    /// Puts back in line, each to answer by itself, turns whose one answer could not be told
    /// apart. Those the person stopped stay stopped. What it cost is kept with the spending.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn part_ways(
        &self,
        turns: Vec<(TurnId, bool)>,
        spent: Usage,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            for (turn, stopped) in turns {
                let sql = "DELETE FROM messages
                    WHERE seq = (SELECT answer FROM turns WHERE id = ?1)";
                connection.prepare_cached(sql)?.execute([turn.0])?;
                // The one put in line by what was written meanwhile is covered by this one.
                let sql = "DELETE FROM turns WHERE state = 'queued' AND asked = 0 AND id <> ?1
                    AND (conversation_id, agent_id) =
                        (SELECT conversation_id, agent_id FROM turns WHERE id = ?1) AND NOT ?2";
                connection
                    .prepare_cached(sql)?
                    .execute(params![turn.0, stopped])?;
                // One whose conversation was deleted meanwhile has nobody to answer.
                let sql = "UPDATE turns SET joined = NULL, started_at = NULL, seen = NULL,
                    ended_at = NULL,
                    state = iif(?2 OR (SELECT removed_at IS NOT NULL FROM conversations c
                        WHERE c.id = turns.conversation_id), ?3, ?4)
                    WHERE id = ?1";
                connection.prepare_cached(sql)?.execute(params![
                    turn.0,
                    stopped,
                    TurnState::Stopped,
                    TurnState::Queued
                ])?;
            }
            if let Some(cost) = spent.cost_usd.filter(|cost| *cost > 0.0) {
                let sql = "INSERT INTO assemblies (ended_at, cost_usd, cost_estimated)
                    VALUES (?1, ?2, ?3)";
                connection
                    .prepare_cached(sql)?
                    .execute(params![at, cost, spent.estimated])?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }
}
