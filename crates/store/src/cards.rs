//! What a bot puts under its answer for the person to act on.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{AgentId, Card, ConversationId, MessageId, Receipt, Store, StoreError, TurnId, items};

/// An answer nothing seen shows to be done, to be looked at again.
#[derive(Debug, Clone)]
pub struct LookAgain {
    pub agent_id: AgentId,
    pub said: String,
    /// As it stands now, saying it was asked.
    pub card: Card,
}

fn carded(
    connection: &Connection,
    sql: &str,
    turn: TurnId,
    json: &str,
) -> Result<Option<(ConversationId, MessageId, Card)>, StoreError> {
    Ok(connection
        .prepare_cached(sql)?
        .query_row(params![turn.0, json], |row| {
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
            // What the program itself put there stays: a patch with nothing removes nothing else.
            let sql = "UPDATE messages SET card = json_patch(?2,
                    json_object('paid', card -> '$.paid', 'split', card -> '$.split'))
                WHERE seq = (SELECT answer FROM turns WHERE id = ?1 AND state = 'running')
                RETURNING conversation_id, id, card";
            carded(connection, sql, turn, &card)
        };
        self.writer.write(change).await
    }

    /// Puts one part of the card under the answer of a turn, beside what is there. `part` is the
    /// name of a field of [`Card`].
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn put_card_part(
        &self,
        turn: TurnId,
        part: &'static str,
        value: &impl serde::Serialize,
    ) -> Result<Option<(ConversationId, MessageId, Card)>, StoreError> {
        let value = items::written(value);
        let change = move |connection: &Connection| {
            let sql = "UPDATE messages SET card = json_set(ifnull(card, '{}'), '$.' || ?3,
                    json(?2))
                WHERE seq = (SELECT answer FROM turns WHERE id = ?1)
                RETURNING conversation_id, id, card";
            Ok(connection
                .prepare_cached(sql)?
                .query_row(params![turn.0, value, part], |row| {
                    let card = items::json::<Card>(row, 2)?.unwrap_or_default();
                    Ok((row.get(0)?, row.get(1)?, card))
                })
                .optional()?)
        };
        self.writer.write(change).await
    }

    /// Takes note that the person asked for an unchecked answer to be looked at again, once.
    /// `None` when there is no such thing to look at or it was already asked.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn look_again(
        &self,
        conversation_id: ConversationId,
        message_id: MessageId,
    ) -> Result<Option<LookAgain>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE messages SET card = json_set(card, '$.proof.again', json('true'))
                WHERE conversation_id = ?1 AND id = ?2 AND card ->> '$.proof.unchecked'
                    AND card -> '$.proof.again' IS NULL
                RETURNING agent_id, text, card";
            Ok(connection
                .prepare_cached(sql)?
                .query_row(params![conversation_id, message_id], |row| {
                    Ok(LookAgain {
                        agent_id: row.get(0)?,
                        said: row.get(1)?,
                        card: items::json::<Card>(row, 2)?.unwrap_or_default(),
                    })
                })
                .optional()?)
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
            carded(connection, sql, turn, &receipt)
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
