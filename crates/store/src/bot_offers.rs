//! A bot offered to a person for a kind of request they keep making of their main bot.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::{AgentId, ConversationId, PersonId, ProposalId, Store, StoreError};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BotOffer {
    pub id: ProposalId,
    /// What keeps being asked, as the person wrote it.
    pub label: String,
    pub times: u32,
}

impl Store {
    /// The last messages a person sent to one bot alone, the latest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn asked_of(
        &self,
        person: PersonId,
        agent_id: AgentId,
        limit: u32,
    ) -> Result<Vec<String>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT m.text FROM messages m
                JOIN conversations c ON c.id = m.conversation_id
                WHERE m.agent_id IS NULL AND ifnull(m.person_id, 'owner') = ?1
                    AND c.unkept_of IS NULL AND c.removed_at IS NULL
                    AND EXISTS (SELECT 1 FROM participants p
                        WHERE p.conversation_id = c.id AND p.agent_id = ?2)
                    AND (SELECT count(*) FROM participants p WHERE p.conversation_id = c.id) = 1
                ORDER BY m.seq DESC LIMIT ?3";
            let texts = connection
                .prepare_cached(sql)?
                .query_map(params![person, agent_id, limit], |row| row.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            Ok(texts)
        })
        .await
    }

    /// The words of every kind of request a bot was already offered for, answered or not.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn offered_kinds(&self, person: PersonId) -> Result<Vec<String>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT words FROM bot_offers WHERE person_id = ?1";
            let kinds = connection
                .prepare_cached(sql)?
                .query_map([person], |row| row.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            Ok(kinds)
        })
        .await
    }

    /// Offers a bot in a conversation. `words` is what tells the kind of request.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn offer_bot(
        &self,
        person: PersonId,
        conversation_id: ConversationId,
        words: String,
        offer: BotOffer,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO bot_offers
                    (id, person_id, conversation_id, words, label, times)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6)";
            let BotOffer { id, label, times } = offer;
            connection.execute(
                sql,
                params![id, person, conversation_id, words, label, times],
            )?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The offer a person has not answered in a conversation.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn bot_offer(
        &self,
        person: PersonId,
        conversation_id: ConversationId,
    ) -> Result<Option<BotOffer>, StoreError> {
        let mask = self.mask();
        let mut offer = self
            .read(move |connection| {
                let sql = "SELECT id, label, times FROM bot_offers
                    WHERE person_id = ?1 AND conversation_id = ?2 AND NOT answered";
                let offer = connection
                    .prepare_cached(sql)?
                    .query_row(params![person, conversation_id], |row| {
                        Ok(BotOffer {
                            id: row.get(0)?,
                            label: row.get(1)?,
                            times: row.get(2)?,
                        })
                    })
                    .optional()?;
                Ok(offer)
            })
            .await?;
        if let Some(offer) = &mut offer {
            mask.hide(&mut offer.label);
        }
        Ok(offer)
    }

    /// Takes the offer away, made or refused. It stays kept, so that it is never made again.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn answer_bot_offer(
        &self,
        person: PersonId,
        id: ProposalId,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE bot_offers SET answered = 1 WHERE id = ?1 AND person_id = ?2";
            connection.execute(sql, params![id, person])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}
