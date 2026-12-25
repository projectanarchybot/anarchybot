//! Where the answers came from. Kept as the pieces are given to the bot, and read with what the
//! one looking may see of each, as it is now.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;

use crate::{
    ConversationId, Fact, MessageId, PersonId, SourceKind, Store, StoreError, TurnId, facts,
};

/// Characters of the sentence that stands as the title of a note.
const TITLE: usize = 120;

/// A piece a tool gave the bot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnswerSource {
    pub kind: SourceKind,
    /// What it points to.
    pub id: String,
    pub title: String,
    pub day: Option<String>,
    /// Of a thing: its kind and list.
    pub item_kind: String,
    pub list: String,
    /// Who may see it once it is gone. Absent: everybody.
    pub owner: Option<PersonId>,
}

/// A source as one person sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSource {
    pub kind: SourceKind,
    pub id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub day: Option<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub item_kind: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub list: String,
    /// What it points to was deleted.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub gone: bool,
    /// Of a note: the sentence itself, to say it is right, mend it or forget it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fact: Option<Fact>,
}

impl Store {
    /// Keeps the pieces under the answer being written by a turn, each once, and says which answer
    /// that is when it gained one. A conversation that keeps nothing keeps none of them.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn keep_sources(
        &self,
        turn: TurnId,
        sources: Vec<AnswerSource>,
    ) -> Result<Option<(ConversationId, MessageId)>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT m.seq, m.id, m.conversation_id FROM turns t
                JOIN messages m ON m.seq = t.answer
                JOIN conversations c ON c.id = m.conversation_id
                WHERE t.id = ?1 AND c.unkept_of IS NULL AND c.removed_at IS NULL";
            let found: Option<(i64, MessageId, ConversationId)> = connection
                .prepare_cached(sql)?
                .query_row([turn.0], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
                .optional()?;
            let Some((message, message_id, conversation_id)) = found else {
                return Ok(None);
            };
            let sql = "INSERT INTO answer_sources
                    (message, kind, ref, title, day, item_kind, list, owner)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) ON CONFLICT DO NOTHING";
            let mut insert = connection.prepare_cached(sql)?;
            let mut added = 0;
            for source in &sources {
                added += insert.execute(params![
                    message,
                    source.kind,
                    source.id,
                    source.title,
                    source.day,
                    source.item_kind,
                    source.list,
                    source.owner,
                ])?;
            }
            Ok((added > 0).then_some((conversation_id, message_id)))
        };
        self.writer.write(change).await
    }

    /// The sources of an answer that `person` may see, in the order they were read. Of what they
    /// may not see, not even the title comes.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn sources(
        &self,
        conversation_id: ConversationId,
        message_id: MessageId,
        person: PersonId,
    ) -> Result<Vec<ShownSource>, StoreError> {
        let mask = self.mask();
        self.read(move |connection| {
            // What is still there says who sees it now; what is gone, who saw it then. A note and
            // a page go with their rows, by the triggers.
            let sql = "SELECT s.kind, s.ref,
                    CASE s.kind WHEN 'note' THEN n.text
                        WHEN 'page' THEN p.title ELSE s.title END,
                    s.day, s.item_kind, s.list,
                    CASE s.kind
                        WHEN 'thing' THEN i.id IS NULL
                        WHEN 'document' THEN i.id IS NULL
                        WHEN 'conversation' THEN c.id IS NULL OR c.removed_at IS NOT NULL
                        WHEN 'mail' THEN NOT EXISTS (SELECT 1 FROM mail_accounts a
                            WHERE a.id = substr(s.ref, 1, instr(s.ref, '.') - 1)
                                AND a.person_id = ?3)
                        WHEN 'event' THEN NOT EXISTS (SELECT 1 FROM calendar_objects o
                            JOIN calendar_sources k ON k.id = o.source_id
                            WHERE o.seq = CAST(s.ref AS INTEGER) AND k.person_id = ?3)
                        ELSE 0 END
                FROM messages m
                JOIN answer_sources s ON s.message = m.seq
                LEFT JOIN items i ON s.kind IN ('thing', 'document') AND i.id = s.ref
                LEFT JOIN conversations c ON s.kind = 'conversation' AND c.id = s.ref
                LEFT JOIN memory_notes n ON s.kind = 'note' AND n.id = s.ref
                LEFT JOIN memory_pages p ON s.kind = 'page' AND p.id = s.ref
                WHERE m.id = ?1 AND m.conversation_id = ?2 AND CASE
                    WHEN s.kind IN ('mail', 'event') THEN s.owner = ?3
                    WHEN s.kind = 'note' THEN n.id IS NOT NULL
                        AND (n.owner IS NULL OR n.owner = ?3)
                    WHEN s.kind = 'page' THEN p.id IS NOT NULL
                        AND (p.owner IS NULL OR p.owner = ?3)
                    WHEN i.id IS NOT NULL THEN i.owner IS NULL OR i.owner = ?3
                    WHEN c.id IS NOT NULL THEN c.unkept_of = ?3 OR c.unkept_of IS NULL
                        AND (c.owner IS NULL OR c.owner = ?3)
                    ELSE s.owner IS NULL OR s.owner = ?3 END
                ORDER BY s.rowid";
            let mut shown: Vec<ShownSource> = connection
                .prepare_cached(sql)?
                .query_map(params![message_id, conversation_id, person], read)?
                .collect::<rusqlite::Result<_>>()?;
            for source in &mut shown {
                mask.hide(&mut source.title);
                if source.kind == SourceKind::Note {
                    // Cut only now: half of a hidden word would not be known as one.
                    if let Some((end, _)) = source.title.char_indices().nth(TITLE) {
                        source.title.truncate(end);
                    }
                    source.fact = facts::fact(connection, Some(&person), &source.id)?;
                    if let Some(fact) = &mut source.fact {
                        mask.fact(fact);
                    }
                }
            }
            Ok(shown)
        })
        .await
    }
}

fn read(row: &Row<'_>) -> rusqlite::Result<ShownSource> {
    Ok(ShownSource {
        kind: row.get(0)?,
        id: row.get(1)?,
        title: row.get(2)?,
        day: row.get(3)?,
        item_kind: row.get(4)?,
        list: row.get(5)?,
        gone: row.get(6)?,
        fact: None,
    })
}
