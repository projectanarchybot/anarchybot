//! Where in a conversation a bot was given another model, so that it can be told there.

use rusqlite::{Connection, params};
use serde::Serialize;

use crate::{AgentId, ConversationId, Store, StoreError};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelChange {
    pub agent_id: AgentId,
    /// The model it answers with from then on.
    pub model: String,
    pub at: i64,
}

/// Every change told in a conversation, the oldest first.
pub(crate) fn of(
    connection: &Connection,
    conversation_id: &ConversationId,
) -> rusqlite::Result<Vec<ModelChange>> {
    let sql = "SELECT agent_id, model, at FROM model_changes
        WHERE conversation_id = ?1 ORDER BY at, rowid";
    connection
        .prepare_cached(sql)?
        .query_map([conversation_id], |row| {
            Ok(ModelChange {
                agent_id: row.get(0)?,
                model: row.get(1)?,
                at: row.get(2)?,
            })
        })?
        .collect()
}

impl Store {
    /// Keeps a change of model in a conversation, and says which it holds after.
    ///
    /// # Errors
    ///
    /// Fails when there is no such conversation or bot.
    pub async fn add_model_change(
        &self,
        conversation_id: ConversationId,
        agent_id: AgentId,
        model: String,
        at: i64,
    ) -> Result<Vec<ModelChange>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO model_changes (conversation_id, agent_id, model, at)
                VALUES (?1, ?2, ?3, ?4)";
            connection.prepare_cached(sql)?.execute(params![
                conversation_id,
                agent_id,
                model,
                at
            ])?;
            Ok(of(connection, &conversation_id)?)
        };
        self.writer.write(change).await
    }
}
