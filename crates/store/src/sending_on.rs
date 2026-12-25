//! An answer of a bot sent on to a group: a message of the person with its words, its files and
//! where it came from.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    Attachment, ConversationId, MessageId, NewMessage, SentFrom, Store, StoreError, attachments,
    conversations::{author, receive},
};

/// What a bot answered, as it may be sent on.
#[derive(Debug, Clone)]
pub struct Sendable {
    pub text: String,
    pub origin: SentFrom,
    /// The files it delivered with it.
    pub files: Vec<Attachment>,
}

impl Store {
    /// What may be sent on of an answer, as the person reads it.
    ///
    /// # Errors
    ///
    /// Fails when the conversation has no such answer of a bot.
    pub async fn sendable(
        &self,
        conversation_id: ConversationId,
        message_id: MessageId,
    ) -> Result<Sendable, StoreError> {
        let mask = self.mask();
        self.read(move |connection| {
            let sql = "SELECT m.text, a.name, c.title FROM messages m
                JOIN agents a ON a.id = m.agent_id
                JOIN conversations c ON c.id = m.conversation_id
                WHERE m.id = ?1 AND m.conversation_id = ?2 AND m.text <> ''
                    AND c.removed_at IS NULL";
            let found = connection
                .prepare_cached(sql)?
                .query_row(params![message_id, conversation_id], |row| {
                    let mut text: String = row.get(0)?;
                    let bot: String = row.get(1)?;
                    let mut title: String = row.get(2)?;
                    mask.hide(&mut text);
                    mask.hide(&mut title);
                    Ok((text, SentFrom { bot, title }))
                })
                .optional()?;
            let (text, origin) = found.ok_or(StoreError::NotFound("answer"))?;
            let files = attachments::of(connection, &conversation_id)?
                .into_iter()
                .filter(|one| {
                    one.made
                        .as_ref()
                        .is_some_and(|made| made.message == message_id)
                })
                .collect();
            Ok(Sendable {
                text,
                origin,
                files,
            })
        })
        .await
    }

    /// Puts what was sent on in a group, asking no bot: each reads it with what comes next.
    ///
    /// # Errors
    ///
    /// Fails when the conversation is gone.
    pub async fn send_on(
        &self,
        conversation_id: ConversationId,
        message: NewMessage,
        origin: SentFrom,
        files: Vec<Attachment>,
    ) -> Result<(), StoreError> {
        let origin = serde_json::to_string(&origin).map_err(|error| {
            StoreError::Sqlite(rusqlite::Error::ToSqlConversionFailure(error.into()))
        })?;
        let change = move |connection: &Connection| {
            // Before the message, which takes along what was given before it.
            for file in &files {
                attachments::insert(connection, &conversation_id, file, message.at)?;
            }
            receive(
                connection,
                &conversation_id,
                &message,
                &[],
                author(&message),
            )?;
            let sql = "UPDATE messages SET origin = ?2 WHERE id = ?1";
            connection
                .prepare_cached(sql)?
                .execute(params![message.id, origin])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}
