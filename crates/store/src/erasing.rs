//! Taking away a message, or one file of it, for good: with its answer, its other versions and
//! all that was made from it. What was done outside stays done.

use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    AgentId, Attachment, AttachmentId, ConversationId, MessageId, PersonId, Removed, Store,
    StoreError, TurnId, attachments, board,
    conversations::{self, is_removed},
    mending::{drop_waiting, start_over, under_way},
    turns::enqueue,
};

/// What taking something away leaves to be done outside the database.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Erased {
    /// The answers that were being written, which only the engine can stop.
    pub running: Vec<TurnId>,
    /// The files whose bytes are to be deleted.
    pub files: Vec<Attachment>,
    /// Nothing was left of the conversation, so it went too.
    pub emptied: Option<Removed>,
}

/// One message on its way out.
struct Going {
    seq: i64,
    id: MessageId,
    /// Written by a person, or in their place.
    said: bool,
}

/// A file of the conversation, and the message of a person it came with.
struct File {
    id: AttachmentId,
    owner: Option<i64>,
    /// The answer that delivered it, of one a bot made.
    made_in: Option<MessageId>,
}

impl Store {
    /// Takes away the message, or only `file` of it, with what was answered. Who wrote it may, and
    /// who owns the conversation.
    ///
    /// # Errors
    ///
    /// Fails when `person` may not, or a flow or a meeting is going on in the conversation.
    pub async fn erase(
        &self,
        conversation_id: ConversationId,
        message_id: MessageId,
        file: Option<AttachmentId>,
        person: PersonId,
        at: i64,
    ) -> Result<Erased, StoreError> {
        let change = move |connection: &Connection| {
            erase(
                connection,
                &conversation_id,
                &message_id,
                file.as_ref(),
                &person,
                at,
            )
        };
        self.writer.write(change).await
    }
}

