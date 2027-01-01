use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension, Row, params, types::Type};
use serde::de::DeserializeOwned;

use crate::{
    AgentId, AnswerTimes, Attachment, Card, Chosen, Conversation, ConversationId,
    ConversationSummary, Engine, HiddenStream, LONGEST_HIDDEN, Mask, Message, MessageId,
    NewMessage, News, Page, PersonId, ProjectId, SentFrom, Sight, Store, StoreError, SwitchWhy,
    Switched, TurnId, Voice, Why,
    access::{owner_of_new, seen},
    approvals, attachments, binned,
    binned::Gone,
    board, conversing, group_pages,
    items::json,
    long, queue, split_rows, steps, team, transcripts,
    turns::enqueue,
};

/// How long the title a conversation takes from its first message may be.
pub const LONGEST_TITLE: usize = 120;

/// The title a conversation takes from a message.
#[must_use]
pub fn title_of(text: &str) -> String {
    let line = text.trim().lines().next().unwrap_or_default();
    line.chars().take(LONGEST_TITLE).collect()
}

/// A title that came from what is no longer there gives way to one from what is. `seq` is where
/// it was.
pub(crate) fn retitle(
    connection: &Connection,
    conversation: &ConversationId,
    seq: i64,
) -> rusqlite::Result<()> {
    // Only what was taken away from the beginning gave the title.
    let sql = "SELECT EXISTS (SELECT 1 FROM messages
        WHERE conversation_id = ?1 AND seq < ?2 AND agent_id IS NULL)";
    if connection.query_row(sql, params![conversation, seq], |row| row.get(0))? {
        return Ok(());
    }
    let sql = "SELECT text FROM messages WHERE conversation_id = ?1 AND text <> ''
        ORDER BY agent_id IS NOT NULL, seq LIMIT 1";
    let first: Option<String> = connection
        .query_row(sql, [conversation], |row| row.get(0))
        .optional()?;
    let sql = "UPDATE conversations SET title = ?2, titled = 0
        WHERE id = ?1 AND titled <> 1 AND title <> ''";
    let title = title_of(&first.unwrap_or_default());
    connection.execute(sql, params![conversation, title])?;
    Ok(())
}

/// How much of the last message a summary carries.
const PREVIEW_CHARS: u32 = 160;
/// A little further is read, so that no hidden word is cut in half before it is looked for.
const READ_CHARS: u32 = PREVIEW_CHARS + LONGEST_HIDDEN as u32;

