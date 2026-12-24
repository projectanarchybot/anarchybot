//! What a bot left for later: a return at a time, or something awaited. A row is a promise still
//! to be kept; keeping it takes it away in the change that puts the turn in line, so that it is
//! kept once whatever happens to the server.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;

use crate::{
    AgentId, ConversationId, PersonId, ProjectId, Sight, Store, StoreError, TurnId, WaitId,
    conversations::{join, touch},
    turns,
};

/// What a person may have waiting at once.
const MOST: u32 = 20;
/// Turns that keep a conversation from being over.
const BUSY: &str = "EXISTS (SELECT 1 FROM turns t WHERE t.conversation_id = w.conversation_id
    AND t.state IN ('queued', 'running', 'waiting', 'paused'))";
const COLUMNS: &str = "w.id, w.person_id, w.conversation_id, w.agent_id, w.watch, w.target,
    w.note, w.seen, w.next_at, w.ends_at, w.marks, w.created_at";
/// What still has where to be answered, who answers and whom it is for.
const ALIVE: &str = "waits w
    JOIN conversations c ON c.id = w.conversation_id AND c.removed_at IS NULL
    JOIN agents a ON a.id = w.agent_id AND a.removed_at IS NULL
    JOIN people p ON p.id = w.person_id AND p.removed_at IS NULL";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Wait {
    pub id: WaitId,
    #[serde(skip)]
    pub person_id: PersonId,
    pub conversation_id: ConversationId,
    pub agent_id: AgentId,
    /// The condition awaited. Empty for a return at a time.
    #[serde(rename = "when", skip_serializing_if = "String::is_empty")]
    pub watch: String,
    #[serde(rename = "of", skip_serializing_if = "String::is_empty")]
    pub target: String,
    pub note: String,
    #[serde(skip)]
    pub seen: Option<String>,
    #[serde(skip)]
    pub next_at: i64,
    /// When it returns, or when it stops waiting.
    #[serde(rename = "until")]
    pub ends_at: i64,
    #[serde(skip)]
    pub marks: u32,
    pub created_at: i64,
}

/// One about to be kept. Where it is answered, and by whom, is told by the turn that asked.
#[derive(Debug, Clone)]
pub struct NewWait {
    pub id: WaitId,
    pub turn: TurnId,
    pub person_id: PersonId,
    pub watch: String,
    pub target: String,
    pub note: String,
    pub seen: Option<String>,
    pub next_at: i64,
    pub ends_at: i64,
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Woken {
    /// These are who is now in the conversation.
    Started(Vec<AgentId>),
    /// The conversation is working: it waits for it to end.
    Busy,
    /// Cancelled meanwhile, or there is no longer where or for whom.
    Gone,
}

impl Store {
    /// Keeps one. The turn it was asked in may be one a wait opened, which makes at most one more.
    ///
    /// # Errors
    ///
    /// Fails when the person has no room for more, or the turn may not make another.
    pub async fn add_wait(&self, new: NewWait) -> Result<(), StoreError> {
        let change = move |connection: &Connection| add(connection, &new);
        self.writer.write(change).await
    }

    /// The ones of a person, the oldest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn waits(&self, person: PersonId) -> Result<Vec<Wait>, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "SELECT {COLUMNS} FROM {ALIVE} WHERE w.person_id = ?1
                ORDER BY w.created_at, w.id"
            );
            let mut query = connection.prepare_cached(&sql)?;
            let waits = query.query_map([person], read)?;
            Ok(waits.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Cancels one of a person. Another person's is as none.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn cancel_wait(&self, person: PersonId, id: WaitId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM waits WHERE id = ?2 AND person_id = ?1";
            connection.execute(sql, params![person, id])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The next time the clock has something to look at. One whose conversation is working is
    /// looked at when that ends.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn next_wait_at(&self) -> Result<Option<i64>, StoreError> {
        self.read(|connection| {
            let sql = format!(
                "SELECT w.next_at FROM waits w WHERE NOT {BUSY} ORDER BY w.next_at LIMIT 1"
            );
            Ok(connection
                .prepare_cached(&sql)?
                .query_row([], |row| row.get(0))
                .optional()?)
        })
        .await
    }

