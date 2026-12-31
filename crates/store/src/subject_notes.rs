//! The notes of the subject of a conversation: a few lines the person writes and its bots read
//! and add to by a tool. They are never told unasked.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{ConversationId, Store, StoreError};

/// The longest the notes of one conversation may be.
pub const LONGEST_NOTES: usize = 4_000;

/// A conversation that keeps nothing has no notes.
fn kept(connection: &Connection, conversation_id: &ConversationId) -> Result<String, StoreError> {
    let sql = "SELECT ifnull(n.text, '') FROM conversations c
        LEFT JOIN subject_notes n ON n.conversation_id = c.id
        WHERE c.id = ?1 AND c.unkept_of IS NULL";
    let text = connection
        .prepare_cached(sql)?
        .query_row([conversation_id], |row| row.get(0))
        .optional()?;
    text.ok_or_else(|| StoreError::Refused("nothing is noted here".to_owned()))
}

fn write(
    connection: &Connection,
    conversation_id: &ConversationId,
    text: &str,
) -> Result<(), StoreError> {
    if text.len() > LONGEST_NOTES {
        return Err(StoreError::NoRoom("notes"));
    }
    if text.is_empty() {
        let sql = "DELETE FROM subject_notes WHERE conversation_id = ?1";
        connection.execute(sql, [conversation_id])?;
    } else {
        let sql = "INSERT OR REPLACE INTO subject_notes (conversation_id, text) VALUES (?1, ?2)";
        connection.execute(sql, params![conversation_id, text])?;
    }
    Ok(())
}

impl Store {
    /// The notes of a conversation, one a line; empty when there are none.
    ///
    /// # Errors
    ///
    /// Fails when the conversation keeps nothing, or the database cannot be read.
    pub async fn subject_notes(
        &self,
        conversation_id: ConversationId,
    ) -> Result<String, StoreError> {
        let mask = self.mask();
        let mut text = self
            .read(move |connection| kept(connection, &conversation_id))
            .await?;
        mask.hide(&mut text);
        Ok(text)
    }

    /// Keeps the notes as a person wrote them.
    ///
    /// # Errors
    ///
    /// Fails when they are too long, a hidden word would be lost, or nothing is noted there.
    pub async fn write_subject_notes(
        &self,
        conversation_id: ConversationId,
        text: String,
    ) -> Result<(), StoreError> {
        let mask = self.mask();
        let change = move |connection: &Connection| {
            let before = kept(connection, &conversation_id)?;
            let text = mask.unmask(&[&before], text)?;
            write(connection, &conversation_id, text.trim())
        };
        self.writer.write(change).await
    }

    /// Adds lines below what is noted, leaving what was there as it was.
    ///
    /// # Errors
    ///
    /// Fails when there is no room, or nothing is noted there.
    pub async fn add_subject_notes(
        &self,
        conversation_id: ConversationId,
        lines: Vec<String>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let before = kept(connection, &conversation_id)?;
            let added = lines
                .iter()
                .map(|line| line.trim())
                .filter(|line| !line.is_empty() && !before.lines().any(|old| old == *line));
            let text = [before.as_str()]
                .into_iter()
                .filter(|old| !old.is_empty())
                .chain(added)
                .collect::<Vec<_>>()
                .join("\n");
            write(connection, &conversation_id, &text)
        };
        self.writer.write(change).await
    }
}