/// What has to be ended outside the database when a conversation goes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Removed {
    /// The turns that were running, which only the engine can stop.
    pub running: Vec<TurnId>,
    /// The sessions of Claude Code, each of which may have a process waiting.
    pub sessions: Vec<String>,
}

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
            create(connection, conversation, &message, &answering, None)
        };
        self.writer.write(change).await
    }

    /// What a message says, to be spoken.
    ///
    /// # Errors
    ///
    /// Fails when there is no such message.
    pub async fn message_text(
        &self,
        id: MessageId,
    ) -> Result<(ConversationId, String, Voice), StoreError> {
        let mask = self.mask();
        self.read(move |connection| {
            // Of a bot, its voice; of anyone else, the usual one.
            let sql = "SELECT m.conversation_id, m.text, ifnull(a.voice, 'eve'), a.id IS NOT NULL
                FROM messages m LEFT JOIN agents a ON a.id = m.agent_id WHERE m.id = ?1";
            let found = connection
                .prepare_cached(sql)?
                .query_row([&id], |row| {
                    let mut text: String = row.get(1)?;
                    if row.get(3)? {
                        mask.hide(&mut text);
                    }
                    Ok((row.get(0)?, text, row.get(2)?))
                })
                .optional()?;
            found.ok_or(StoreError::NotFound("message"))
        })
        .await
    }

    /// A message of a bot as it was written, with nothing taken out.
    ///
    /// # Errors
    ///
    /// Fails when the conversation has no such message of a bot.
    pub async fn said_by_a_bot(
        &self,
        conversation_id: ConversationId,
        id: MessageId,
    ) -> Result<String, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT text FROM messages WHERE id = ?1 AND conversation_id = ?2
                AND (agent_id IS NOT NULL OR origin IS NOT NULL)";
            let found = connection
                .prepare_cached(sql)?
                .query_row(params![id, conversation_id], |row| row.get(0))
                .optional()?;
            found.ok_or(StoreError::NotFound("message"))
        })
        .await
    }

    /// Whether nothing is being done or waits to be read here, and this message is not kept yet:
    /// no turn in line or running, and no file given since the last message.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn at_rest(
        &self,
        conversation_id: ConversationId,
        message_id: MessageId,
    ) -> Result<bool, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT NOT EXISTS (SELECT 1 FROM messages WHERE id = ?2)
                AND NOT EXISTS (SELECT 1 FROM turns
                    WHERE conversation_id = ?1 AND state IN ('queued', 'running'))
                AND NOT EXISTS (SELECT 1 FROM attachments WHERE conversation_id = ?1
                    AND at > ifnull((SELECT max(at) FROM messages WHERE conversation_id = ?1), 0))";
            Ok(connection
                .prepare_cached(sql)?
                .query_row(params![conversation_id, message_id], |row| row.get(0))?)
        })
        .await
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
            receive(
                connection,
                &conversation_id,
                &message,
                &answering,
                author(&message),
            )
        };
        self.writer.write(change).await
    }

    /// Puts a question asked apart, and what a bot answered, in the conversation. Nobody is put
    /// in line, and the bot hears its own answer with what it has not heard.
    ///
    /// # Errors
    ///
    /// Fails when the conversation is gone.
    pub async fn put_apart(
        &self,
        conversation_id: ConversationId,
        question: NewMessage,
        agent_id: AgentId,
        answer_id: MessageId,
        answer: String,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            receive(
                connection,
                &conversation_id,
                &question,
                &[],
                author(&question),
            )?;
            let sql = "INSERT INTO messages (id, conversation_id, agent_id, at, text, apart)
                VALUES (?1, ?2, ?3, ?4, ?5, 1)";
            connection.execute(
                sql,
                params![answer_id, conversation_id, agent_id, question.at, answer],
            )?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Returns whether there was a conversation to rename.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn rename_conversation(
        &self,
        id: ConversationId,
        title: String,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE conversations SET title = ?2, titled = 1 WHERE id = ?1 AND removed_at IS NULL";
            match connection.execute(sql, params![id, title])? {
                0 => Err(missing(connection, &id)?),
                _ => Ok(()),
            }
        };
        self.writer.write(change).await
    }

    /// Takes away everything a conversation holds, but not what its turns spent. Unfinished turns
    /// are stopped. `None` when there was nothing left to remove. When `by` is a person who
    /// removes it, it is kept in the bin; what the server removes by itself is not.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_conversation(
        &self,
        id: ConversationId,
        by: Option<PersonId>,
        at: i64,
    ) -> Result<Option<Removed>, StoreError> {
        let change = move |connection: &Connection| match &by {
            Some(by) => binned::keeping(connection, Gone::Conversation(&id), by, |connection| {
                remove(connection, &id, at)
            }),
            None => remove(connection, &id, at),
        };
        self.writer.write(change).await
    }

    /// The conversations of a project that `sight` sees, the most recently used first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn conversations(
        &self,
        project_id: ProjectId,
        sight: Sight,
    ) -> Result<Vec<ConversationSummary>, StoreError> {
        let mask = self.mask();
        self.read(move |connection| {
            Ok(summaries(
                connection,
                &project_id,
                None,
                sight.as_ref(),
                &mask,
            )?)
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
        let mask = self.mask();
        self.read(move |connection| {
            let mut files = attachments::of_with(connection, &id, true)?;
            mask.recordings(&mut files);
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
        let mask = self.mask();
        self.read(move |connection| {
            let sql = "SELECT m.id, m.agent_id, m.at, m.text, t.id IS NOT NULL, m.seq, m.routine,
                    m.answered_by, m.answered_why, m.read_by, m.switched_to, m.switched_why,
                    m.person_id, m.automation,
                    (SELECT json_group_array(json_object('messageId', q.quoted, 'piece', q.piece))
                        FROM (SELECT * FROM quotes WHERE message = m.seq ORDER BY place) q),
                    (SELECT json_group_array(json_object('by', nullif(r.person, 'owner'),
                            'sign', r.sign))
                        FROM (SELECT * FROM reactions WHERE message = m.seq ORDER BY person) r),
                    m.next_ask,
                    (SELECT json_group_array(json_object('id', a.id, 'setting', a.setting,
                            'name', a.name, 'before', a.before, 'after', a.after, 'undone',
                            json(iif(a.undone_at IS NULL, 'false', 'true'))))
                        FROM (SELECT * FROM adjustments WHERE message = m.seq
                            ORDER BY at, id) a),
                    (SELECT r.news FROM routine_runs r CROSS JOIN turns x ON x.id = r.turn
                        WHERE r.news IS NOT NULL AND x.answer = m.seq),
                    EXISTS (SELECT 1 FROM answer_sources WHERE message = m.seq), m.app,
                    ifnull(m.uses, '[]'),
                    (SELECT x.ended_at - x.started_at FROM turns x
                        WHERE x.answer = m.seq AND x.state = 'done'),
                    (SELECT json_object('waited', x.waited_ms, 'opened', x.opened_ms, 'thought',
                            x.thought_ms, 'tools', x.tools_ms, 'wrote', x.wrote_ms)
                        FROM turns x WHERE x.answer = m.seq AND x.waited_ms IS NOT NULL),
                    m.form,
                    (SELECT json_object('at', (SELECT count(*) FROM versions o
                                WHERE o.root = v.root AND o.message <= v.message),
                            'of', (SELECT count(*) FROM versions o WHERE o.root = v.root))
                        FROM versions v WHERE v.message = m.seq),
                    m.card, m.origin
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
                    routine: row.get(6)?,
                    automation: row.get(13)?,
                    app: row.get(20)?,
                    at: row.get(2)?,
                    text: row.get(3)?,
                    open: row.get(4)?,
                    steps: steps::steps(connection, seq)?,
                    approval: approvals::latest_of(connection, seq)?,
                    answered: chosen(row.get(7)?, row.get(8)?),
                    read_by: row.get(9)?,
                    switched: switched(row.get(10)?, row.get(11)?),
                    asked: team::asked_by(connection, seq)?,
                    sourced: row.get(19)?,
                    by: row.get(12)?,
                    adjustments: listed(row, 17)?,
                    quotes: listed(row, 14)?,
                    reactions: listed(row, 15)?,
                    uses: listed(row, 21)?,
                    took_ms: row.get(22)?,
                    next: row.get(16)?,
                    news: row.get::<_, Option<News>>(18)?.map(Box::new),
                    spent: spent(row, 23)?,
                    form: json(row, 24)?,
                    versions: json(row, 25)?,
                    card: json::<Card>(row, 26)?.map(Box::new),
                    origin: json::<SentFrom>(row, 27)?.map(Box::new),
                });
            }
            messages.reverse();
            for message in &mut messages {
                // One still being written may end in half of a word: it comes with the rest.
                if message.open {
                    message.text = HiddenStream::default().push(&mask, &message.text);
                }
                mask.message(message);
            }
            Ok(Page {
                messages,
                has_older,
            })
        })
        .await
    }

    /// Where the time of an answer went, once its turn ended.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn answer_spent(
        &self,
        message_id: MessageId,
    ) -> Result<Option<AnswerTimes>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT json_object('waited', x.waited_ms, 'opened', x.opened_ms, 'thought',
                    x.thought_ms, 'tools', x.tools_ms, 'wrote', x.wrote_ms)
                FROM messages m JOIN turns x ON x.answer = m.seq
                WHERE m.id = ?1 AND x.waited_ms IS NOT NULL";
            let found = connection
                .prepare_cached(sql)?
                .query_row([&message_id], |row| spent(row, 0))
                .optional()?;
            Ok(found.flatten())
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

