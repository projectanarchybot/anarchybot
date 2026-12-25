//! An answer of a bot sent on to a group: a message of the person with its words, its files and
//! where it came from.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    Attachment, ConversationId, MessageId, NewMessage, SentFrom, Store, StoreError, attachments,
    conversations::{author, check_there, receive},
};

/// What one group gets: the message of the person there and its own copies of the files.
#[derive(Debug, Clone)]
pub struct SentOn {
    pub conversation_id: ConversationId,
    pub message: NewMessage,
    pub files: Vec<Attachment>,
}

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

    /// Puts what was sent on in every group at once, asking no bot: each reads it with what
    /// comes next. All of them get it or none does. Says which are new: asked again, as after a
    /// connection that fell, what is already there stays as it is.
    ///
    /// # Errors
    ///
    /// Fails when one of the conversations is gone.
    pub async fn send_on(
        &self,
        copies: Vec<SentOn>,
        origin: SentFrom,
    ) -> Result<Vec<bool>, StoreError> {
        let origin = serde_json::to_string(&origin).map_err(|error| {
            StoreError::Sqlite(rusqlite::Error::ToSqlConversionFailure(error.into()))
        })?;
        let change = move |connection: &Connection| {
            let mut new = Vec::with_capacity(copies.len());
            for copy in &copies {
                let sql = "SELECT EXISTS (SELECT 1 FROM messages WHERE id = ?1)";
                let there: bool = connection
                    .prepare_cached(sql)?
                    .query_row([&copy.message.id], |row| row.get(0))?;
                new.push(!there);
                if there {
                    continue;
                }
                let (conversation_id, message) = (&copy.conversation_id, &copy.message);
                check_there(connection, conversation_id)?;
                // Before the message, which takes along what was given before it.
                for file in &copy.files {
                    attachments::insert(connection, conversation_id, file, message.at)?;
                }
                receive(connection, conversation_id, message, &[], author(message))?;
                let sql = "UPDATE messages SET origin = ?2 WHERE id = ?1";
                connection
                    .prepare_cached(sql)?
                    .execute(params![message.id, origin])?;
            }
            Ok(new)
        };
        self.writer.write(change).await
    }
}
