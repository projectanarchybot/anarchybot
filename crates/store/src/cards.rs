//! What a bot puts under its answer for the person to act on.

use rusqlite::{Connection, OptionalExtension, Params, params, types::FromSql};

use crate::{AgentId, Card, ConversationId, MessageId, Receipt, Store, StoreError, TurnId, items};

/// The row a statement gives back, with the card in its third column.
pub(crate) fn card_row<A: FromSql, B: FromSql>(
    connection: &Connection,
    sql: &str,
    params: impl Params,
) -> Result<Option<(A, B, Card)>, StoreError> {
    Ok(connection
        .prepare_cached(sql)?
        .query_row(params, |row| {
            let card = items::json::<Card>(row, 2)?.unwrap_or_default();
            Ok((row.get(0)?, row.get(1)?, card))
        })
        .optional()?)
}

impl Store {
    /// Puts a card under the answer a turn is writing, in the place of one put before, keeping
    /// what was paid under it. Says where that answer is and the card as it stands, unless the
    /// turn no longer writes one.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn put_message_card(
        &self,
        turn: TurnId,
        card: &Card,
    ) -> Result<Option<(ConversationId, MessageId, Card)>, StoreError> {
        let card = items::written(card);
        let change = move |connection: &Connection| {
            // What the answer already holds stays: the new card has none of it, and a patch
            // with nothing takes nothing away.
            let sql = "UPDATE messages SET card = json_patch(?2, json_object(
                    'paid', card -> '$.paid', 'vote', card ->> '$.vote'))
                WHERE seq = (SELECT answer FROM turns WHERE id = ?1 AND state = 'running')
                RETURNING conversation_id, id, card";
            card_row(connection, sql, params![turn.0, card])
        };
        self.writer.write(change).await
    }

    /// Adds a payment to the card under the answer of a turn.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn add_receipt(
        &self,
        turn: TurnId,
        receipt: &Receipt,
    ) -> Result<Option<(ConversationId, MessageId, Card)>, StoreError> {
        let receipt = items::written(receipt);
        let change = move |connection: &Connection| {
            let sql = "UPDATE messages SET card = json_set(ifnull(card, '{}'), '$.paid',
                    json_insert(ifnull(card -> '$.paid', json('[]')), '$[#]', json(?2)))
                WHERE seq = (SELECT answer FROM turns WHERE id = ?1)
                RETURNING conversation_id, id, card";
            card_row(connection, sql, params![turn.0, &receipt])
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