/// The times of an answer, when its turn ended and kept them.
fn spent(row: &Row<'_>, column: usize) -> rusqlite::Result<Option<AnswerTimes>> {
    let written: Option<String> = row.get(column)?;
    let read = written.map(|written| serde_json::from_str(&written));
    read.transpose().map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(column, Type::Text, error.into())
    })
}

/// A list the database wrote as JSON.
pub(crate) fn listed<T: DeserializeOwned>(
    row: &Row<'_>,
    column: usize,
) -> rusqlite::Result<Vec<T>> {
    serde_json::from_str(&row.get::<_, String>(column)?).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(column, Type::Text, error.into())
    })
}

/// Makes a conversation with its first message. One of `unkept_of` keeps nothing.
pub(crate) fn create(
    connection: &Connection,
    conversation: Conversation,
    message: &NewMessage,
    answering: &[AgentId],
    unkept_of: Option<&PersonId>,
) -> Result<bool, StoreError> {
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
    let owner = match unkept_of {
        Some(person) => Some(person.clone()),
        None => owner_of_new(connection, &sender(message))?,
    };
    if !insert(
        connection,
        &id,
        &project_id,
        &title,
        message.at,
        owner.as_ref(),
    )? {
        return Ok(false);
    }
    // Before the message, which is indexed as it is written when the conversation is kept.
    if let Some(person) = unkept_of {
        let sql = "UPDATE conversations SET unkept_of = ?2 WHERE id = ?1";
        connection.execute(sql, params![id, person])?;
    }
    for agent_id in &agent_ids {
        join(connection, &id, agent_id)?;
    }
    receive(connection, &id, message, answering, author(message))?;
    Ok(true)
}