fn erase(
    connection: &Connection,
    conversation: &ConversationId,
    message_id: &MessageId,
    file: Option<&AttachmentId>,
    person: &PersonId,
    at: i64,
) -> Result<Erased, StoreError> {
    let seq = allowed(connection, conversation, message_id, person)?;
    under_way(connection, conversation)?;

    let answers = answers(connection, conversation, seq)?;
    // The message on the screen and what it was before.
    let mut family = HashSet::from([seq]);
    family.extend(siblings(connection, seq)?.iter().map(|sibling| sibling.0));
    let files = files(connection, conversation)?;
    let of_family = |one: &&File| one.owner.is_some_and(|owner| family.contains(&owner));
    let whole = match file {
        None => true,
        Some(file) => {
            if !files.iter().filter(of_family).any(|one| &one.id == file) {
                return Err(StoreError::NotFound("attachment"));
            }
            // Without the file and without words, nothing is left of it.
            let empty = "SELECT text = '' FROM messages WHERE seq = ?1";
            connection.query_row(empty, [seq], |row| row.get(0))?
                && files.iter().filter(of_family).count() == 1
        }
    };

    let mut going = answers;
    let mut hidden = HashSet::new();
    let mut heads: Vec<i64> = vec![seq];
    if whole {
        going.push(Going {
            seq,
            id: message_id.clone(),
            said: true,
        });
        heads.extend(going.iter().filter(|one| one.said).map(|one| one.seq));
    }
    // Every other version of what goes, and of what goes with those.
    let mut done = HashSet::new();
    while let Some(head) = heads.pop() {
        if !done.insert(head) {
            continue;
        }
        for (_, holder) in siblings(connection, head)? {
            // The one on the screen shares the conversation with all that stays.
            if holder == *conversation || !hidden.insert(holder.clone()) {
                continue;
            }
            for one in messages_of(connection, &holder)? {
                if one.said {
                    heads.push(one.seq);
                }
                going.push(one);
            }
        }
    }

    let gone_ids: Vec<&MessageId> = going.iter().map(|one| &one.id).collect();
    let gone_seqs: HashSet<i64> = going.iter().map(|one| one.seq).collect();
    let taken = files.iter().filter(|one| {
        let made = one.made_in.as_ref();
        // What a bot made goes with the answer that delivered it.
        made.is_some_and(|answer| gone_ids.contains(&answer))
            || match file {
                Some(file) if !whole => &one.id == file,
                _ => made.is_none() && one.owner.is_some_and(|owner| gone_seqs.contains(&owner)),
            }
    });
    let taken: Vec<AttachmentId> = taken.map(|one| one.id.clone()).collect();

    // Who waited to answer what stays is put in line again, without what went.
    let sql = "SELECT agent_id, asker FROM turns
        WHERE conversation_id = ?1 AND state IN ('queued', 'running', 'waiting', 'limit', 'paused')";
    let waiting: Vec<(AgentId, String)> = connection
        .prepare_cached(sql)?
        .query_map([conversation], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut running = start_over(connection, conversation, seq)?;
    drop_waiting(connection, conversation)?;

    let next = next_said(connection, conversation, seq, &gone_seqs)?;
    running.extend(forget_what_was_made(
        connection,
        conversation,
        &going,
        seq,
        next,
    )?);
    let files = delete_files(connection, conversation, &taken)?;
    delete_messages(connection, conversation, &going, &hidden)?;
    // One that waited for a request that went has nothing to wait for.
    let sql = "UPDATE turns SET state = 'stopped' WHERE conversation_id = ?1 AND state = 'waiting'
        AND NOT EXISTS (SELECT 1 FROM approvals WHERE turn = turns.id AND answer IS NULL)";
    connection.execute(sql, [conversation])?;
    board::settle(connection, at)?;
    if !whole {
        // The words stay; what they were before held the file too.
        let sql = "DELETE FROM versions WHERE root =
            (SELECT root FROM versions WHERE message = ?1)";
        connection.execute(sql, [seq])?;
    }

    let sql = "SELECT EXISTS (SELECT 1 FROM messages WHERE conversation_id = ?1)";
    if !connection.query_row(sql, [conversation], |row| row.get::<_, bool>(0))? {
        let emptied = conversations::remove(connection, conversation, at)?;
        return Ok(Erased {
            running,
            files,
            emptied,
        });
    }
    if next.is_some() {
        for (agent_id, asker) in &waiting {
            enqueue(connection, conversation, agent_id, asker)?;
        }
    }
    conversations::retitle(connection, conversation, seq)?;
    Ok(Erased {
        running,
        files,
        emptied: None,
    })
}

/// Where the message is, when `person` wrote it or owns its conversation.
fn allowed(
    connection: &Connection,
    conversation: &ConversationId,
    message_id: &MessageId,
    person: &PersonId,
) -> Result<i64, StoreError> {
    if is_removed(connection, conversation)? {
        return Err(StoreError::Removed);
    }
    let sql = "SELECT m.seq, ifnull(c.owner, 'owner') = ?3
            OR ifnull(m.person_id, 'owner') = ?3 AND m.routine IS NULL AND m.automation IS NULL
                AND m.app IS NULL
        FROM messages m JOIN conversations c ON c.id = m.conversation_id
        WHERE m.conversation_id = ?1 AND m.id = ?2 AND m.agent_id IS NULL";
    let found: Option<(i64, bool)> = connection
        .prepare_cached(sql)?
        .query_row(params![conversation, message_id, person], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .optional()?;
    match found {
        Some((seq, true)) => Ok(seq),
        Some(_) => Err(StoreError::Refused(
            "only who wrote a message, or owns the conversation, may delete it".to_owned(),
        )),
        None => Err(StoreError::NotFound("message")),
    }
}

/// What was answered to the message at `seq`: what bots wrote until a person spoke again, and
/// whatever is still being written.
fn answers(
    connection: &Connection,
    conversation: &ConversationId,
    seq: i64,
) -> rusqlite::Result<Vec<Going>> {
    let sql = "SELECT seq, id, agent_id IS NULL, seq IN (SELECT answer FROM turns
            WHERE conversation_id = ?1 AND state = 'running' AND answer IS NOT NULL)
        FROM messages WHERE conversation_id = ?1 AND seq <> ?2
            AND (seq > ?2 OR seq IN (SELECT answer FROM turns
                WHERE conversation_id = ?1 AND state = 'running' AND answer IS NOT NULL))
        ORDER BY seq";
    let mut query = connection.prepare_cached(sql)?;
    let mut rows = query.query(params![conversation, seq])?;
    let mut answers = Vec::new();
    let (mut answered, mut over) = (false, false);
    while let Some(row) = rows.next()? {
        let (at, id, said, writing): (i64, MessageId, bool, bool) =
            (row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?);
        if said {
            over |= answered;
        } else {
            answered = true;
            if writing || !over {
                answers.push(Going {
                    seq: at,
                    id,
                    said: false,
                });
            }
        }
    }
    Ok(answers)
}

/// The first message of each version of the one at `seq`, with the conversation that holds it.
fn siblings(connection: &Connection, seq: i64) -> rusqlite::Result<Vec<(i64, ConversationId)>> {
    let sql = "SELECT o.message, m.conversation_id FROM versions v
        JOIN versions o ON o.root = v.root AND o.message <> v.message
        JOIN messages m ON m.seq = o.message WHERE v.message = ?1";
    connection
        .prepare_cached(sql)?
        .query_map([seq], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect()
}

fn messages_of(
    connection: &Connection,
    conversation: &ConversationId,
) -> rusqlite::Result<Vec<Going>> {
    let sql = "SELECT seq, id, agent_id IS NULL FROM messages WHERE conversation_id = ?1";
    connection
        .prepare_cached(sql)?
        .query_map([conversation], |row| {
            Ok(Going {
                seq: row.get(0)?,
                id: row.get(1)?,
                said: row.get(2)?,
            })
        })?
        .collect()
}

/// The files of a conversation, each with the message of a person that brought it, whatever
/// version that is of.
fn files(connection: &Connection, conversation: &ConversationId) -> rusqlite::Result<Vec<File>> {
    let sql = "SELECT a.id, ifnull(
            (SELECT seq FROM messages WHERE id = a.said_in),
            (SELECT m.seq FROM messages m JOIN conversations c ON c.id = m.conversation_id
                WHERE (c.id = ?1 OR c.shadow_of = ?1) AND m.agent_id IS NULL
                    AND m.routine IS NULL AND m.at >= a.at
                ORDER BY m.at, m.seq LIMIT 1)),
            a.made ->> 'message'
        FROM attachments a WHERE a.conversation_id = ?1 AND NOT a.taken AND a.recorded IS NULL";
    connection
        .prepare_cached(sql)?
        .query_map([conversation], |row| {
            Ok(File {
                id: row.get(0)?,
                owner: row.get(1)?,
                made_in: row.get(2)?,
            })
        })?
        .collect()
}

/// When the next message of a person that stays was written, if there is one.
fn next_said(
    connection: &Connection,
    conversation: &ConversationId,
    seq: i64,
    going: &HashSet<i64>,
) -> rusqlite::Result<Option<i64>> {
    let sql = "SELECT seq, at FROM messages
        WHERE conversation_id = ?1 AND seq > ?2 AND agent_id IS NULL ORDER BY seq";
    let mut query = connection.prepare_cached(sql)?;
    let mut rows = query.query(params![conversation, seq])?;
    while let Some(row) = rows.next()? {
        if !going.contains(&row.get(0)?) {
            return Ok(Some(row.get(1)?));
        }
    }
    Ok(None)
}

/// What was made from the messages going, to be made again when next needed or to say that they
/// are gone. Returns the answers of side subjects to be stopped.
fn forget_what_was_made(
    connection: &Connection,
    conversation: &ConversationId,
    going: &[Going],
    seq: i64,
    until: Option<i64>,
) -> Result<Vec<TurnId>, StoreError> {
    let seqs = json_of(going.iter().map(|one| one.seq));
    let ids = json_of(going.iter().map(|one| &one.id));
    let began: i64 =
        connection.query_row("SELECT at FROM messages WHERE seq = ?1", [seq], |row| {
            row.get(0)
        })?;
    let until = until.unwrap_or(i64::MAX);
    for sql in [
        // What quoted it says it was taken away.
        "UPDATE quotes SET piece = '' WHERE quoted IN (SELECT value FROM json_each(?1))",
        "UPDATE conversations SET offered = NULL, offer_open = 0
            WHERE offered IN (SELECT value FROM json_each(?1))",
        "DELETE FROM lessons WHERE first IN (SELECT value FROM json_each(?1))
            OR second IN (SELECT value FROM json_each(?1))",
    ] {
        connection.execute(sql, [&ids])?;
    }
    for sql in [
        "DELETE FROM handoffs WHERE message IN (SELECT value FROM json_each(?1))
            OR turn IN (SELECT id FROM turns WHERE answer IN (SELECT value FROM json_each(?1)))",
        "UPDATE turns SET failure_message = NULL, wake = NULL
            WHERE answer IN (SELECT value FROM json_each(?1))",
        "DELETE FROM adjustments WHERE message IN (SELECT value FROM json_each(?1))",
        "DELETE FROM trips WHERE after IN (SELECT value FROM json_each(?1))",
    ] {
        connection.execute(sql, [&seqs])?;
    }
    // A summary of a call or of a meeting that went over what goes.
    let sql = "UPDATE calls SET summary = NULL, arranged = '[]' WHERE conversation_id = ?1
        AND (SELECT min(seq) FROM messages WHERE id IN (calls.first_message, calls.last_message))
            <= (SELECT max(value) FROM json_each(?2))
        AND (SELECT max(seq) FROM messages WHERE id IN (calls.first_message, calls.last_message))
            >= (SELECT min(value) FROM json_each(?2))";
    connection.execute(sql, params![conversation, seqs])?;
    let over = "conversation_id = ?1 AND first_message <= (SELECT max(value) FROM json_each(?2))
        AND last_message >= (SELECT min(value) FROM json_each(?2))";
    for sql in [
        format!(
            "DELETE FROM meeting_points WHERE meeting_id IN (SELECT id FROM meetings WHERE {over})"
        ),
        format!("UPDATE meetings SET noted = NULL WHERE {over}"),
    ] {
        connection.execute(&sql, params![conversation, seqs])?;
    }
    for sql in [
        "DELETE FROM memory_proposals WHERE conversation_id = ?1 AND at >= ?2 AND at < ?3",
        "UPDATE memory_notes SET source_taken = 1
            WHERE conversation_id = ?1 AND at >= ?2 AND at < ?3",
        "UPDATE memory_pages SET source_taken = 1
            WHERE conversation_id = ?1 AND changed_at >= ?2 AND changed_at < ?3",
        "DELETE FROM pages
            WHERE conversation_id = ?1 AND NOT kept AND changed_at >= ?2 AND changed_at < ?3",
    ] {
        connection.execute(sql, params![conversation, began, until])?;
    }
    // What a side subject brought here, and what one that left after it carried along.
    let sql = "DELETE FROM trips WHERE child = ?1 AND kind = 'back' AND EXISTS (
        SELECT 1 FROM messages m WHERE m.seq IN (SELECT value FROM json_each(?2))
            AND m.text <> '' AND substr(m.text, 1, length(trips.text)) = trips.text)";
    connection.execute(sql, params![conversation, seqs])?;
    let sql = "UPDATE conversations SET carried = NULL
        WHERE came_from = ?1 AND carried IS NOT NULL AND updated_at >= ?2 RETURNING id";
    let carried: Vec<ConversationId> = connection
        .prepare_cached(sql)?
        .query_map(params![conversation, began], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut running = Vec::new();
    for child in carried {
        running.extend(start_over(connection, &child, 0)?);
    }
    Ok(running)
}

/// Forgets the files that go. One that something else still uses is only let go of by the
/// conversation. Returns the ones whose bytes are to be deleted.
fn delete_files(
    connection: &Connection,
    conversation: &ConversationId,
    files: &[AttachmentId],
) -> rusqlite::Result<Vec<Attachment>> {
    let mut deleted = Vec::new();
    for file in files {
        let sql = "SELECT EXISTS (SELECT 1 FROM shelf_places WHERE file_id = ?1)
            OR EXISTS (SELECT 1 FROM common_files WHERE file_id = ?1)
            OR EXISTS (SELECT 1 FROM pages WHERE instr(blocks, ?1) > 0
                AND (kept OR conversation_id IS NOT ?2))";
        let used: bool = connection
            .prepare_cached(sql)?
            .query_row(params![file, conversation], |row| row.get(0))?;
        if used {
            let sql = "UPDATE attachments SET taken = 1, made = NULL, said_in = NULL,
                    heard = NULL WHERE id = ?1";
            connection.prepare_cached(sql)?.execute([file])?;
        } else {
            deleted.extend(attachments::delete(connection, conversation, file)?);
        }
    }
    if !files.is_empty() {
        attachments::recount(connection, conversation)?;
    }
    Ok(deleted)
}

/// Deletes the messages, with all that hangs on each, and the conversations that held versions.
fn delete_messages(
    connection: &Connection,
    conversation: &ConversationId,
    going: &[Going],
    hidden: &HashSet<ConversationId>,
) -> rusqlite::Result<()> {
    let seqs = json_of(going.iter().map(|one| one.seq));
    let sql = "DELETE FROM messages WHERE seq IN (SELECT value FROM json_each(?1))";
    connection.execute(sql, [&seqs])?;
    for holder in hidden {
        for sql in [
            // What was said after it in that version moves nowhere: it went above.
            "DELETE FROM trips WHERE parent = ?1",
            "DELETE FROM conversations WHERE id = ?1 AND shadow_of IS NOT NULL",
        ] {
            connection.execute(sql, [holder])?;
        }
    }
    // Cut from where the next one reads it.
    let sql = "UPDATE learning_marks SET seq = min(seq,
            ifnull((SELECT max(seq) FROM messages WHERE conversation_id = ?1), 0))
        WHERE conversation_id = ?1";
    connection.execute(sql, [conversation])?;
    Ok(())
}

fn json_of<T: serde::Serialize>(values: impl Iterator<Item = T>) -> String {
    let values: Vec<T> = values.collect();
    // Numbers and ids always become JSON.
    serde_json::to_string(&values).unwrap_or_default()
}
