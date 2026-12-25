//! What the bots did for a person, gathered from where each kind is recorded: what left their
//! folders, the things they changed, the settings of the program and what they learned.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;

use crate::{AgentId, Cause, ConversationId, PersonId, Store, StoreError, TurnId};

/// Entries looked at, the latest of each kind of record and of all together.
const SHOWN: u32 = 50;
/// How long what was done outside is kept, as the changes of the things.
const KEPT_FOR: i64 = 90 * 24 * 60 * 60 * 1000;

/// Something done outside the folder of a bot, to be kept.
#[derive(Debug, Clone)]
pub struct DeedDone {
    pub person: PersonId,
    pub agent_id: AgentId,
    /// What was done, as the pages word it.
    pub kind: &'static str,
    /// What it was done to.
    pub title: String,
    pub cause: Cause,
    /// What takes it back. Absent: it does not come back.
    pub back: Option<String>,
    /// The turn that did it.
    pub turn: Option<TurnId>,
    pub at: i64,
}

/// What can still be done about an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Back {
    Undo,
    /// Something learned, which is forgotten.
    Forget,
    Never,
    Undone,
    /// Of a run taken back: somebody changed it since, so it stays.
    Changed,
}

impl Back {
    pub(crate) fn from_name(name: &str) -> Self {
        match name {
            "undo" => Self::Undo,
            "forget" => Self::Forget,
            "undone" => Self::Undone,
            _ => Self::Never,
        }
    }
}

/// One thing a bot did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Deed {
    /// The record it comes from and its name there.
    pub id: String,
    /// The bot that did it: none did what somebody helping with the server changed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<AgentId>,
    pub at: i64,
    pub kind: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cause: Option<Cause>,
    pub back: Back,
    /// Where a purchase paid alone was made, to be looked at.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<ConversationId>,
}

/// Each record gives its latest entries, and the latest of all of them are kept. What can be
/// taken back of a thing is only its latest change.
const GATHERED: &str = "
SELECT * FROM (
    SELECT 'deed:' || seq AS id, agent_id, at, kind, title, way AS cause,
        CASE WHEN undone_at IS NOT NULL THEN 'undone' WHEN back IS NULL THEN 'never'
            ELSE 'undo' END AS back,
        CASE WHEN kind = 'paid' THEN
            (SELECT conversation_id FROM turns WHERE id = deeds.turn) END AS conversation
    FROM deeds WHERE person = ?1 AND ifnull(agent_id = ?2, 1) ORDER BY at DESC LIMIT ?3)
UNION ALL
SELECT * FROM (
    SELECT 'item:' || c.item || ':' || c.version, a.id, c.at,
        CASE WHEN c.before IS NULL THEN 'noted'
            WHEN i.id IS NULL AND c.seq = (SELECT max(seq) FROM item_changes x
                WHERE x.item = c.item) THEN 'dropped'
            ELSE 'changed' END,
        -- Of a thing no longer there, what the change after this one found.
        ifnull(i.title, ifnull(json_extract(c.before, '$.title'),
            (SELECT json_extract(x.before, '$.title') FROM item_changes x
                WHERE x.item = c.item AND x.seq > c.seq ORDER BY x.seq LIMIT 1))), NULL,
        CASE WHEN c.seq = (SELECT max(seq) FROM item_changes x WHERE x.item = c.item)
            THEN 'undo' ELSE 'never' END, NULL
    FROM item_changes c
    JOIN agents a ON a.id = (SELECT id FROM agents WHERE name = c.author
        -- Of two of a name, the one that is not somebody else's.
        ORDER BY ifnull(owner = ?1, 1) DESC, removed_at IS NOT NULL, created_at DESC LIMIT 1)
    LEFT JOIN items i ON i.id = c.item
    WHERE ifnull(c.owner = ?1, 1) AND ifnull(a.id = ?2, 1)
    ORDER BY c.at DESC LIMIT ?3)
