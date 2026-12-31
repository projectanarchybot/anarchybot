//! The summary of a long conversation as a person reads and corrects it. What they write is kept
//! apart from what bots summarize, which never writes over it, and stands ahead of it.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::{ConversationId, PersonId, Store, StoreError, hidden_words::Mask};

/// The longest a person may leave a summary.
pub const LONGEST_SUMMARY: usize = 8_000;

/// What the bots of a person take up of a conversation, and how much of it that stands for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub text: String,
    /// The messages it is read in the place of.
    pub messages: u32,
}

/// What the person wrote, what was summarized after it, and the last message they cover.
pub(crate) struct Kept {
    pub(crate) written: Option<String>,
    pub(crate) noted: Option<String>,
    pub(crate) upto: i64,
}

/// What stands for a conversation for a person: what they wrote, and what was summarized after
/// that. With `agent`, only of that bot's notes. `None` when there is nothing of either.
pub(crate) fn kept(
    connection: &Connection,
    conversation_id: &ConversationId,
    agent: Option<&str>,
    person: &str,
) -> rusqlite::Result<Option<Kept>> {
    let sql = "SELECT summary, summary_upto FROM sessions
        WHERE conversation_id = ?1 AND asker = ?2 AND (?3 IS NULL OR agent_id = ?3)
            AND summary IS NOT NULL
        ORDER BY summary_upto DESC LIMIT 1";
    let noted: Option<(String, i64)> = connection
        .prepare_cached(sql)?
        .query_row(params![conversation_id, person, agent], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .optional()?;
    let sql = "SELECT text, upto FROM corrected_summaries
        WHERE conversation_id = ?1 AND person = ?2";
    let written: Option<(String, i64)> = connection
        .prepare_cached(sql)?
        .query_row(params![conversation_id, person], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .optional()?;
    Ok(match (written, noted) {
        (None, None) => None,
        (None, Some((noted, upto))) => Some(Kept {
            written: None,
            noted: Some(noted),
            upto,
        }),
        (Some((written, upto)), noted) => {
            let later = noted.filter(|(_, noted_upto)| *noted_upto > upto);
            Some(Kept {
                written: Some(written),
                upto: later.as_ref().map_or(upto, |(_, newer)| *newer),
                noted: later.map(|(noted, _)| noted),
            })
        }
    })
}

impl Kept {
    /// As the person reads it.
    fn shown(&self) -> String {
        [self.written.as_deref(), self.noted.as_deref()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join("\n\n")
    }
}

/// The messages told word for word after a summary up to `upto` begin after this one, of which
/// there are `tail` with words.
pub(crate) fn before_tail(
    connection: &Connection,
    conversation_id: &ConversationId,
    upto: i64,
    tail: u32,
) -> rusqlite::Result<i64> {
    let sql = "SELECT ifnull(min(seq), 1) - 1 FROM (SELECT seq FROM messages
        WHERE conversation_id = ?1 AND seq <= ?2 AND text <> '' ORDER BY seq DESC LIMIT ?3)";
    connection
        .prepare_cached(sql)?
        .query_row(params![conversation_id, upto, tail], |row| row.get(0))
}

fn read(
    connection: &Connection,
    conversation_id: &ConversationId,
    person: &str,
    mask: &Mask,
) -> rusqlite::Result<Option<(Kept, Summary)>> {
    let Some(kept) = kept(connection, conversation_id, None, person)? else {
        return Ok(None);
    };
    let covered = before_tail(connection, conversation_id, kept.upto, crate::resting::TAIL)?;
    let sql = "SELECT count(*) FROM messages
        WHERE conversation_id = ?1 AND seq <= ?2 AND text <> ''";
    let messages = connection
        .prepare_cached(sql)?
        .query_row(params![conversation_id, covered], |row| row.get(0))?;
    let mut text = kept.shown();
    mask.hide(&mut text);
    Ok(Some((kept, Summary { text, messages })))
}

impl Store {
    /// What stands for the older part of a conversation for this person, when there is something.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn summary(
        &self,
        conversation_id: ConversationId,
        person: PersonId,
    ) -> Result<Option<Summary>, StoreError> {
        let mask = self.mask();
        self.read(move |connection| {
            let found = read(connection, &conversation_id, person.as_str(), &mask)?;
            Ok(found.map(|(_, summary)| summary))
        })
        .await
    }

    /// Keeps the summary as the person wrote it. The sessions that began from the one before are
    /// begun anew, so that the next answer is made from this one.
    ///
    /// # Errors
    ///
    /// Fails when there is no summary to correct, or a hidden word would be lost.
    pub async fn correct_summary(
        &self,
        conversation_id: ConversationId,
        person: PersonId,
        text: String,
    ) -> Result<(), StoreError> {
        let mask = self.mask();
        let change = move |connection: &Connection| {
            let Some((kept, _)) = read(connection, &conversation_id, person.as_str(), &mask)?
            else {
                return Err(StoreError::NotFound("summary"));
            };
            let text = mask.unmask(&[&kept.shown()], text)?;
            let sql = "INSERT OR REPLACE INTO corrected_summaries
                (conversation_id, person, text, upto) VALUES (?1, ?2, ?3, ?4)";
            connection.execute(sql, params![conversation_id, person, text, kept.upto])?;
            // A turn under way began from what was there before: its session is not kept.
            let sql = "UPDATE turns SET forgot = 1 WHERE conversation_id = ?1
                AND state = 'running' AND agent_id IN (SELECT agent_id FROM sessions
                    WHERE conversation_id = ?1 AND asker = ?2 AND summary IS NOT NULL)";
            connection.execute(sql, params![conversation_id, person])?;
            let sql = "UPDATE sessions SET session = '', rules = NULL, memory = NULL,
                    heard_rules = NULL, heard_memory = NULL, quiet_at = NULL, asked_summary = 0
                WHERE conversation_id = ?1 AND asker = ?2 AND summary IS NOT NULL";
            connection.execute(sql, params![conversation_id, person])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}