impl Store {
    /// Writes something about a message of a conversation, which `write` is told the place of.
    ///
    /// # Errors
    ///
    /// Fails when the conversation has no such message.
    pub(crate) async fn at_message<T: Send + 'static>(
        &self,
        conversation_id: ConversationId,
        message_id: MessageId,
        write: impl FnOnce(&Connection, i64, ConversationId) -> Result<T, StoreError> + Send + 'static,
    ) -> Result<T, StoreError> {
        let change = move |connection: &Connection| {
            let message = position(connection, &conversation_id, &message_id)?
                .ok_or(StoreError::NotFound("message"))?;
            write(connection, message, conversation_id)
        };
        self.writer.write(change).await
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

/// The conversations of a project that are kept, or those of `unkept_of` that keep nothing.
pub(crate) fn summaries(
    connection: &Connection,
    project_id: &ProjectId,
    unkept_of: Option<&PersonId>,
    sight: Option<&PersonId>,
    mask: &Mask,
) -> rusqlite::Result<Vec<ConversationSummary>> {
    let seen = seen("c", 4);
    let sql = format!(
        "SELECT c.id, c.title, c.updated_at, m.agent_id,
            substr(iif(m.form IS NULL, m.text, m.form ->> 'title'), 1, ?2),
            (SELECT count(*) FROM approvals a
                WHERE a.answer IS NULL AND a.conversation_id = c.id),
            c.folder_id, c.rowid,
            (SELECT taken FROM group_pages g WHERE g.conversation_id = c.id)
        FROM conversations c LEFT JOIN messages m
            ON m.seq = (SELECT seq FROM messages WHERE conversation_id = c.id
                AND text <> '' ORDER BY seq DESC LIMIT 1)
        WHERE c.project_id = ?1 AND c.removed_at IS NULL AND c.unkept_of IS ?3
            AND c.app_key IS NULL AND {seen}
        ORDER BY c.updated_at DESC, c.rowid DESC"
    );
    let mut query = connection.prepare_cached(&sql)?;
    let mut rows = query.query(params![project_id, READ_CHARS, unkept_of, sight])?;
    let mut summaries: Vec<ConversationSummary> = Vec::new();
    // Where the oldest conversation of each agent on its own is, and how old.
    let mut firsts: HashMap<AgentId, (i64, usize)> = HashMap::new();
    while let Some(row) = rows.next()? {
        let id = row.get(0)?;
        let author: Option<AgentId> = row.get(3)?;
        let latest = row.get::<_, Option<String>>(4)?.map(|mut text| {
            if author.is_some() {
                mask.hide(&mut text);
            }
            if let Some((cut, _)) = text.char_indices().nth(PREVIEW_CHARS as usize) {
                text.truncate(cut);
            }
            (author, text)
        });
        summaries.push(ConversationSummary {
            waiting: row.get(5)?,
            latest,
            updated_at: row.get(2)?,
            folder_id: row.get(6)?,
            first: false,
            photo: row.get(8)?,
            conversation: Conversation {
                agent_ids: participants(connection, &id)?,
                project_id: project_id.clone(),
                title: row.get(1)?,
                id,
            },
        });
        let born: i64 = row.get(7)?;
        let at = summaries.len() - 1;
        if let [alone] = summaries[at].conversation.agent_ids.as_slice() {
            let oldest = firsts.entry(alone.clone()).or_insert((born, at));
            if born < oldest.0 {
                *oldest = (born, at);
            }
        }
    }
    for (_, at) in firsts.into_values() {
        summaries[at].first = true;
    }
    Ok(summaries)
}

fn switched(account: Option<String>, why: Option<SwitchWhy>) -> Option<Switched> {
    account
        .zip(why)
        .map(|(account, why)| Switched { account, why })
}

fn chosen(agent_id: Option<AgentId>, why: Option<Why>) -> Option<Chosen> {
    agent_id
        .zip(why)
        .map(|(agent_id, why)| Chosen { agent_id, why })
}

impl Store {
    /// A conversation the agent opens for `person`, with words no engine wrote.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn open_with_greeting(
        &self,
        person: PersonId,
        conversation: Conversation,
        message_id: MessageId,
        text: String,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            greet(connection, &person, conversation, &message_id, &text, at)?;
            Ok(())
        };
        self.writer.write(change).await
    }
}

