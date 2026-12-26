//! How far each person saw each group: who read a message, and what somebody missed in a long
//! absence. Written when a person comes to a conversation or leaves it, never as they scroll.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::{
    ConversationId, May, MessageId, Named, PersonId, Store, StoreError, access, asker::AUTHOR,
};

/// Away this long, what was said meanwhile may be summed up.
const AWAY_MS: i64 = 4 * 60 * 60 * 1000;
/// The offer to sum it up stays this long after the person is back.
const OFFERED_MS: i64 = 30 * 60 * 1000;
/// Fewer new messages than this are read sooner than summed up.
const LEAST_MISSED: u32 = 20;
/// Messages given to be summed up, the latest, and the characters of each.
const MOST_SUMMED: u32 = 200;
const OF_EACH: u32 = 600;

/// What a person missed in one long absence from a group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Missed {
    /// Messages others wrote meanwhile.
    pub count: u32,
    /// When they were last there.
    pub since: i64,
    #[serde(skip)]
    pub after_seq: i64,
    #[serde(skip)]
    pub upto_seq: i64,
}

/// One message as it is summed up: its id, who wrote it and how it begins.
pub type Summed = (MessageId, String, String);

impl Store {
    /// The offer to sum up what this person missed, while it stands.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn missed(
        &self,
        conversation_id: ConversationId,
        person: PersonId,
        at: i64,
    ) -> Result<Option<Missed>, StoreError> {
        self.read(move |connection| Ok(missed(connection, &conversation_id, &person, at)?))
            .await
    }

    /// Who read a message of this person, of those who see its conversation and tell what they
    /// read. `watching` have it on their screen right now. Nobody, to who does not tell.
    ///
    /// # Errors
    ///
    /// Fails when the message is not theirs, or the database cannot be read.
    pub async fn readers(
        &self,
        conversation_id: ConversationId,
        message_id: MessageId,
        person: PersonId,
        watching: Vec<PersonId>,
    ) -> Result<Vec<PersonId>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT seq FROM messages WHERE id = ?1 AND conversation_id = ?2
                AND agent_id IS NULL AND ifnull(person_id, 'owner') = ?3";
            let seq: i64 = connection
                .query_row(sql, params![message_id, conversation_id, person], |row| {
                    row.get(0)
                })
                .optional()?
                .ok_or(StoreError::NotFound("message of yours"))?;
            if hides(connection, &person)? {
                return Ok(Vec::new());
            }
            let watching =
                serde_json::Value::from_iter(watching.iter().map(ToString::to_string)).to_string();
            let sql = "SELECT id FROM people p WHERE removed_at IS NULL AND NOT hides_reading
                AND id <> ?3 AND (id IN (SELECT value FROM json_each(?4)) OR EXISTS
                    (SELECT 1 FROM read_marks WHERE conversation_id = ?1 AND person_id = p.id
                        AND seq >= ?2))
                ORDER BY joined_at, id";
            let read = connection
                .prepare_cached(sql)?
                .query_map(params![conversation_id, seq, person, watching], |row| {
                    row.get(0)
                })?
                .collect::<rusqlite::Result<Vec<PersonId>>>()?;
            let thing = Named::Conversation(conversation_id.clone());
            let mut seeing = Vec::with_capacity(read.len());
            for one in read {
                if access::may(connection, &one, &thing)? != May::Nothing {
                    seeing.push(one);
                }
            }
            Ok(seeing)
        })
        .await
    }

    /// Whether this person does not tell what they read.
    ///
    /// The messages of a stretch, the oldest first, with words hidden.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn missed_messages(
        &self,
        conversation_id: ConversationId,
        missed: Missed,
    ) -> Result<Vec<Summed>, StoreError> {
        let mask = self.mask();
        let mut messages = self
            .read(move |connection| {
                let sql = format!(
                    "SELECT m.id, coalesce(a.name, nullif(p.name, ''), 'the owner'),
                        substr(m.text, 1, {OF_EACH})
                    FROM messages m
                        LEFT JOIN agents a ON a.id = m.agent_id
                        LEFT JOIN people p ON m.agent_id IS NULL AND p.id = {AUTHOR}
                    WHERE m.conversation_id = ?1 AND m.seq > ?2 AND m.seq <= ?3 AND m.text <> ''
                    ORDER BY m.seq DESC LIMIT {MOST_SUMMED}"
                );
                let mut query = connection.prepare_cached(&sql)?;
                let found = query.query_map(
                    params![conversation_id, missed.after_seq, missed.upto_seq],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )?;
                Ok(found.collect::<rusqlite::Result<Vec<Summed>>>()?)
            })
            .await?;
        messages.reverse();
        for (_, author, text) in &mut messages {
            mask.hide(author);
            mask.hide(text);
        }
        Ok(messages)
    }

    /// What was summed up of this stretch for whoever asked before.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn missed_summary(
        &self,
        conversation_id: ConversationId,
        missed: Missed,
    ) -> Result<Option<String>, StoreError> {
        let mask = self.mask();
        let mut summed: Option<String> = self
            .read(move |connection| {
                let sql = "SELECT lines FROM missed_summaries
                    WHERE conversation_id = ?1 AND after_seq = ?2 AND upto_seq = ?3";
                Ok(connection
                    .prepare_cached(sql)?
                    .query_row(
                        params![conversation_id, missed.after_seq, missed.upto_seq],
                        |row| row.get(0),
                    )
                    .optional()?)
            })
            .await?;
        if let Some(summed) = &mut summed {
            mask.hide(summed);
        }
        Ok(summed)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn keep_missed_summary(
        &self,
        conversation_id: ConversationId,
        missed: Missed,
        lines: String,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT OR REPLACE INTO missed_summaries
                    (conversation_id, after_seq, upto_seq, lines) VALUES (?1, ?2, ?3, ?4)";
            connection.execute(
                sql,
                params![conversation_id, missed.after_seq, missed.upto_seq, lines],
            )?;
            Ok(())
        };
        self.writer.write(change).await
    }
}

