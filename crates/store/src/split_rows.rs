//! The rows of a request split in several, each a task of the board with its own conversation.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::{
    AgentId, Ceiling, ConversationId, ItemId, MessageId, Sight, Stage, Store, StoreError, TurnId,
};

/// One row as the person sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SplitRow {
    pub id: ItemId,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<AgentId>,
    pub stage: Stage,
    /// Why it was left undone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// What only the person can say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asks: Option<String>,
    /// How its bot ended it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<ConversationId>,
}

impl Store {
    /// Puts a task as a row under the answer a turn is writing.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn put_split_row(
        &self,
        turn: TurnId,
        item: ItemId,
        ceiling: Option<Ceiling>,
        asks: Option<String>,
    ) -> Result<(), StoreError> {
        let ceiling = ceiling
            .map(|ceiling| serde_json::to_string(&ceiling))
            .transpose()
            .map_err(|error| rusqlite::Error::ToSqlConversionFailure(error.into()))?;
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO split_rows (item, message, ceiling, asks)
                SELECT ?2, answer, ?3, ?4 FROM turns WHERE id = ?1 AND answer IS NOT NULL";
            connection
                .prepare_cached(sql)?
                .execute(params![turn.0, item, ceiling, asks])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Notes what the row this turn works on is missing, which only the person can say.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn row_asks(&self, turn: TurnId, asks: String) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE split_rows SET asks = ?2 WHERE item IN (SELECT i.id FROM items i
                JOIN turns t ON t.conversation_id = i.conversation_id WHERE t.id = ?1)";
            connection
                .prepare_cached(sql)?
                .execute(params![turn.0, asks])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Whether the conversation is the work of a row.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn is_row(&self, conversation_id: ConversationId) -> Result<bool, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM split_rows r JOIN items i ON i.id = r.item
                WHERE i.conversation_id = ?1)";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([&conversation_id], |row| row.get(0))?)
        })
        .await
    }

    /// The rows under one answer, of those `sight` may see, in the order they were made.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn split_rows(
        &self,
        conversation_id: ConversationId,
        message_id: MessageId,
        sight: Sight,
    ) -> Result<Vec<SplitRow>, StoreError> {
        let mask = self.mask();
        self.read(move |connection| {
            let sql = "SELECT i.id, i.title, i.agent_id, i.stage, i.reason, r.asks,
                    iif(i.stage = 'done', (SELECT a.text FROM messages a
                        WHERE a.conversation_id = i.conversation_id AND a.agent_id = i.agent_id
                            AND a.text <> ''
                        ORDER BY a.seq DESC LIMIT 1), NULL),
                    i.conversation_id
                FROM split_rows r JOIN items i ON i.id = r.item
                    JOIN messages m ON m.seq = r.message
                WHERE m.conversation_id = ?1 AND m.id = ?2 AND (i.owner IS NULL OR i.owner = ?3)
                ORDER BY i.seq";
            let mut rows = connection
                .prepare_cached(sql)?
                .query_map(params![conversation_id, message_id, sight], |row| {
                    Ok(SplitRow {
                        id: row.get(0)?,
                        title: row.get(1)?,
                        agent_id: row.get(2)?,
                        stage: row.get(3)?,
                        reason: row.get(4)?,
                        asks: row.get(5)?,
                        said: row.get(6)?,
                        conversation_id: row.get(7)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            for row in &mut rows {
                mask.hide(&mut row.title);
                row.asks.iter_mut().for_each(|asks| mask.hide(asks));
                row.said.iter_mut().for_each(|said| mask.hide(said));
            }
            Ok(rows)
        })
        .await
    }
}

/// What the bot of the work of a conversation may do at most, when a bot gave it that work.
pub(crate) fn ceiling(
    connection: &Connection,
    conversation_id: &ConversationId,
) -> rusqlite::Result<Option<Ceiling>> {
    let sql = "SELECT r.ceiling FROM split_rows r JOIN items i ON i.id = r.item
        WHERE i.conversation_id = ?1 AND r.ceiling IS NOT NULL";
    let kept: Option<String> = connection
        .prepare_cached(sql)?
        .query_row([conversation_id], |row| row.get(0))
        .optional()?;
    kept.map(|kept| {
        serde_json::from_str(&kept).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, error.into())
        })
    })
    .transpose()
}

/// Nothing is missing any more: the person said something in the work of the row, or started it.
pub(crate) fn answered(
    connection: &Connection,
    conversation_id: &ConversationId,
) -> rusqlite::Result<()> {
    let sql = "UPDATE split_rows SET asks = NULL WHERE asks IS NOT NULL
        AND item IN (SELECT id FROM items WHERE conversation_id = ?1)";
    connection.prepare_cached(sql)?.execute([conversation_id])?;
    Ok(())
}