UNION ALL
SELECT * FROM (
    SELECT 'adjust:' || j.id, m.agent_id, j.at, 'adjusted', ifnull(j.name, j.setting), NULL,
        CASE WHEN j.undone_at IS NOT NULL THEN 'undone' ELSE 'undo' END, NULL
    FROM adjustments j JOIN messages m ON m.seq = j.message
    WHERE j.person = ?1 AND j.before IS NOT NULL AND j.after IS NOT NULL
        AND m.agent_id IS NOT NULL AND ifnull(m.agent_id = ?2, 1)
    ORDER BY j.at DESC LIMIT ?3)
UNION ALL
SELECT * FROM (
    SELECT 'note:' || id, agent_id, at, 'learned', text, NULL, 'forget', NULL
    FROM memory_notes
    WHERE owner = ?1 AND archived_at IS NULL AND origin <> 'imported'
        AND agent_id IS NOT NULL AND ifnull(agent_id = ?2, 1)
    ORDER BY at DESC LIMIT ?3)
UNION ALL
SELECT * FROM (
    SELECT 'help:' || seq, NULL, at, kind, '', NULL, 'never', NULL
    FROM visit_deeds WHERE ?2 IS NULL ORDER BY at DESC LIMIT ?3)
ORDER BY at DESC LIMIT ?3";

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn keep_deed(&self, done: DeedDone) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM deeds WHERE at < ?1";
            connection
                .prepare_cached(sql)?
                .execute([done.at - KEPT_FOR])?;
            let sql = "INSERT INTO deeds (person, agent_id, kind, title, way, back, at, turn)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)";
            connection.prepare_cached(sql)?.execute(params![
                done.person,
                done.agent_id,
                done.kind,
                done.title,
                done.cause,
                done.back,
                done.at,
                done.turn.map(|turn| turn.0)
            ])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Keeps what somebody helping with the server changed, which everybody of the house is told.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn keep_help(&self, kind: &'static str, at: i64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM visit_deeds WHERE at < ?1";
            connection.prepare_cached(sql)?.execute([at - KEPT_FOR])?;
            let sql = "INSERT INTO visit_deeds (kind, at) VALUES (?1, ?2)";
            connection.prepare_cached(sql)?.execute(params![kind, at])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// What was done for a person, the newest first, of one bot or of all.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn deeds(
        &self,
        person: PersonId,
        agent_id: Option<AgentId>,
    ) -> Result<Vec<Deed>, StoreError> {
        self.read(move |connection| {
            Ok(connection
                .prepare_cached(GATHERED)?
                .query_map(params![person, agent_id, SHOWN], read_deed)?
                .collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Takes what takes back one of the person's, which then counts as undone. `None` when there
    /// is nothing left to take back.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn take_back(
        &self,
        person: PersonId,
        seq: i64,
        at: i64,
    ) -> Result<Option<String>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE deeds SET undone_at = ?3
                WHERE seq = ?1 AND person = ?2 AND undone_at IS NULL AND back IS NOT NULL
                RETURNING back";
            Ok(connection
                .prepare_cached(sql)?
                .query_row(params![seq, person, at], |row| row.get(0))
                .optional()?)
        };
        self.writer.write(change).await
    }

    /// One whose undoing failed is left as it was.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn not_taken_back(&self, seq: i64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE deeds SET undone_at = NULL WHERE seq = ?1";
            connection.prepare_cached(sql)?.execute([seq])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}

fn read_deed(row: &Row<'_>) -> rusqlite::Result<Deed> {
    Ok(Deed {
        id: row.get(0)?,
        agent_id: row.get(1)?,
        at: row.get(2)?,
        kind: row.get(3)?,
        title: row.get(4)?,
        cause: row.get(5)?,
        back: Back::from_name(row.get_ref(6)?.as_str()?),
        conversation_id: row.get(7)?,
    })
}