    /// The ones to look at by `at`. What is polled is put off by `period` in the same change, so
    /// that a slow look is not started twice.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn claim_waits(
        &self,
        at: i64,
        period: fn(&str) -> Option<i64>,
    ) -> Result<Vec<Wait>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = format!(
                "SELECT {COLUMNS} FROM waits w WHERE w.next_at <= ?1 AND NOT {BUSY}
                ORDER BY w.next_at"
            );
            let due = connection
                .prepare_cached(&sql)?
                .query_map([at], read)?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            for wait in &due {
                if let Some(period) = period(&wait.watch) {
                    put_off(
                        connection,
                        &wait.id,
                        at.saturating_add(period).min(wait.ends_at),
                    )?;
                }
            }
            Ok(due)
        };
        self.writer.write(change).await
    }

    /// Looks at one again at `next_at`, comparing with `seen`.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn keep_waiting(
        &self,
        id: WaitId,
        next_at: i64,
        seen: Option<String>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE waits SET seen = ?2 WHERE id = ?1";
            connection.execute(sql, params![id, seen])?;
            put_off(connection, &id, next_at)?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Puts the turn it asked for in line, told `wake`, and takes the wait away, all or nothing.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn wake(&self, id: WaitId, wake: String, at: i64) -> Result<Woken, StoreError> {
        let change = move |connection: &Connection| Ok(fire(connection, &id, &wake, at)?);
        self.writer.write(change).await
    }

    /// Puts a turn of a bot in line in a conversation, told `wake`, for this person, and gives
    /// the bots of the conversation.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn tell_bot(
        &self,
        conversation_id: ConversationId,
        agent_id: AgentId,
        person_id: PersonId,
        wake: String,
        at: i64,
    ) -> Result<Vec<AgentId>, StoreError> {
        let change = move |connection: &Connection| {
            let team = start(
                connection,
                &conversation_id,
                &agent_id,
                &person_id,
                &wake,
                None,
                at,
            )?;
            Ok(team)
        };
        self.writer.write(change).await
    }

    /// Whether anyone works, waits in line or waits for the person there. One deleted is over.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn is_working(&self, id: ConversationId) -> Result<bool, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM turns WHERE conversation_id = ?1
                AND state IN ('queued', 'running', 'waiting', 'paused'))";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([id], |row| row.get(0))?)
        })
        .await
    }

    /// The conversation of a project by its title, without regard to case; the latest of several.
    ///
    /// # Errors
    ///
    /// Fails when there is none by it.
    pub async fn conversation_titled(
        &self,
        project: ProjectId,
        title: String,
        sight: Sight,
    ) -> Result<ConversationId, StoreError> {
        let conversations = self.conversations(project, sight).await?;
        let title = title.trim().to_lowercase();
        conversations
            .into_iter()
            .find(|one| one.conversation.title.to_lowercase() == title)
            .map(|one| one.conversation.id)
            .ok_or(StoreError::NotFound("conversation"))
    }

    /// Where an agent works in a conversation.
    ///
    /// # Errors
    ///
    /// Fails when there is no such agent or conversation.
    pub async fn work_folder(
        &self,
        conversation: ConversationId,
        agent: AgentId,
    ) -> Result<String, StoreError> {
        self.read(move |connection| {
            let agent = crate::agents::agent(connection, &agent)?;
            Ok(turns::folder(connection, &conversation, &agent)?)
        })
        .await
    }
}

