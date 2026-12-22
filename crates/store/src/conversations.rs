use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    AgentId, Attachment, Chosen, Conversation, ConversationId, ConversationSummary, Message,
    MessageId, NewMessage, Page, ProjectId, Store, StoreError, Why, approvals, attachments, steps,
    turns::enqueue,
};

/// How much of the last message a summary carries.
const PREVIEW_CHARS: u32 = 160;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sent {
    New {
        /// The agents this message brought into the conversation.
        joined: Vec<AgentId>,
    },
    /// The same message had already arrived, before the connection fell for example.
    Repeated,
}

impl Store {
    /// Creates a conversation with its first message, and puts who answers in the queue.
    ///
    /// Returns `false` when the conversation or the message already existed, and then changes
    /// nothing.
    ///
    /// # Errors
    ///
    /// Fails when the project or an agent does not exist.
    pub async fn create_conversation(
        &self,
        conversation: Conversation,
        message: NewMessage,
        answering: Vec<AgentId>,
    ) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let Conversation {
                id,
                project_id,
                title,
                agent_ids,
            } = conversation;
            // The message may have arrived in another one, which would leave this one empty.
            let sql = "SELECT EXISTS (SELECT 1 FROM messages WHERE id = ?1)";
            if connection.query_row(sql, [&message.id], |row| row.get(0))? {
                return Ok(false);
            }
            let sql = "INSERT INTO conversations (id, project_id, title, updated_at)
                VALUES (?1, ?2, ?3, ?4) ON CONFLICT (id) DO NOTHING";
            if connection.execute(sql, params![id, project_id, title, message.at])? == 0 {
                return Ok(false);
            }
            for agent_id in &agent_ids {
                join(connection, &id, agent_id)?;
            }
            receive(connection, &id, &message, &answering)?;
            Ok(true)
        };
        self.writer.write(change).await
    }

    /// Adds a message, and puts who answers in the queue.
    ///
    /// # Errors
    ///
    /// Fails when the conversation or an agent does not exist.
    pub async fn send(
        &self,
        conversation_id: ConversationId,
        message: NewMessage,
        answering: Vec<AgentId>,
    ) -> Result<Sent, StoreError> {
        let change = move |connection: &Connection| {
            receive(connection, &conversation_id, &message, &answering)
        };
        self.writer.write(change).await
    }

    /// The conversations of a project, the most recently used first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn conversations(
        &self,
        project_id: ProjectId,
    ) -> Result<Vec<ConversationSummary>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT c.id, c.title, c.updated_at, m.agent_id, substr(m.text, 1, ?2),
                    (SELECT count(*) FROM approvals a
                        WHERE a.answer IS NULL AND a.conversation_id = c.id)
                FROM conversations c LEFT JOIN messages m
                    ON m.seq = (SELECT seq FROM messages WHERE conversation_id = c.id
                        AND text <> '' ORDER BY seq DESC LIMIT 1)
                WHERE c.project_id = ?1 ORDER BY c.updated_at DESC, c.rowid DESC";
            let mut query = connection.prepare_cached(sql)?;
            let mut rows = query.query(params![project_id, PREVIEW_CHARS])?;
            let mut summaries = Vec::new();
            while let Some(row) = rows.next()? {
                let id = row.get(0)?;
                let author = row.get(3)?;
                summaries.push(ConversationSummary {
                    waiting: row.get(5)?,
                    latest: row.get::<_, Option<String>>(4)?.map(|text| (author, text)),
                    updated_at: row.get(2)?,
                    conversation: Conversation {
                        agent_ids: participants(connection, &id)?,
                        project_id: project_id.clone(),
                        title: row.get(1)?,
                        id,
                    },
                });
            }
            Ok(summaries)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when there is no such conversation.
    pub async fn conversation(&self, id: ConversationId) -> Result<Conversation, StoreError> {
        self.read(move |connection| conversation(connection, id))
            .await
    }

    /// A conversation and its attachments, read together: opening one waits for both.
    ///
    /// # Errors
    ///
    /// Fails when there is no such conversation.
    pub async fn conversation_with_files(
        &self,
        id: ConversationId,
    ) -> Result<(Conversation, Vec<Attachment>), StoreError> {
        self.read(move |connection| {
            let files = attachments::of(connection, &id)?;
            Ok((conversation(connection, id)?, files))
        })
        .await
    }

    /// The latest messages, or the ones right before `before`. The latest ones reach back to the
    /// answer still being written, however many came after it, with no gap to load twice. The ones
    /// before reach back to `through`, so that a message found by a search arrives in one go.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn messages(
        &self,
        conversation_id: ConversationId,
        before: Option<MessageId>,
        through: Option<MessageId>,
        limit: u32,
    ) -> Result<Page, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT m.id, m.agent_id, m.at, m.text, t.id IS NOT NULL, m.seq,
                    m.answered_by, m.answered_why, m.read_by
                FROM messages m LEFT JOIN turns t
                    ON t.conversation_id = m.conversation_id AND t.state = 'running'
                    AND t.answer = m.seq
                WHERE m.conversation_id = ?1
                    AND m.seq < ifnull((SELECT seq FROM messages WHERE id = ?2), 9223372036854775807)
                ORDER BY m.seq DESC";
            // The oldest message that has to come, however many that takes.
            let oldest = match (&before, &through) {
                (None, _) => running_answer(connection, &conversation_id)?,
                (Some(_), Some(through)) => position(connection, &conversation_id, through)?,
                (Some(_), None) => None,
            };
            let mut query = connection.prepare_cached(sql)?;
            let mut rows = query.query(params![conversation_id, before])?;
            let mut messages = Vec::new();
            let mut has_older = false;
            while let Some(row) = rows.next()? {
                let seq: i64 = row.get(5)?;
                if messages.len() >= limit as usize && oldest.is_none_or(|oldest| seq < oldest) {
                    has_older = true;
                    break;
                }
                messages.push(Message {
                    id: row.get(0)?,
                    agent_id: row.get(1)?,
                    at: row.get(2)?,
                    text: row.get(3)?,
                    open: row.get(4)?,
                    steps: steps::steps(connection, seq)?,
                    approval: approvals::latest_of(connection, seq)?,
                    answered: chosen(row.get(6)?, row.get(7)?),
                    read_by: row.get(8)?,
                });
            }
            messages.reverse();
            Ok(Page {
                messages,
                has_older,
            })
        })
        .await
    }

    /// Saves an answer that is still being written, without waiting.
    pub fn save_draft(&self, message_id: MessageId, text: String) {
        self.writer.write_later(move |connection| {
            let sql = "UPDATE messages SET text = ?2 WHERE id = ?1";
            connection
                .prepare_cached(sql)?
                .execute(params![message_id, text])?;
            Ok(())
        });
    }
}

