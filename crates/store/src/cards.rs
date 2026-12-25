//! What a bot puts under its answer for the person to act on.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{AgentId, Card, ConversationId, MessageId, Store, StoreError, TurnId};

impl Store {
    /// Puts a card under the answer a turn is writing, in the place of one put before. Says where
    /// that answer is, unless the turn no longer writes one.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn put_message_card(
        &self,
        turn: TurnId,
        card: &Card,
    ) -> Result<Option<(ConversationId, MessageId)>, StoreError> {
        let card = serde_json::to_string(card).map_err(|error| {
            StoreError::Sqlite(rusqlite::Error::ToSqlConversionFailure(error.into()))
        })?;
        let change = move |connection: &Connection| {
            let sql = "UPDATE messages SET card = ?2
                WHERE seq = (SELECT answer FROM turns WHERE id = ?1 AND state = 'running')
                RETURNING conversation_id, id";
            Ok(connection
                .prepare_cached(sql)?
                .query_row(params![turn.0, card], |row| Ok((row.get(0)?, row.get(1)?)))
                .optional()?)
        };
        self.writer.write(change).await
    }

    /// The bot whose idea waits for a go-ahead: the last thing it said, with nothing of a person
    /// after it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn waiting_proposal(
        &self,
        conversation_id: ConversationId,
    ) -> Result<Option<AgentId>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT m.agent_id FROM messages m
                WHERE m.conversation_id = ?1 AND m.seq > ifnull((SELECT seq FROM messages
                        WHERE conversation_id = ?1 AND agent_id IS NULL
                        ORDER BY seq DESC LIMIT 1), 0)
                    AND m.card ->> 'proposal'
                    AND NOT EXISTS (SELECT 1 FROM messages n WHERE n.conversation_id = ?1
                        AND n.seq > m.seq AND n.agent_id = m.agent_id)
                ORDER BY m.seq DESC LIMIT 1";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([&conversation_id], |row| row.get(0))
                .optional()?)
        })
        .await
    }
}
