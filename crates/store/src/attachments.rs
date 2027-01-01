//! The files the person attached to conversations. The bytes are elsewhere: see `migrations`.

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    AgentId, Attached, Attachment, AttachmentId, AttachmentKind, ConversationId, FILE_ARRIVED,
    Happening, MessageId, PersonId, Store, StoreError, TurnId, automations,
    binned::{self, Gone},
    conversations::is_removed,
    moving::column,
};

const COLUMNS: &str = "id, name, bytes, kind, extension, heard, said_in, pages, made, recorded";
/// How many they are, for what is selected after them.
const COUNT: usize = 10;

/// What one conversation may hold.
const MOST_FILES: u32 = 100;
const MOST_BYTES: i64 = 200 * 1024 * 1024;
/// A file past this is a big one, which does not count in [`MOST_BYTES`].
const BIG: i64 = 25 * 1024 * 1024;

pub(crate) fn insert(
    connection: &Connection,
    conversation_id: &ConversationId,
    attachment: &Attachment,
    at: i64,
) -> rusqlite::Result<()> {
    let sql = "INSERT INTO attachments
        (id, conversation_id, name, extension, kind, bytes, at, heard, said_in, pages, made, recorded)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)";
    // Only strings, which always become JSON.
    let made = attachment.made.as_ref();
    let made = made.and_then(|made| serde_json::to_string(made).ok());
    let recorded = attachment.recorded.as_ref();
    let recorded = recorded.and_then(|recorded| serde_json::to_string(recorded).ok());
    connection.prepare_cached(sql)?.execute(params![
        attachment.id,
        conversation_id,
        attachment.name,
        attachment.extension,
        attachment.kind,
        attachment.bytes,
        at,
        attachment.heard,
        attachment.said_in,
        attachment.pages,
        made,
        recorded
    ])?;
    Ok(())
}

