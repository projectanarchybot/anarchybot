//! Mending the last message a person wrote, and going back to how the conversation was before.
//!
//! What is not on the screen is held by a conversation of its own, already removed: no list,
//! search nor bot reads it.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    AgentId, ConversationId, MessageId, NewMessage, PersonId, Quote, Sent, Store, StoreError,
    TurnId,
    conversations::{self, is_removed, listed},
    transcripts,
    unkept::is_unkept,
};

/// What of the other versions is told to have been done: more than this adds nothing.
const MOST_DONE: u32 = 20;

/// What a mend changed beyond the database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mended {
    /// The answers that were being written, which only the engine can stop.
    pub running: Vec<TurnId>,
    /// The agents the new words brought into the conversation.
    pub joined: Vec<AgentId>,
}

impl Store {
    /// The message as it is, for who wrote it and may still mend it.
    ///
    /// # Errors
    ///
    /// Fails when it is not theirs, is not the last one anyone wrote, or a request still waits.
    pub async fn to_mend(
        &self,
        conversation_id: ConversationId,
        message_id: MessageId,
        person: PersonId,
    ) -> Result<NewMessage, StoreError> {
        self.read(move |connection| {
            let (seq, message) = own(connection, &conversation_id, &message_id, &person)?;
            last_and_free(connection, &conversation_id, seq)?;
            Ok(message)
        })
        .await
    }

    /// Puts `message` where the message `of` was, with what was answered after it kept behind it,
    /// and puts who answers in the queue.
    ///
    /// # Errors
    ///
    /// As [`Store::to_mend`].
    pub async fn mend(
        &self,
        conversation_id: ConversationId,
        of: MessageId,
        message: NewMessage,
        answering: Vec<AgentId>,
    ) -> Result<Mended, StoreError> {
        let change = move |connection: &Connection| {
            let person = conversations::sender(&message);
            let (seq, old) = own(connection, &conversation_id, &of, &person)?;
            last_and_free(connection, &conversation_id, seq)?;
            let root: i64 = connection.query_row(
                "SELECT ifnull((SELECT root FROM versions WHERE message = ?1), ?1)",
                [seq],
                |row| row.get(0),
            )?;
            let running = start_over(connection, &conversation_id, seq)?;
            drop_waiting(connection, &conversation_id)?;
            connection.execute(
                "DELETE FROM memory_proposals WHERE conversation_id = ?1 AND at >= ?2",
                params![conversation_id, old.at],
            )?;
            let hidden = hide_from(connection, &conversation_id, seq, message.at)?;
            let version = "INSERT INTO versions (message, root) VALUES (?1, ?2)
                ON CONFLICT DO NOTHING";
            connection.execute(version, params![seq, root])?;
            let Sent::New { joined } = conversations::receive(
                connection,
                &conversation_id,
                &message,
                &answering,
                conversations::author(&message),
            )?
            else {
                return Err(StoreError::Taken);
            };
            let sql = "INSERT INTO versions (message, root)
                SELECT seq, ?2 FROM messages WHERE id = ?1";
            connection.execute(sql, params![message.id, root])?;
            // What was said by voice in it stays with it.
            let sql = "UPDATE attachments SET said_in = ?2 WHERE conversation_id = ?3
                AND said_in = (SELECT id FROM messages WHERE seq = ?1 AND conversation_id = ?4)";
            connection.execute(sql, params![seq, message.id, conversation_id, hidden])?;
            conversations::retitle(connection, &conversation_id, seq)?;
            Ok(Mended { running, joined })
        };
        self.writer.write(change).await
    }