fn add(connection: &Connection, new: &NewWait) -> Result<(), StoreError> {
    // The turn that may have been opened by one is this or, for a teammate, who asked for it.
    let sql = "WITH RECURSIVE above (turn) AS (VALUES (?1)
            UNION ALL SELECT h.from_turn FROM handoffs h JOIN above ON h.turn = above.turn)
        SELECT t.id, t.wake_marks FROM above JOIN turns t ON t.id = above.turn
        WHERE t.wake_marks IS NOT NULL LIMIT 1";
    let opened: Option<(i64, u32)> = connection
        .prepare_cached(sql)?
        .query_row([new.turn.0], |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?;
    if matches!(opened, Some((_, 0))) {
        let why = "what woke you may not mark another one";
        return Err(StoreError::Refused(why.to_owned()));
    }
    let sql = "SELECT count(*) FROM waits WHERE person_id = ?1";
    let waiting: u32 = connection
        .prepare_cached(sql)?
        .query_row([&new.person_id], |row| row.get(0))?;
    if waiting >= MOST {
        return Err(StoreError::NoRoom("waits"));
    }
    let sql = "INSERT INTO waits (id, person_id, conversation_id, agent_id, watch, target, note,
            seen, next_at, ends_at, marks, created_at)
        SELECT ?1, ?2, conversation_id, agent_id, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11
        FROM turns WHERE id = ?3";
    let marks = u32::from(opened.is_none());
    let added = connection.prepare_cached(sql)?.execute(params![
        new.id,
        new.person_id,
        new.turn.0,
        new.watch,
        new.target,
        new.note,
        new.seen,
        new.next_at,
        new.ends_at,
        marks,
        new.at
    ])?;
    if added == 0 {
        return Err(StoreError::NotFound("turn"));
    }
    if let Some((turn, _)) = opened {
        let sql = "UPDATE turns SET wake_marks = 0 WHERE id = ?1";
        connection.prepare_cached(sql)?.execute([turn])?;
    }
    Ok(())
}

fn fire(connection: &Connection, id: &WaitId, wake: &str, at: i64) -> rusqlite::Result<Woken> {
    let sql = format!("SELECT {COLUMNS} FROM {ALIVE} WHERE w.id = ?1");
    let found = connection
        .prepare_cached(&sql)?
        .query_row([id], read)
        .optional()?;
    let delete = "DELETE FROM waits WHERE id = ?1";
    let Some(wait) = found else {
        connection.prepare_cached(delete)?.execute([id])?;
        return Ok(Woken::Gone);
    };
    let sql = format!("SELECT {BUSY} FROM waits w WHERE w.id = ?1");
    if connection
        .prepare_cached(&sql)?
        .query_row([id], |row| row.get(0))?
    {
        return Ok(Woken::Busy);
    }
    let Wait {
        conversation_id,
        agent_id,
        person_id,
        marks,
        ..
    } = wait;
    let marks = Some(marks);
    let team = start(
        connection,
        &conversation_id,
        &agent_id,
        &person_id,
        wake,
        marks,
        at,
    )?;
    connection.prepare_cached(delete)?.execute([id])?;
    Ok(Woken::Started(team))
}

fn put_off(connection: &Connection, id: &WaitId, next_at: i64) -> rusqlite::Result<()> {
    let sql = "UPDATE waits SET next_at = ?2 WHERE id = ?1";
    connection
        .prepare_cached(sql)?
        .execute(params![id, next_at])?;
    Ok(())
}

fn read(row: &Row<'_>) -> rusqlite::Result<Wait> {
    Ok(Wait {
        id: row.get(0)?,
        person_id: row.get(1)?,
        conversation_id: row.get(2)?,
        agent_id: row.get(3)?,
        watch: row.get(4)?,
        target: row.get(5)?,
        note: row.get(6)?,
        seen: row.get(7)?,
        next_at: row.get(8)?,
        ends_at: row.get(9)?,
        marks: row.get(10)?,
        created_at: row.get(11)?,
    })
}

/// Puts a turn of a bot in line, told `wake`, and gives the bots of the conversation.
fn start(
    connection: &Connection,
    conversation_id: &ConversationId,
    agent_id: &AgentId,
    person_id: &PersonId,
    wake: &str,
    marks: Option<u32>,
    at: i64,
) -> rusqlite::Result<Vec<AgentId>> {
    join(connection, conversation_id, agent_id)?;
    turns::enqueue(connection, conversation_id, agent_id, person_id.as_str())?;
    let sql = "UPDATE turns SET wake = ?3, wake_marks = ?4
        WHERE conversation_id = ?1 AND agent_id = ?2 AND state = 'queued' AND asked = 0";
    connection
        .prepare_cached(sql)?
        .execute(params![conversation_id, agent_id, wake, marks])?;
    touch(connection, conversation_id, at)?;
    let sql = "SELECT agent_id FROM participants WHERE conversation_id = ?1 ORDER BY position";
    connection
        .prepare_cached(sql)?
        .query_map([conversation_id], |row| row.get(0))?
        .collect()
}