impl Store {
    /// # Errors
    ///
    /// Fails when the conversation holds as much as it may.
    pub async fn add_attachment(
        &self,
        conversation_id: ConversationId,
        attachment: Attachment,
        by: PersonId,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            // One still to be created may receive files ahead of its first message.
            if is_removed(connection, &conversation_id)? {
                return Err(StoreError::Removed);
            }
            // Big ones are held back by the room left on the disk, not by the conversation.
            let sql = "SELECT count(*), ifnull(sum(iif(bytes <= ?2, bytes, 0)), 0)
                FROM attachments WHERE conversation_id = ?1 AND recorded IS NULL";
            let (files, bytes): (u32, i64) = connection
                .prepare_cached(sql)?
                .query_row(params![conversation_id, BIG], |row| {
                    Ok((row.get(0)?, row.get(1)?))
                })?;
            let counted = if attachment.bytes <= BIG {
                attachment.bytes
            } else {
                0
            };
            // A recording that could not be kept would be lost: the disk is its only limit.
            let full = files >= MOST_FILES || bytes + counted > MOST_BYTES;
            if full && attachment.recorded.is_none() {
                return Err(StoreError::Full);
            }
            insert(connection, &conversation_id, &attachment, at)?;
            // What the person said is a message, what a bot made is its answer and a recording is
            // of a call: none is a file given.
            if attachment.said_in.is_some()
                || attachment.made.is_some()
                || attachment.recorded.is_some()
            {
                return Ok(());
            }
            let happening = Happening {
                event: FILE_ARRIVED,
                owner: Some(by.as_str()),
                conversation: Some(&conversation_id),
                key: None,
            };
            automations::note(connection, &happening, at, |_| {
                let data = [
                    ("file", attachment.id.to_string()),
                    ("title", attachment.name.clone()),
                    ("type", attachment.kind.as_str().to_owned()),
                ];
                Ok(Some(
                    data.into_iter()
                        .map(|(name, value)| (name.to_owned(), value.into()))
                        .collect(),
                ))
            })
        };
        self.writer.write(change).await
    }

    /// The files of a conversation and the recordings of its calls, each of which only its maker
    /// may be given: see [`Attachment::theirs`].
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn attachments_and_recordings(
        &self,
        conversation_id: ConversationId,
    ) -> Result<Vec<Attachment>, StoreError> {
        let mask = self.mask();
        self.read(move |connection| {
            let mut files = of_with(connection, &conversation_id, true)?;
            mask.recordings(&mut files);
            Ok(files)
        })
        .await
    }

    /// The recordings `person` made, with their conversations.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn recordings_of(
        &self,
        person: PersonId,
    ) -> Result<Vec<(ConversationId, Attachment)>, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "SELECT {COLUMNS}, conversation_id FROM attachments WHERE recorded ->> 'by' = ?1"
            );
            connection
                .prepare_cached(&sql)?
                .query_map([&person], |row| Ok((row.get(COUNT)?, read(row)?)))?
                .collect::<rusqlite::Result<_>>()
                .map_err(StoreError::from)
        })
        .await
    }

    /// The files of a conversation, oldest first. No recording is among them.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn attachments(
        &self,
        conversation_id: ConversationId,
    ) -> Result<Vec<Attachment>, StoreError> {
        self.read(move |connection| Ok(of(connection, &conversation_id)?))
            .await
    }

    /// How what began a turn reached the server: `photo` with a picture, `voice` said in a
    /// recording, else `written`.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn turn_came_as(&self, turn: TurnId) -> Result<&'static str, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT m.conversation_id, m.id FROM turns t
                JOIN messages m ON m.conversation_id = t.conversation_id AND m.agent_id IS NULL
                    AND m.seq <= t.seen
                WHERE t.id = ?1 ORDER BY m.seq DESC LIMIT 1";
            let began: Option<(ConversationId, MessageId)> = connection
                .prepare_cached(sql)?
                .query_row([turn.0], |row| Ok((row.get(0)?, row.get(1)?)))
                .optional()?;
            let brought = match began {
                Some((conversation_id, message_id)) => {
                    given_with(connection, &conversation_id, &message_id)?
                }
                None => Vec::new(),
            };
            Ok(
                if brought.iter().any(|one| one.kind == AttachmentKind::Image) {
                    "photo"
                } else if brought.iter().any(|one| one.said_in.is_some()) {
                    "voice"
                } else {
                    "written"
                },
            )
        })
        .await
    }

    /// One attachment and the conversation it belongs to.
    ///
    /// # Errors
    ///
    /// Fails when there is no such attachment.
    pub async fn attachment(
        &self,
        id: AttachmentId,
    ) -> Result<(ConversationId, Attachment), StoreError> {
        self.read(move |connection| {
            let sql = format!("SELECT {COLUMNS}, conversation_id FROM attachments WHERE id = ?1");
            connection
                .prepare_cached(&sql)?
                .query_row([&id], |row| Ok((row.get(COUNT)?, read(row)?)))
                .optional()?
                .ok_or(StoreError::NotFound("attachment"))
        })
        .await
    }

    /// Returns what was removed, when it was there.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_attachment(
        &self,
        conversation_id: ConversationId,
        id: AttachmentId,
        by: PersonId,
    ) -> Result<Option<Attachment>, StoreError> {
        let change = move |connection: &Connection| {
            let remove = |connection: &Connection| {
                let removed = delete(connection, &conversation_id, &id)?;
                recount(connection, &conversation_id)?;
                Ok(removed)
            };
            // A recording is taken away by who made it alone.
            let sql = "SELECT EXISTS (SELECT 1 FROM attachments
                WHERE id = ?1 AND recorded ->> 'by' <> ?2)";
            if connection.query_row(sql, params![id, by], |row| row.get::<_, bool>(0))? {
                return Ok(None);
            }
            // One chosen and never sent is a draft, not a thing that was kept, and nothing is
            // kept of a conversation that keeps nothing.
            let sql = "SELECT EXISTS (SELECT 1 FROM attachments
                WHERE id = ?1 AND (said_in IS NULL AND made IS NULL AND recorded IS NULL AND NOT taken
                    OR conversation_id IN
                        (SELECT id FROM conversations WHERE unkept_of IS NOT NULL)))";
            match connection.query_row(sql, [&id], |row| row.get::<_, bool>(0))? {
                true => remove(connection),
                false => binned::keeping(connection, Gone::File(&id), &by, remove),
            }
        };
        self.writer.write(change).await
    }

    /// Forgets the files added before `before` to conversations that were never created, and
    /// returns the ids of all the ones kept.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn sweep_attachments(&self, before: i64) -> Result<Vec<AttachmentId>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM attachments WHERE at < ?1
                AND conversation_id NOT IN (SELECT id FROM conversations)";
            connection.execute(sql, [before])?;
            // Those in the bin keep their files too.
            let sql = "SELECT id FROM attachments UNION ALL SELECT file_id FROM bin_files";
            Ok(column(connection, sql)?)
        };
        self.writer.write(change).await
    }
}

/// Forgets one file of a conversation, returning it when it was there.
pub(crate) fn delete(
    connection: &Connection,
    conversation_id: &ConversationId,
    id: &AttachmentId,
) -> rusqlite::Result<Option<Attachment>> {
    let sql = format!(
        "DELETE FROM attachments WHERE conversation_id = ?1 AND id = ?2 RETURNING {COLUMNS}"
    );
    connection
        .query_row(&sql, params![conversation_id, id], read)
        .optional()
}