    /// Shows another version of a mended message, the one `version` counted from 1, with what was
    /// answered to it.
    ///
    /// # Errors
    ///
    /// Fails when the message is not theirs, something was said after it, an answer is being
    /// written or a request waits.
    pub async fn show_version(
        &self,
        conversation_id: ConversationId,
        message_id: MessageId,
        version: u32,
        person: PersonId,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let (seq, _) = own(connection, &conversation_id, &message_id, &person)?;
            last_and_free(connection, &conversation_id, seq)?;
            let sql = "SELECT EXISTS (SELECT 1 FROM turns
                WHERE conversation_id = ?1 AND state IN ('queued', 'running'))";
            if connection.query_row(sql, [&conversation_id], |row| row.get(0))? {
                return Err(refused("wait for the answer to end"));
            }
            let sql = "SELECT v.root, o.message, m.conversation_id, m.id FROM versions v
                JOIN versions o ON o.root = v.root JOIN messages m ON m.seq = o.message
                WHERE v.message = ?1 ORDER BY o.message LIMIT 1 OFFSET ?2";
            let found: Option<(i64, i64, ConversationId, MessageId)> = connection
                .query_row(sql, params![seq, version.saturating_sub(1)], |row| {
                    Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
                })
                .optional()?;
            let Some((root, other, hidden, shown)) = found else {
                return Err(StoreError::NotFound("version"));
            };
            if other == seq {
                return Ok(());
            }
            start_over(connection, &conversation_id, root)?;
            drop_waiting(connection, &conversation_id)?;
            hide_from(connection, &conversation_id, seq, at)?;
            move_messages(connection, &hidden, &conversation_id, 0)?;
            connection.execute("DELETE FROM conversations WHERE id = ?1", [&hidden])?;
            let sql = "UPDATE attachments SET said_in = ?2
                WHERE conversation_id = ?1 AND said_in IN (SELECT m.id FROM versions v
                    JOIN messages m ON m.seq = v.message WHERE v.root = ?3)";
            connection.execute(sql, params![conversation_id, shown, root])?;
            conversations::retitle(connection, &conversation_id, root)?;
            Ok(())
        };
        self.writer.write(change).await
    }
}

/// A message `person` wrote themselves, with where it is.
fn own(
    connection: &Connection,
    conversation_id: &ConversationId,
    message_id: &MessageId,
    person: &PersonId,
) -> Result<(i64, NewMessage), StoreError> {
    if is_removed(connection, conversation_id)? {
        return Err(StoreError::Removed);
    }
    if is_unkept(connection, conversation_id)? {
        return Err(refused(
            "this conversation keeps nothing, not even what was before",
        ));
    }
    let sql = "SELECT seq, at, text, ifnull(uses, '[]'), person_id FROM messages
        WHERE conversation_id = ?1 AND id = ?2 AND agent_id IS NULL AND routine IS NULL
            AND automation IS NULL AND app IS NULL AND form IS NULL AND origin IS NULL
            AND ifnull(person_id, 'owner') = ?3";
    let found = connection
        .prepare_cached(sql)?
        .query_row(params![conversation_id, message_id, person], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                NewMessage {
                    id: message_id.clone(),
                    at: row.get(1)?,
                    text: row.get(2)?,
                    answered: None,
                    by: row.get(4)?,
                    quotes: Vec::new(),
                    uses: listed(row, 3)?,
                },
            ))
        })
        .optional()?;
    let Some((seq, mut message)) = found else {
        return Err(refused("only who wrote a message may change it"));
    };
    let sql = "SELECT quoted, piece FROM quotes WHERE message = ?1 ORDER BY place";
    message.quotes = connection
        .prepare_cached(sql)?
        .query_map([seq], |row| {
            Ok(Quote {
                message_id: row.get(0)?,
                piece: row.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok((seq, message))
}

/// Nothing was said after `seq`, nothing waits for an answer of the person, and no flow or
/// meeting is going on.
fn last_and_free(
    connection: &Connection,
    conversation_id: &ConversationId,
    seq: i64,
) -> Result<(), StoreError> {
    let sql = "SELECT EXISTS (SELECT 1 FROM messages
        WHERE conversation_id = ?1 AND seq > ?2 AND agent_id IS NULL)";
    if connection.query_row(sql, params![conversation_id, seq], |row| row.get(0))? {
        return Err(refused("only the last message can be changed"));
    }
    let sql = "SELECT EXISTS (SELECT 1 FROM approvals a JOIN messages m ON m.seq = a.message
        WHERE m.conversation_id = ?1 AND m.seq >= ?2 AND a.answer IS NULL)";
    if connection.query_row(sql, params![conversation_id, seq], |row| row.get(0))? {
        return Err(refused("answer or take back the request that waits first"));
    }
    under_way(connection, conversation_id)
}

/// A flow or a meeting writes in order, which changing what is above would break.
pub(crate) fn under_way(
    connection: &Connection,
    conversation_id: &ConversationId,
) -> Result<(), StoreError> {
    let sql = "SELECT EXISTS (SELECT 1 FROM flow_runs
            WHERE conversation_id = ?1 AND state = 'running')
        OR EXISTS (SELECT 1 FROM meetings WHERE conversation_id = ?1 AND state = 'going')";
    if connection.query_row(sql, [conversation_id], |row| row.get(0))? {
        return Err(refused(
            "wait for the flow or the meeting of this conversation to end",
        ));
    }
    Ok(())
}