fn hides(connection: &Connection, person: &PersonId) -> rusqlite::Result<bool> {
    let sql = "SELECT hides_reading FROM people WHERE id = ?1";
    let hides = connection
        .prepare_cached(sql)?
        .query_row([person], |row| row.get(0))
        .optional()?;
    Ok(hides.unwrap_or(false))
}

/// Notes that this person saw a group up to its latest message. Says what they missed when they
/// were away long and much was said.
pub(crate) fn mark(
    connection: &Connection,
    conversation_id: &ConversationId,
    person: &PersonId,
    at: i64,
) -> rusqlite::Result<Option<Missed>> {
    let sql = "SELECT (SELECT ifnull(max(seq), 0) FROM messages WHERE conversation_id = ?1)
        WHERE (SELECT count(*) FROM participants WHERE conversation_id = ?1) > 1";
    let latest: Option<i64> = connection
        .prepare_cached(sql)?
        .query_row([conversation_id], |row| row.get(0))
        .optional()?;
    let Some(latest) = latest else {
        return Ok(None);
    };
    let sql = "SELECT seq, at FROM read_marks WHERE conversation_id = ?1 AND person_id = ?2";
    let before: Option<(i64, i64)> = connection
        .prepare_cached(sql)?
        .query_row(params![conversation_id, person], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .optional()?;
    let missed = match before.filter(|(_, seen_at)| at.saturating_sub(*seen_at) >= AWAY_MS) {
        Some((after_seq, since)) => {
            let count = said_by_others(connection, conversation_id, person, after_seq, latest)?;
            (count >= LEAST_MISSED).then_some(Missed {
                count,
                since,
                after_seq,
                upto_seq: latest,
            })
        }
        None => None,
    };
    let sql = "INSERT INTO read_marks (conversation_id, person_id, seq, at) VALUES (?1, ?2, ?3, ?4)
        ON CONFLICT DO UPDATE SET seq = ?3, at = ?4";
    connection
        .prepare_cached(sql)?
        .execute(params![conversation_id, person, latest, at])?;
    if let Some(missed) = missed {
        let sql = "UPDATE read_marks SET missed_after = ?3, missed_upto = ?4, missed_since = ?5,
            returned_at = ?6 WHERE conversation_id = ?1 AND person_id = ?2";
        connection.prepare_cached(sql)?.execute(params![
            conversation_id,
            person,
            missed.after_seq,
            missed.upto_seq,
            missed.since,
            at
        ])?;
    }
    Ok(missed)
}

fn said_by_others(
    connection: &Connection,
    conversation_id: &ConversationId,
    person: &PersonId,
    after_seq: i64,
    upto_seq: i64,
) -> rusqlite::Result<u32> {
    let sql = "SELECT count(*) FROM messages WHERE conversation_id = ?1 AND seq > ?3
        AND seq <= ?4 AND text <> ''
        AND (agent_id IS NOT NULL OR ifnull(person_id, 'owner') <> ?2)";
    connection.prepare_cached(sql)?.query_row(
        params![conversation_id, person, after_seq, upto_seq],
        |row| row.get(0),
    )
}

/// [`Store::missed`].
pub(crate) fn missed(
    connection: &Connection,
    conversation_id: &ConversationId,
    person: &PersonId,
    at: i64,
) -> rusqlite::Result<Option<Missed>> {
    let sql = "SELECT missed_after, missed_upto, missed_since FROM read_marks
        WHERE conversation_id = ?1 AND person_id = ?2 AND returned_at > ?3";
    let gap: Option<(i64, i64, i64)> = connection
        .prepare_cached(sql)?
        .query_row(params![conversation_id, person, at - OFFERED_MS], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })
        .optional()?;
    let Some((after_seq, upto_seq, since)) = gap else {
        return Ok(None);
    };
    let count = said_by_others(connection, conversation_id, person, after_seq, upto_seq)?;
    Ok(Some(Missed {
        count,
        since,
        after_seq,
        upto_seq,
    }))
}
