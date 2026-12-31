//! What the person says to an agent in the middle of its answer.
//!
//! The message waits for the running turn to take it in. A turn that ends before that leaves it
//! as any other message, waiting its turn, so it is never lost and never answered twice.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    AgentId, ConversationId, Line, MessageId, NewMessage, Sent, Store, StoreError, TurnId,
    conversations::{author, receive},
    conversing,
    turns::{ATTEMPTS, close_answer, enqueue},
};

impl Store {
    /// Adds a message said to an agent. While it answers, its turn gets the message, returned so
    /// that it can be told; otherwise the agent is queued, like the others in `also`.
    ///
    /// # Errors
    ///
    /// Fails when the conversation or an agent does not exist.
    pub async fn steer(
        &self,
        conversation_id: ConversationId,
        message: NewMessage,
        agent_id: AgentId,
        also: Vec<AgentId>,
    ) -> Result<(Sent, Option<TurnId>), StoreError> {
        let change = move |connection: &Connection| {
            // One that told something apart says no more, so what comes waits for another.
            let sql = "SELECT id FROM turns INDEXED BY turns_running
                WHERE conversation_id = ?1 AND agent_id = ?2 AND state = 'running' AND aside < 2
                    AND NOT EXISTS (SELECT 1 FROM apart_answers WHERE turn = turns.id)";
            let running: Option<i64> = connection
                .prepare_cached(sql)?
                .query_row(params![conversation_id, agent_id], |row| row.get(0))
                .optional()?;
            let mut answering = also.clone();
            if running.is_none() {
                answering.push(agent_id.clone());
            }
            let sent = receive(
                connection,
                &conversation_id,
                &message,
                &answering,
                author(&message),
            )?;
            let Some(turn) = running.filter(|_| sent != Sent::Repeated) else {
                return Ok((sent, None));
            };
            let sql = "INSERT INTO steers (message, turn)
                SELECT seq, ?2 FROM messages WHERE id = ?1";
            connection
                .prepare_cached(sql)?
                .execute(params![message.id, turn])?;
            Ok((sent, Some(TurnId(turn))))
        };
        self.writer.write(change).await
    }

    /// What a running turn still has to be told, oldest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn take_steers(&self, turn: TurnId) -> Result<Vec<(MessageId, Line)>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT m.id, nullif(p.name, ''), m.text, m.seq
                FROM steers s JOIN messages m ON m.seq = s.message
                    LEFT JOIN people p ON p.id = ifnull(m.person_id, 'owner')
                        AND EXISTS (SELECT 1 FROM people WHERE role <> 'owner')
                WHERE s.turn = ?1 AND NOT s.handed ORDER BY s.message";
            let waiting = connection
                .prepare_cached(sql)?
                .query_map([turn.0], |row| {
                    let mut line = Line {
                        author: row.get(1)?,
                        by_person: true,
                        text: row.get(2)?,
                    };
                    conversing::with_asides(connection, row.get(3)?, &mut line.text)?;
                    Ok((row.get(0)?, line))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            let sql = "UPDATE steers SET handed = 1 WHERE turn = ?1";
            connection.prepare_cached(sql)?.execute([turn.0])?;
            Ok(waiting)
        };
        self.writer.write(change).await
    }