/// A conversation opened for `person`, where each of its bots says `text`.
pub(crate) fn greet(
    connection: &Connection,
    person: &PersonId,
    conversation: Conversation,
    message_id: &MessageId,
    text: &str,
    at: i64,
) -> Result<bool, StoreError> {
    let Conversation {
        id,
        project_id,
        title,
        agent_ids,
    } = conversation;
    let owner = owner_of_new(connection, person)?;
    if !insert(connection, &id, &project_id, &title, at, owner.as_ref())? {
        return Ok(false);
    }
    for agent_id in &agent_ids {
        join(connection, &id, agent_id)?;
    }
    if let Some(agent_id) = agent_ids.first() {
        let sql = "INSERT INTO messages (id, conversation_id, agent_id, at, text)
            VALUES (?1, ?2, ?3, ?4, ?5)";
        connection.execute(sql, params![message_id, id, agent_id, at, text])?;
    }
    Ok(true)
}

/// Returns `false` when there already was one with this id. `owner` is whom it is made for, the
/// only one who sees it: `None` for everybody.
pub(crate) fn insert(
    connection: &Connection,
    id: &ConversationId,
    project_id: &ProjectId,
    title: &str,
    at: i64,
    owner: Option<&PersonId>,
) -> rusqlite::Result<bool> {
    let sql = "INSERT INTO conversations (id, project_id, title, updated_at, owner)
        VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT (id) DO NOTHING";
    Ok(connection.execute(sql, params![id, project_id, title, at, owner])? > 0)
}

/// Where the answer being written in a conversation is, when there is one.
fn running_answer(
    connection: &Connection,
    conversation_id: &ConversationId,
) -> rusqlite::Result<Option<i64>> {
    // The oldest of them: one waiting for a teammate began before whom it asked.
    let sql = "SELECT min(answer) FROM turns INDEXED BY turns_running
        WHERE conversation_id = ?1 AND state = 'running' AND aside < 2";
    connection
        .prepare_cached(sql)?
        .query_row([conversation_id], |row| row.get(0))
}

/// Fails when there is no such conversation, so that writing in one that is not there is said to be that.
pub(crate) fn check_there(connection: &Connection, id: &ConversationId) -> Result<(), StoreError> {
    let sql = "SELECT EXISTS (SELECT 1 FROM conversations WHERE id = ?1 AND removed_at IS NULL)";
    let there: bool = connection
        .prepare_cached(sql)?
        .query_row([id], |row| row.get(0))?;
    if !there {
        return Err(missing(connection, id)?);
    }
    Ok(())
}

fn conversation(connection: &Connection, id: ConversationId) -> Result<Conversation, StoreError> {
    let sql = "SELECT project_id, title FROM conversations
        WHERE id = ?1 AND removed_at IS NULL";
    let found = connection
        .prepare_cached(sql)?
        .query_row([&id], |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?;
    let Some((project_id, title)) = found else {
        return Err(missing(connection, &id)?);
    };
    Ok(Conversation {
        agent_ids: participants(connection, &id)?,
        id,
        project_id,
        title,
    })
}

/// Whether a conversation was deleted.
pub(crate) fn is_removed(connection: &Connection, id: &ConversationId) -> rusqlite::Result<bool> {
    let sql = "SELECT EXISTS (SELECT 1 FROM conversations
        WHERE id = ?1 AND removed_at IS NOT NULL)";
    connection
        .prepare_cached(sql)?
        .query_row([id], |row| row.get(0))
}