fn refused(why: &str) -> StoreError {
    StoreError::Refused(why.to_owned())
}

/// Lets go of what the bots remember of anything from `seq` on, and of what was still to be done
/// about it. Returns the answers being written, which are to be stopped.
pub(crate) fn start_over(
    connection: &Connection,
    conversation_id: &ConversationId,
    seq: i64,
) -> rusqlite::Result<Vec<TurnId>> {
    let sql = "SELECT agent_id FROM turns
            WHERE conversation_id = ?1 AND (seen >= ?2 OR answer >= ?2 OR state = 'running')
        UNION SELECT agent_id FROM sessions
            WHERE conversation_id = ?1 AND (seen >= ?2 OR summary_upto >= ?2 OR recap_upto >= ?2)
        UNION SELECT agent_id FROM messages
            WHERE conversation_id = ?1 AND seq >= ?2 AND agent_id IS NOT NULL
        UNION SELECT read_by FROM messages
            WHERE conversation_id = ?1 AND seq >= ?2 AND read_by IS NOT NULL";
    let heard: Vec<AgentId> = connection
        .prepare_cached(sql)?
        .query_map(params![conversation_id, seq], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    // What a person wrote over a summary that covered it may hold it too.
    let sql = "DELETE FROM corrected_summaries WHERE conversation_id = ?1 AND upto >= ?2";
    connection
        .prepare_cached(sql)?
        .execute(params![conversation_id, seq])?;
    for agent_id in &heard {
        // A summary of only what came before still holds.
        let sql = "UPDATE sessions SET session = '', seen = 0, rules = NULL, memory = NULL,
                heard_rules = NULL, heard_memory = NULL, quiet_at = NULL, asked_summary = 0,
                summary = CASE WHEN summary_upto < ?3 THEN summary END,
                recap = CASE WHEN recap_upto < ?3 THEN recap END
            WHERE conversation_id = ?1 AND agent_id = ?2";
        connection
            .prepare_cached(sql)?
            .execute(params![conversation_id, agent_id, seq])?;
        for sql in [
            "DELETE FROM sessions WHERE conversation_id = ?1 AND agent_id = ?2
                AND summary IS NULL AND recap IS NULL",
            "DELETE FROM kept_results WHERE conversation_id = ?1 AND agent_id = ?2",
        ] {
            connection
                .prepare_cached(sql)?
                .execute(params![conversation_id, agent_id])?;
        }
        transcripts::gone(connection, conversation_id, Some(agent_id))?;
    }
    let sql = "SELECT id FROM turns WHERE conversation_id = ?1 AND state = 'running'";
    let running = connection
        .prepare_cached(sql)?
        .query_map([conversation_id], |row| row.get(0).map(TurnId))?
        .collect::<rusqlite::Result<_>>()?;
    let sql = "UPDATE turns SET forgot = 1 WHERE conversation_id = ?1 AND state = 'running'";
    connection.prepare_cached(sql)?.execute([conversation_id])?;
    for sql in [
        "DELETE FROM handoffs WHERE delivered = 0 AND turn IN (SELECT id FROM turns
            WHERE conversation_id = ?1 AND (seen >= ?2 OR state IN ('running', 'queued')))",
        "DELETE FROM steers WHERE message IN (SELECT seq FROM messages
            WHERE conversation_id = ?1 AND seq >= ?2)",
        // What was answered about it is not told to who begins again.
        "UPDATE approvals SET told = 1, used = CASE WHEN answer = 'always' THEN used ELSE 1 END
            WHERE message IN (SELECT seq FROM messages WHERE conversation_id = ?1 AND seq >= ?2)",
        "DELETE FROM lessons WHERE first IN (SELECT id FROM messages
                WHERE conversation_id = ?1 AND seq >= ?2)
            OR second IN (SELECT id FROM messages WHERE conversation_id = ?1 AND seq >= ?2)",
        // Read again from there, to learn from what stands.
        "UPDATE learning_marks SET seq = min(seq, ?2 - 1) WHERE conversation_id = ?1",
    ] {
        connection
            .prepare_cached(sql)?
            .execute(params![conversation_id, seq])?;
    }
    Ok(running)
}