/// Where a message is in its conversation.
fn position(
    connection: &Connection,
    conversation_id: &ConversationId,
    id: &MessageId,
) -> rusqlite::Result<Option<i64>> {
    let sql = "SELECT seq FROM messages WHERE id = ?1 AND conversation_id = ?2";
    connection
        .prepare_cached(sql)?
        .query_row(params![id, conversation_id], |row| row.get(0))
        .optional()
}

fn chosen(agent_id: Option<AgentId>, why: Option<Why>) -> Option<Chosen> {
    agent_id
        .zip(why)
        .map(|(agent_id, why)| Chosen { agent_id, why })
}

/// Where the answer being written in a conversation is, when there is one.
fn running_answer(
    connection: &Connection,
    conversation_id: &ConversationId,
) -> rusqlite::Result<Option<i64>> {
    let sql = "SELECT answer FROM turns INDEXED BY turns_running
        WHERE conversation_id = ?1 AND state = 'running'";
    connection
        .prepare_cached(sql)?
        .query_row([conversation_id], |row| row.get(0))
        .optional()
        .map(Option::flatten)
}

fn conversation(connection: &Connection, id: ConversationId) -> Result<Conversation, StoreError> {
    let sql = "SELECT project_id, title FROM conversations WHERE id = ?1";
    let (project_id, title) = connection
        .prepare_cached(sql)?
        .query_row([&id], |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?
        .ok_or(StoreError::NotFound("conversation"))?;
    Ok(Conversation {
        agent_ids: participants(connection, &id)?,
        id,
        project_id,
        title,
    })
}

pub(crate) fn receive(
    connection: &Connection,
    conversation_id: &ConversationId,
    message: &NewMessage,
    answering: &[AgentId],
) -> Result<Sent, StoreError> {
    let sql = "INSERT INTO messages (id, conversation_id, at, text, answered_by, answered_why)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6) ON CONFLICT (id) DO NOTHING";
    let answered = message.answered.as_ref();
    let added = connection.prepare_cached(sql)?.execute(params![
        message.id,
        conversation_id,
        message.at,
        message.text,
        answered.map(|chosen| &chosen.agent_id),
        answered.map(|chosen| chosen.why)
    ])?;
    if added == 0 {
        return Ok(Sent::Repeated);
    }
    touch(connection, conversation_id, message.at)?;
    let mut joined = Vec::new();
    for agent_id in answering {
        if join(connection, conversation_id, agent_id)? {
            joined.push(agent_id.clone());
        }
        enqueue(connection, conversation_id, agent_id)?;
    }
    Ok(Sent::New { joined })
}

/// Brings a conversation to the top of the list.
pub(crate) fn touch(connection: &Connection, id: &ConversationId, at: i64) -> rusqlite::Result<()> {
    let sql = "UPDATE conversations SET updated_at = max(updated_at, ?2) WHERE id = ?1";
    connection.prepare_cached(sql)?.execute(params![id, at])?;
    Ok(())
}

/// Returns whether the agent was not there yet.
fn join(
    connection: &Connection,
    conversation_id: &ConversationId,
    agent_id: &AgentId,
) -> rusqlite::Result<bool> {
    let sql = "INSERT INTO participants (conversation_id, agent_id, position)
        SELECT ?1, ?2, ifnull(max(position), 0) + 1 FROM participants WHERE conversation_id = ?1
        ON CONFLICT DO NOTHING";
    let added = connection
        .prepare_cached(sql)?
        .execute(params![conversation_id, agent_id])?;
    Ok(added > 0)
}

fn participants(connection: &Connection, id: &ConversationId) -> rusqlite::Result<Vec<AgentId>> {
    let sql = "SELECT agent_id FROM participants WHERE conversation_id = ?1 ORDER BY position";
    connection
        .prepare_cached(sql)?
        .query_map([id], |row| row.get(0))?
        .collect()
}
