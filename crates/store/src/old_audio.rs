//! The sound of what a person recorded, taken away after the days they chose. The words stay:
//! they are the message.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    Attachment, AttachmentId, ConversationId, PersonId, Store, StoreError, attachments,
    people::found,
};

const DAY: i64 = 24 * 60 * 60 * 1000;
/// Taken in one write, so that none holds the database for long.
const AT_ONCE: u32 = 200;

impl Store {
    /// After how many days the recordings of `person` go. `None` keeps them.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn audio_days(&self, person: PersonId) -> Result<Option<u32>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT audio_days FROM people WHERE id = ?1";
            let days = connection
                .prepare_cached(sql)?
                .query_row([&person], |row| row.get(0))
                .optional()?;
            Ok(days.flatten())
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when there is no such person, or the database cannot be written.
    pub async fn set_audio_days(
        &self,
        person: PersonId,
        days: Option<u32>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE people SET audio_days = ?2 WHERE id = ?1 AND removed_at IS NULL";
            found(connection.execute(sql, params![person, days])?, "person")
        };
        self.writer.write(change).await
    }

    /// Takes out the recordings older than their person keeps them, at `now`, a number at a time.
    /// Returns what was taken, whose bytes are still to be deleted. A recording with no words
    /// stays: it is all there is of what was said.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn take_old_audio(
        &self,
        now: i64,
    ) -> Result<Vec<(ConversationId, Attachment)>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT a.conversation_id, a.id FROM people p
                JOIN messages m ON ifnull(m.person_id, 'owner') = p.id AND m.agent_id IS NULL
                JOIN attachments a ON a.said_in = m.id
                WHERE p.audio_days IS NOT NULL AND m.text <> '' AND a.made IS NULL
                    AND a.at < ?1 - p.audio_days * ?2
                LIMIT ?3";
            let old: Vec<(ConversationId, AttachmentId)> = connection
                .prepare_cached(sql)?
                .query_map(params![now, DAY, AT_ONCE], |row| {
                    Ok((row.get(0)?, row.get(1)?))
                })?
                .collect::<rusqlite::Result<_>>()?;
            let mut taken = Vec::with_capacity(old.len());
            for (conversation, id) in old {
                if let Some(attachment) = attachments::delete(connection, &conversation, &id)? {
                    taken.push((conversation, attachment));
                }
            }
            Ok(taken)
        };
        self.writer.write(change).await
    }
}