/// Ends what waits to answer: it would answer words that are no longer there.
pub(crate) fn drop_waiting(
    connection: &Connection,
    conversation_id: &ConversationId,
) -> rusqlite::Result<()> {
    let sql = "DELETE FROM turns
        WHERE conversation_id = ?1 AND state IN ('queued', 'limit', 'paused')";
    connection.prepare_cached(sql)?.execute([conversation_id])?;
    Ok(())
}

/// Moves what was said from `seq` on to a conversation of its own that nothing reads.
fn hide_from(
    connection: &Connection,
    conversation_id: &ConversationId,
    seq: i64,
    at: i64,
) -> rusqlite::Result<ConversationId> {
    let hidden = ConversationId::random();
    let sql = "INSERT INTO conversations
            (id, project_id, title, updated_at, removed_at, owner, shadow_of)
        SELECT ?2, project_id, '', updated_at, ?3, owner, id FROM conversations WHERE id = ?1";
    connection.execute(sql, params![conversation_id, hidden, at])?;
    move_messages(connection, conversation_id, &hidden, seq)?;
    Ok(hidden)
}

/// The messages of `from` since `seq`, and what hangs on their place, go to `to`.
fn move_messages(
    connection: &Connection,
    from: &ConversationId,
    to: &ConversationId,
    seq: i64,
) -> rusqlite::Result<()> {
    for sql in [
        "UPDATE pins SET conversation_id = ?2 WHERE conversation_id = ?1 AND message >= ?3",
        "UPDATE trips SET parent = ?2 WHERE parent = ?1 AND after >= ?3",
        "UPDATE flow_runs SET conversation_id = ?2 WHERE conversation_id = ?1 AND request >= ?3",
        "UPDATE messages SET conversation_id = ?2 WHERE conversation_id = ?1 AND seq >= ?3",
    ] {
        connection
            .prepare_cached(sql)?
            .execute(params![from, to, seq])?;
    }
    Ok(())
}

/// What had already been done when the message was answered in its other versions: it was not
/// undone, and is not to be done twice.
pub(crate) fn done_before(
    connection: &Connection,
    seq: i64,
    text: &mut String,
) -> rusqlite::Result<()> {
    let sql = "SELECT s.kind, s.target FROM versions v
        JOIN versions o ON o.root = v.root AND o.message <> v.message
        JOIN messages h ON h.seq = o.message
        JOIN messages m ON m.conversation_id = h.conversation_id AND m.seq > h.seq
            AND m.agent_id IS NOT NULL
        JOIN steps s ON s.message = m.seq
        WHERE v.message = ?1 AND s.status = 'done' AND s.kind IN ('edit', 'command', 'tool',
            'press', 'fill', 'handover', 'adjust', 'signIn', 'pay', 'details', 'confirm')
        ORDER BY s.rowid LIMIT ?2";
    let done = connection
        .prepare_cached(sql)?
        .query_map(params![seq, MOST_DONE], |row| {
            let (kind, target): (String, String) = (row.get(0)?, row.get(1)?);
            Ok(format!("{kind} `{target}`"))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if !done.is_empty() {
        text.push_str(&format!(
            "\n\n[The person changed this message. Before the change you had already done these, \
             and they were not undone: {}. Do not do them again unless asked anew.]",
            done.join("; ")
        ));
    }
    Ok(())
}