/// Why a conversation is not there.
fn missing(connection: &Connection, id: &ConversationId) -> rusqlite::Result<StoreError> {
    Ok(if is_removed(connection, id)? {
        StoreError::Removed
    } else {
        StoreError::NotFound("conversation")
    })
}

/// Whom the answers to a message of a person act for.
pub(crate) fn author(message: &NewMessage) -> &str {
    message.by.as_ref().map_or("owner", PersonId::as_str)
}

/// Who sent a message of a person.
pub(crate) fn sender(message: &NewMessage) -> PersonId {
    message.by.clone().unwrap_or_else(PersonId::owner)
}

/// Keeps a message no bot is put in line to answer. `false` when it had already arrived.
pub(crate) fn receive_unasked(
    connection: &Connection,
    conversation_id: &ConversationId,
    message: &NewMessage,
) -> Result<bool, StoreError> {
    let asker = author(message).to_owned();
    let sent = receive(connection, conversation_id, message, &[], &asker)?;
    Ok(sent != Sent::Repeated)
}

pub(crate) fn receive(
    connection: &Connection,
    conversation_id: &ConversationId,
    message: &NewMessage,
    answering: &[AgentId],
    asker: &str,
) -> Result<Sent, StoreError> {
    if is_removed(connection, conversation_id)? {
        return Err(StoreError::Removed);
    }
    // Every message of a person comes through here, by whatever way they sent it.
    group_pages::may_write(connection, conversation_id, author(message))?;
    // One an app began is the person's too once they write in it.
    let sql = "UPDATE conversations SET app_key = NULL WHERE id = ?1 AND app_key IS NOT NULL";
    connection.prepare_cached(sql)?.execute([conversation_id])?;
    let sql = "INSERT INTO messages
            (id, conversation_id, at, text, answered_by, answered_why, person_id, uses, lined)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9) ON CONFLICT (id) DO NOTHING";
    let uses = (!message.uses.is_empty())
        .then(|| serde_json::to_string(&message.uses))
        .transpose()
        .map_err(|error| rusqlite::Error::ToSqlConversionFailure(error.into()))?;
    let lined = (!answering.is_empty())
        .then(|| queue::lined(answering))
        .transpose()?;
    let answered = message.answered.as_ref();
    let added = connection.prepare_cached(sql)?.execute(params![
        message.id,
        conversation_id,
        message.at,
        message.text,
        answered.map(|chosen| &chosen.agent_id),
        answered.map(|chosen| chosen.why),
        message.by,
        uses,
        lined
    ])?;
    if added == 0 {
        return Ok(Sent::Repeated);
    }
    let seq = connection.last_insert_rowid();
    conversing::add_quotes(connection, conversation_id, seq, &message.quotes)?;
    conversing::claim(connection, conversation_id, seq, asker)?;
    touch(connection, conversation_id, message.at)?;
    split_rows::answered(connection, conversation_id)?;
    // Whoever is put in line reads what waited too.
    long::close_offer(connection, conversation_id)?;
    let mut joined = Vec::new();
    for agent_id in answering {
        if join(connection, conversation_id, agent_id)? {
            joined.push(agent_id.clone());
        }
        enqueue(connection, conversation_id, agent_id, asker)?;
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
pub(crate) fn join(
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

/// Removes every conversation `which` is true of, as [`remove`] does.
pub(crate) fn remove_where(
    connection: &Connection,
    which: &str,
    at: i64,
) -> Result<(), StoreError> {
    let ids: Vec<ConversationId> = connection
        .prepare(&format!("SELECT id FROM conversations WHERE {which}"))?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for id in ids {
        remove(connection, &id, at)?;
    }
    Ok(())
}

/// What [`Store::remove_conversation`] does, also done to a copy of the database.
pub(crate) fn remove(
    connection: &Connection,
    id: &ConversationId,
    at: i64,
) -> Result<Option<Removed>, StoreError> {
    let sql = "UPDATE conversations SET removed_at = ?2, title = ''
                WHERE id = ?1 AND removed_at IS NULL";
    if connection.execute(sql, params![id, at])? == 0 {
        return Ok(None);
    }
    let sql = "SELECT id FROM turns WHERE conversation_id = ?1 AND state = 'running'";
    let running = connection
        .prepare_cached(sql)?
        .query_map([id], |row| row.get(0).map(TurnId))?
        .collect::<rusqlite::Result<_>>()?;
    let sql =
        "SELECT session FROM sessions WHERE conversation_id = ?1 AND engine = ?2 AND session <> ''";
    let sessions = connection
        .prepare_cached(sql)?
        .query_map(params![id, Engine::Claude], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    transcripts::gone(connection, id, None)?;
    // Messages take their steps and requests with them.
    for sql in [
        // The versions that were not on the screen go first.
        "DELETE FROM trips WHERE parent IN (SELECT id FROM conversations WHERE shadow_of = ?1)",
        "DELETE FROM messages WHERE conversation_id IN
                    (SELECT id FROM conversations WHERE shadow_of = ?1)",
        "DELETE FROM conversations WHERE shadow_of = ?1",
        "DELETE FROM handoffs WHERE turn IN
                    (SELECT id FROM turns WHERE conversation_id = ?1)",
        "DELETE FROM turns WHERE conversation_id = ?1 AND state IN ('queued', 'limit', 'paused')",
        "UPDATE turns SET failure = NULL, failure_message = NULL, wake = NULL
                    WHERE conversation_id = ?1",
        "DELETE FROM flow_runs WHERE conversation_id = ?1",
        "DELETE FROM waits WHERE conversation_id = ?1",
        "DELETE FROM left_waiting WHERE conversation_id = ?1",
        "DELETE FROM scheduled WHERE conversation_id = ?1",
        "DELETE FROM messages WHERE conversation_id = ?1",
        "DELETE FROM participants WHERE conversation_id = ?1",
        "DELETE FROM group_pages WHERE conversation_id = ?1",
        "DELETE FROM apart_answers WHERE conversation_id = ?1",
        "DELETE FROM read_marks WHERE conversation_id = ?1",
        "DELETE FROM missed_summaries WHERE conversation_id = ?1",
        "DELETE FROM sessions WHERE conversation_id = ?1",
        "DELETE FROM kept_results WHERE conversation_id = ?1",
        "DELETE FROM learning_marks WHERE conversation_id = ?1",
        "DELETE FROM attachments WHERE conversation_id = ?1",
        "DELETE FROM changes WHERE conversation_id = ?1",
        // The next run starts another.
        "UPDATE routines SET conversation_id = NULL WHERE conversation_id = ?1",
        "UPDATE routine_bots SET conversation_id = NULL WHERE conversation_id = ?1",
        "UPDATE automations SET conversation_id = NULL WHERE conversation_id = ?1",
        "UPDATE automation_runs SET conversation_id = NULL WHERE conversation_id = ?1",
        // What was kept stays, and no longer leads here.
        "UPDATE memory_pages SET conversation_id = NULL WHERE conversation_id = ?1",
        "UPDATE memory_notes SET conversation_id = NULL WHERE conversation_id = ?1",
        "UPDATE memory_proposals SET conversation_id = NULL WHERE conversation_id = ?1",
        "UPDATE items SET conversation_id = NULL WHERE conversation_id = ?1",
        "UPDATE item_changes SET conversation = NULL WHERE conversation = ?1",
        // What was only shown goes, and the pages kept stay.
        "DELETE FROM pages WHERE conversation_id = ?1 AND NOT kept",
        "UPDATE pages SET conversation_id = NULL WHERE conversation_id = ?1",
        "UPDATE conversations SET carried = NULL WHERE id = ?1",
    ] {
        connection.execute(sql, [id])?;
    }
    let sql = "UPDATE turns SET state = 'stopped', ended_at = ifnull(ended_at, ?2)
                WHERE conversation_id = ?1 AND state IN ('running', 'waiting')";
    connection.execute(sql, params![id, at])?;
    // What was being done in it comes back undone.
    board::settle(connection, at)?;
    Ok(Some(Removed { running, sessions }))
}