    /// The tool of a running turn took a message in.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn steer_read(&self, turn: TurnId, message_id: MessageId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE steers SET read = 1
                WHERE turn = ?1 AND message = (SELECT seq FROM messages WHERE id = ?2)";
            connection
                .prepare_cached(sql)?
                .execute(params![turn.0, message_id])?;
            let sql = "UPDATE messages SET read_by = (SELECT agent_id FROM turns WHERE id = ?1)
                WHERE id = ?2";
            connection
                .prepare_cached(sql)?
                .execute(params![turn.0, message_id])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Ends the message a turn was writing and begins another, so that what the agent says after
    /// reading comes below what it was told.
    ///
    /// # Errors
    ///
    /// Fails when the turn is not running.
    pub async fn split_answer(
        &self,
        turn: TurnId,
        next: MessageId,
        at: i64,
        text: String,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT answer FROM turns WHERE id = ?1 AND state = 'running'";
            let answer = connection
                .prepare_cached(sql)?
                .query_row([turn.0], |row| row.get::<_, Option<i64>>(0))
                .optional()?
                // Deleted with its conversation while it was being written.
                .flatten()
                .ok_or(StoreError::NotFound("running turn"))?;
            close_answer(connection, Some(answer), &text)?;
            let sql = "INSERT INTO messages (id, conversation_id, agent_id, at, text)
                SELECT ?2, conversation_id, agent_id, ?3, '' FROM turns WHERE id = ?1";
            connection
                .prepare_cached(sql)?
                .execute(params![turn.0, next, at])?;
            // What was already said does not run again after a restart.
            let sql = "UPDATE turns SET answer = ?2, attempts = ?3 WHERE id = ?1";
            connection.prepare_cached(sql)?.execute(params![
                turn.0,
                connection.last_insert_rowid(),
                ATTEMPTS
            ])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Who was asked last among those still in a conversation.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn last_asked(
        &self,
        conversation_id: ConversationId,
    ) -> Result<Option<AgentId>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT t.agent_id FROM turns t
                JOIN participants p USING (conversation_id, agent_id)
                WHERE t.conversation_id = ?1 AND t.asked = 0 ORDER BY t.id DESC LIMIT 1";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([&conversation_id], |row| row.get(0))
                .optional()?)
        })
        .await
    }

    /// Asks another agent what the server had given to one of its choice. Returns that one, which
    /// is to be stopped; absent when there was no choice to change.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn reassign(
        &self,
        conversation_id: ConversationId,
        message_id: MessageId,
        agent_id: AgentId,
    ) -> Result<Option<AgentId>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT answered_by FROM messages
                WHERE id = ?1 AND conversation_id = ?2 AND answered_by IS NOT ?3
                    AND EXISTS (SELECT 1 FROM participants
                        WHERE conversation_id = ?2 AND agent_id = ?3)";
            let chosen: Option<Option<AgentId>> = connection
                .prepare_cached(sql)?
                .query_row(params![message_id, conversation_id, agent_id], |row| {
                    row.get(0)
                })
                .optional()?;
            let Some(chosen) = chosen.flatten() else {
                return Ok(None);
            };
            let sql = "UPDATE messages SET answered_by = NULL, answered_why = NULL WHERE id = ?1";
            connection.prepare_cached(sql)?.execute([&message_id])?;
            let sql = "SELECT ifnull(person_id, 'owner') FROM messages WHERE id = ?1";
            let asker: String = connection
                .prepare_cached(sql)?
                .query_row([&message_id], |row| row.get(0))?;
            enqueue(connection, &conversation_id, &agent_id, &asker)?;
            Ok(Some(chosen))
        };
        self.writer.write(change).await
    }
}

/// Puts in line what was said to the turns `filter` picks and not read, each acting for who said
/// it, and for none when it was more than one person.
fn unread_waits(filter: &str) -> String {
    format!(
        "INSERT INTO turns (conversation_id, agent_id, state, asker)
        SELECT t.conversation_id, t.agent_id, 'queued',
            iif(count(DISTINCT ifnull(m.person_id, 'owner')) = 1,
                max(ifnull(m.person_id, 'owner')), '')
        FROM steers s JOIN turns t ON t.id = s.turn JOIN messages m ON m.seq = s.message
        JOIN participants p USING (conversation_id, agent_id)
        WHERE NOT s.read AND NOT p.stopped AND {filter}
        GROUP BY t.conversation_id, t.agent_id
        ON CONFLICT DO UPDATE SET asker = iif(asker = excluded.asker, asker, '')"
    )
}

/// What a turn that is ending leaves of what it was told: unread messages wait their turn, unless
/// the person stopped the agent, and read ones are in the session when it was kept.
pub(crate) fn settle(
    connection: &Connection,
    turn: TurnId,
    stopped: bool,
    session_kept: bool,
) -> rusqlite::Result<()> {
    if !stopped {
        connection
            .prepare_cached(&unread_waits("t.id = ?1"))?
            .execute([turn.0])?;
    }
    if session_kept {
        let sql = "UPDATE messages SET heard = 1
            WHERE seq IN (SELECT message FROM steers WHERE turn = ?1 AND read)";
        connection.prepare_cached(sql)?.execute([turn.0])?;
    }
    let sql = "DELETE FROM steers WHERE turn = ?1";
    connection.prepare_cached(sql)?.execute([turn.0])?;
    Ok(())
}

/// [`settle`] for every turn a server that went down left behind.
pub(crate) fn settle_all(connection: &Connection) -> rusqlite::Result<()> {
    connection.execute(&unread_waits("true"), [])?;
    connection.execute("DELETE FROM steers", [])?;
    Ok(())
}
