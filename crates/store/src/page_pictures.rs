//! The small picture of how the page a bot used ended, under its answer. It is of whoever's
//! browser it was, as the page seen live is.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{Card, ConversationId, MessageId, PersonId, Store, StoreError, items};

impl Store {
    /// Keeps the picture, base64 of a JPEG, under an answer. `None` where the answer is gone.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn keep_page_picture(
        &self,
        message_id: MessageId,
        person: PersonId,
        jpeg: String,
    ) -> Result<Option<(ConversationId, Card)>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE messages SET card = json_set(ifnull(card, '{}'), '$.page', ?2)
                WHERE id = ?1 RETURNING seq, conversation_id, card";
            let found: Option<(i64, ConversationId, Card)> = connection
                .query_row(sql, params![message_id, person], |row| {
                    let card = items::json::<Card>(row, 2)?.unwrap_or_default();
                    Ok((row.get(0)?, row.get(1)?, card))
                })
                .optional()?;
            let Some((seq, conversation_id, card)) = found else {
                return Ok(None);
            };
            let sql = "INSERT OR REPLACE INTO page_pictures (message, person, jpeg)
                VALUES (?1, ?2, ?3)";
            connection.execute(sql, params![seq, person, jpeg])?;
            Ok(Some((conversation_id, card)))
        };
        self.writer.write(change).await
    }

    /// The picture under an answer of this conversation, for whose it is.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn page_picture(
        &self,
        conversation_id: ConversationId,
        message_id: MessageId,
        person: PersonId,
    ) -> Result<Option<String>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT p.jpeg FROM page_pictures p JOIN messages m ON m.seq = p.message
                WHERE m.conversation_id = ?1 AND m.id = ?2 AND p.person = ?3";
            Ok(connection
                .prepare_cached(sql)?
                .query_row(params![conversation_id, message_id, person], |row| {
                    row.get(0)
                })
                .optional()?)
        })
        .await
    }
}