/// Says again what came with the messages of a conversation, for the search, after files left
/// it: the same sum as when each arrived, over those that carried something.
pub(crate) fn recount(
    connection: &Connection,
    conversation_id: &ConversationId,
) -> rusqlite::Result<()> {
    let sql = "UPDATE messages SET carries = ifnull(
        (SELECT max(a.kind = 'image') + 2 * max(a.kind <> 'image') FROM attachments a
            WHERE a.conversation_id = ?1 AND a.said_in IS NULL AND a.recorded IS NULL AND NOT a.taken
                AND iif(a.made IS NULL,
                    messages.agent_id IS NULL AND a.at <= messages.at AND a.at > ifnull(
                        (SELECT max(p.at) FROM messages p
                            WHERE p.conversation_id = ?1 AND p.seq < messages.seq), 0),
                    a.made ->> 'message' = messages.id)), 0)
        WHERE conversation_id = ?1 AND carries <> 0";
    connection.prepare_cached(sql)?.execute([conversation_id])?;
    Ok(())
}

pub(crate) fn of(
    connection: &Connection,
    conversation_id: &ConversationId,
) -> rusqlite::Result<Vec<Attachment>> {
    of_with(connection, conversation_id, false)
}

pub(crate) fn of_with(
    connection: &Connection,
    conversation_id: &ConversationId,
    recordings: bool,
) -> rusqlite::Result<Vec<Attachment>> {
    // With the message of a person that took each one along, which a recording has not.
    let sql = format!(
        "SELECT {COLUMNS}, (SELECT m.id FROM messages m WHERE m.conversation_id = ?1
                AND attachments.recorded IS NULL
                AND m.agent_id IS NULL AND m.routine IS NULL AND m.at >= attachments.at
                ORDER BY m.seq LIMIT 1)
        FROM attachments WHERE conversation_id = ?1 AND NOT taken AND (?2 OR recorded IS NULL)
        ORDER BY at, rowid"
    );
    connection
        .prepare_cached(&sql)?
        .query_map(params![conversation_id, recordings], |row| {
            Ok(Attachment {
                message_id: row.get(COUNT)?,
                ..read(row)?
            })
        })?
        .collect()
}

/// The files of a conversation as a turn of an agent sees them. Without a session to continue,
/// all of them are new to it.
pub(crate) fn for_turn(
    connection: &Connection,
    conversation_id: &ConversationId,
    agent_id: &AgentId,
    turn: TurnId,
    has_session: bool,
) -> rusqlite::Result<Vec<Attached>> {
    // What the session knows is what was there when its last whole turn began.
    let sql = format!(
        "SELECT {COLUMNS}, ?4 = 0 OR at >= ifnull(
            (SELECT max(started_at) FROM turns WHERE conversation_id = ?1 AND agent_id = ?2
                AND id < ?3 AND state IN ('done', 'stopped')), 0)
        FROM attachments WHERE conversation_id = ?1 AND NOT taken AND recorded IS NULL
        ORDER BY at, rowid"
    );
    connection
        .prepare_cached(&sql)?
        .query_map(
            params![conversation_id, agent_id, turn.0, has_session],
            |row| {
                Ok(Attached {
                    attachment: read(row)?,
                    is_new: row.get(COUNT)?,
                })
            },
        )?
        .collect()
}

/// The files that came with a message: what was said in it, and what was given since the one
/// before.
pub(crate) fn given_with(
    connection: &Connection,
    conversation_id: &ConversationId,
    message_id: &MessageId,
) -> rusqlite::Result<Vec<Attachment>> {
    let sql = format!(
        "SELECT {COLUMNS} FROM attachments a, (SELECT seq, at FROM messages WHERE id = ?2) m
        WHERE a.conversation_id = ?1 AND NOT a.taken AND a.recorded IS NULL AND (a.said_in = ?2 OR a.said_in IS NULL AND a.at <= m.at
            AND a.at > ifnull((SELECT max(at) FROM messages
                WHERE conversation_id = ?1 AND seq < m.seq), 0))"
    );
    connection
        .prepare_cached(&sql)?
        .query_map(params![conversation_id, message_id], read)?
        .collect()
}

fn read(row: &Row<'_>) -> rusqlite::Result<Attachment> {
    Ok(Attachment {
        id: row.get(0)?,
        name: row.get(1)?,
        bytes: row.get(2)?,
        kind: row.get(3)?,
        extension: row.get(4)?,
        heard: row.get(5)?,
        said_in: row.get(6)?,
        message_id: None,
        pages: row.get(7)?,
        made: row.get(8)?,
        recorded: row.get(9)?,
    })
}
