//! Notes of a meeting of people: what was heard of it while it goes on, and the record it leaves,
//! which is shown and confirmed as that of a meeting of bots.

use rusqlite::{Connection, OptionalExtension, params};

use super::MOST_POINTS;
use crate::{ConversationId, MeetingId, PersonId, PointKind, Store, StoreError, automations};

/// Notes being taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Noting {
    pub conversation_id: ConversationId,
    /// How much of it was heard, in milliseconds.
    pub heard_ms: u32,
}

/// One thing that came of the meeting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotedPoint {
    pub kind: PointKind,
    pub text: String,
    /// `YYYY-MM-DD`.
    pub due: Option<String>,
}

impl Store {
    /// Begins to take notes, in place of what that person left unfinished in the conversation.
    ///
    /// # Errors
    ///
    /// Fails when there is no such conversation.
    pub async fn start_noting(
        &self,
        id: MeetingId,
        conversation_id: ConversationId,
        person: PersonId,
        title: String,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM notings WHERE conversation_id = ?1 AND person_id = ?2";
            connection.execute(sql, params![conversation_id, person])?;
            let sql = "INSERT INTO notings (id, conversation_id, person_id, title, started_at)
                VALUES (?1, ?2, ?3, ?4, ?5)";
            connection.execute(sql, params![id, conversation_id, person, title, at])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The notes a person is taking.
    ///
    /// # Errors
    ///
    /// Fails when that person takes no such notes.
    pub async fn noting(&self, id: MeetingId, person: PersonId) -> Result<Noting, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT conversation_id, heard_ms FROM notings
                WHERE id = ?1 AND person_id = ?2";
            let found = connection
                .prepare_cached(sql)?
                .query_row(params![id, person], |row| {
                    Ok(Noting {
                        conversation_id: row.get(0)?,
                        heard_ms: row.get(1)?,
                    })
                })
                .optional()?;
            found.ok_or(StoreError::NotFound("meeting"))
        })
        .await
    }

    /// Whether a piece was heard already, which the device sends again when the answer was lost.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn has_noted(&self, id: MeetingId, number: u32) -> Result<bool, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT EXISTS
                (SELECT 1 FROM noting_pieces WHERE noting_id = ?1 AND number = ?2)";
            Ok(connection
                .prepare_cached(sql)?
                .query_row(params![id, number], |row| row.get(0))?)
        })
        .await
    }

    /// Keeps what a piece said, and counts its length once.
    ///
    /// # Errors
    ///
    /// Fails when the notes are no longer taken.
    pub async fn keep_noted(
        &self,
        id: MeetingId,
        number: u32,
        text: String,
        ms: u32,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT OR IGNORE INTO noting_pieces (noting_id, number, text)
                VALUES (?1, ?2, ?3)";
            if connection.execute(sql, params![id, number, text])? > 0 {
                let sql = "UPDATE notings SET heard_ms = heard_ms + ?2 WHERE id = ?1";
                connection.execute(sql, params![id, ms])?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// All that was heard, in order. Empty when nothing was said.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn noted_text(&self, id: MeetingId) -> Result<String, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT text FROM noting_pieces WHERE noting_id = ?1 AND text <> ''
                ORDER BY number";
            let said = connection
                .prepare_cached(sql)?
                .query_map([&id], |row| row.get(0))?
                .collect::<Result<Vec<String>, _>>()?;
            Ok(said.join("\n"))
        })
        .await
    }

    /// Forgets notes and what was heard for them.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn drop_noting(&self, id: MeetingId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| drop_it(connection, &id);
        self.writer.write(change).await
    }

    /// Forgets the notes begun before `before` and never finished.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn drop_old_notings(&self, before: i64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("DELETE FROM notings WHERE started_at < ?1", [before])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Makes of the notes the record of a meeting of the conversation, as long as what was heard,
    /// and forgets the words.
    ///
    /// # Errors
    ///
    /// Fails when the notes were finished already.
    pub async fn finish_noting(
        &self,
        id: MeetingId,
        summary: String,
        points: Vec<NotedPoint>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO meetings (id, conversation_id, title, chair, person_id, state,
                    started_at, ended_at, noted)
                SELECT n.id, n.conversation_id, n.title, p.agent_id, n.person_id, 'ended',
                    n.started_at, n.started_at + n.heard_ms, ?2
                FROM notings n JOIN participants p ON p.conversation_id = n.conversation_id
                WHERE n.id = ?1 ORDER BY p.position LIMIT 1";
            if connection.execute(sql, params![id, summary])? == 0 {
                return Err(StoreError::NotFound("meeting"));
            }
            let sql = "INSERT INTO meeting_points (id, meeting_id, kind, text, due, topic)
                VALUES (?1, ?2, ?3, ?4, ?5, '')";
            let mut insert = connection.prepare_cached(sql)?;
            for point in points.iter().take(MOST_POINTS as usize) {
                // An item of the board takes this id when a task is confirmed.
                let point_id = crate::ItemId::random();
                insert.execute(params![point_id, id, point.kind, point.text, point.due])?;
            }
            automations::note_meeting(connection, &id, crate::moments::now())?;
            drop_it(connection, &id)
        };
        self.writer.write(change).await
    }
}

fn drop_it(connection: &Connection, id: &MeetingId) -> Result<(), StoreError> {
    connection.execute("DELETE FROM notings WHERE id = ?1", [id])?;
    Ok(())
}
