//! What is a person's, read for them to take: the conversations they spoke in, what was written
//! down for them and the files that came with it. No password, key or sealed field is read here.

use rusqlite::Row;

use crate::{AttachmentId, ConversationId, PersonId, Store, StoreError};

/// The conversation `c` is the person's `?1` alone: theirs by name, or one no other person spoke
/// in. In one of these what the bots said is theirs too.
const ALONE: &str = "(c.owner IS ?1 OR NOT EXISTS (SELECT 1 FROM messages o
    WHERE o.conversation_id = c.id AND o.agent_id IS NULL AND o.routine IS NULL
        AND o.automation IS NULL AND o.app IS NULL AND ifnull(o.person_id, 'owner') <> ?1))";
/// The message `m` was written by the person `?1`.
const THEIRS: &str = "m.agent_id IS NULL AND m.routine IS NULL AND m.automation IS NULL
    AND m.app IS NULL AND ifnull(m.person_id, 'owner') = ?1";

/// A conversation the person spoke in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnTalk {
    pub conversation_id: ConversationId,
    /// Nobody else spoke in it, so it goes whole. Otherwise only what the person wrote.
    pub alone: bool,
}

/// What kind of thing a written one is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnKind {
    Memory,
    Thing,
    Routine,
    Automation,
}

/// Something written down that is the person's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnNote {
    pub kind: OwnKind,
    pub title: String,
    pub text: String,
}

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn own_talks(&self, person: PersonId) -> Result<Vec<OwnTalk>, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "SELECT c.id, {ALONE} FROM conversations c
                    WHERE c.removed_at IS NULL AND (c.owner = ?1 OR EXISTS
                        (SELECT 1 FROM messages m WHERE m.conversation_id = c.id AND {THEIRS}))
                    ORDER BY c.updated_at"
            );
            let talks = connection
                .prepare(&sql)?
                .query_map([&person], |row| {
                    Ok(OwnTalk {
                        conversation_id: row.get(0)?,
                        alone: row.get(1)?,
                    })
                })?
                .collect::<Result<_, _>>()?;
            Ok(talks)
        })
        .await
    }

    /// The memory, things, routines and automations of the person, each kind together.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn own_notes(&self, person: PersonId) -> Result<Vec<OwnNote>, StoreError> {
        self.read(move |connection| {
            let mut notes = Vec::new();
            for (kind, sql) in [
                (
                    OwnKind::Memory,
                    "SELECT title, text FROM memory_pages WHERE ifnull(owner, 'owner') = ?1
                        UNION ALL
                        SELECT '', text FROM memory_notes WHERE ifnull(owner, 'owner') = ?1",
                ),
                (
                    OwnKind::Thing,
                    "SELECT title, text FROM items WHERE ifnull(owner, 'owner') = ?1 ORDER BY seq",
                ),
                (
                    OwnKind::Routine,
                    "SELECT name, task FROM routines WHERE ifnull(person_id, 'owner') = ?1",
                ),
                (
                    OwnKind::Automation,
                    "SELECT name, steps FROM automations WHERE person_id = ?1",
                ),
            ] {
                let read = |row: &Row<'_>| {
                    Ok(OwnNote {
                        kind,
                        title: row.get(0)?,
                        text: row.get(1)?,
                    })
                };
                for note in connection.prepare(sql)?.query_map([&person], read)? {
                    notes.push(note?);
                }
            }
            Ok(notes)
        })
        .await
    }

    /// The files of the conversations that are the person's alone, and the ones they sent with
    /// what they wrote anywhere.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn own_files(&self, person: PersonId) -> Result<Vec<AttachmentId>, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "SELECT a.id FROM attachments a
                    JOIN conversations c ON c.id = a.conversation_id
                    LEFT JOIN messages m ON m.id = a.said_in
                    WHERE c.removed_at IS NULL AND (c.owner = ?1 OR (m.id IS NOT NULL AND {THEIRS})
                        OR {ALONE} AND EXISTS (SELECT 1 FROM messages m
                            WHERE m.conversation_id = c.id AND {THEIRS}))
                    ORDER BY a.at"
            );
            let files = connection
                .prepare(&sql)?
                .query_map([&person], |row| row.get(0))?
                .collect::<Result<_, _>>()?;
            Ok(files)
        })
        .await
    }
}
