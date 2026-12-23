//! The notices each person turned off, in whole or in part, and the folders each one keeps their bots
//! in.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::{
    AgentId, ConversationId, FolderId, PersonId, Store, StoreError, access::used,
    arrangement::is_group,
};

/// What a person turns notices off for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MutedKind {
    Bot,
    Group,
}

impl MutedKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Bot => "bot",
            Self::Group => "group",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Muted {
    pub id: String,
    /// When the notices come back. Absent when they do not by themselves.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub until: Option<i64>,
}

/// What a person is told of one bot.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum About {
    /// Everything the person asked to be told, whatever bot it is of.
    #[default]
    All,
    /// Only what waits for them.
    Waiting,
    /// Nothing, as a bot muted for good. A request for permission is told all the same.
    Nothing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Shelved {
    pub id: AgentId,
    pub folder: FolderId,
}

impl Store {
    /// Turns the notices of one bot or group off for a person, or back on. `off` is absent to
    /// turn them on, and otherwise holds until when. Says whether something changed. What is gone
    /// changes nothing.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn mute(
        &self,
        person: PersonId,
        kind: MutedKind,
        id: String,
        off: Option<Option<i64>>,
    ) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let Some(until) = off else {
                let sql = "DELETE FROM mutes WHERE person = ?1 AND id = ?2";
                return Ok(connection.execute(sql, params![person, id])? > 0);
            };
            let known = match kind {
                MutedKind::Bot => is_bot(connection, &person, &id)?,
                MutedKind::Group => is_group(connection, &person, &id)?,
            };
            if !known {
                return Ok(false);
            }
            let sql = "INSERT INTO mutes (person, id, kind, until) VALUES (?1, ?2, ?3, ?4)
                ON CONFLICT (person, id) DO UPDATE SET until = excluded.until, waiting = 0";
            connection.execute(sql, params![person, id, kind.as_str(), until])?;
            Ok(true)
        };
        self.writer.write(change).await
    }

    /// What a person chose to be told of a bot, which a bot muted for a while is nothing of.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn notice_choice(
        &self,
        person: PersonId,
        agent_id: AgentId,
        now: i64,
    ) -> Result<About, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT waiting FROM mutes
                WHERE person = ?1 AND id = ?2 AND (until IS NULL OR until > ?3)";
            let waiting: Option<bool> = connection
                .prepare_cached(sql)?
                .query_row(params![person, agent_id, now], |row| row.get(0))
                .optional()?;
            Ok(match waiting {
                None => About::All,
                Some(true) => About::Waiting,
                Some(false) => About::Nothing,
            })
        })
        .await
    }

    /// Keeps that choice as a muted bot, so that there is one place for what is turned off. Says
    /// whether something changed. A bot the person does not use changes nothing.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_notice_choice(
        &self,
        person: PersonId,
        agent_id: AgentId,
        about: About,
    ) -> Result<bool, StoreError> {
        if about == About::All {
            return self
                .mute(person, MutedKind::Bot, agent_id.to_string(), None)
                .await;
        }
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO mutes (person, id, kind, waiting)
                SELECT ?1, a.id, 'bot', ?3 FROM agents a WHERE a.id = ?2 AND a.removed_at IS NULL
                ON CONFLICT (person, id) DO UPDATE SET until = NULL, waiting = excluded.waiting";
            let values = params![person, agent_id, about == About::Waiting];
            Ok(connection.execute(sql, values)? > 0)
        };
        self.writer.write(change).await
    }

    /// Whether a person turned off the notices of what happened at `now`: by the bot that did it,
    /// by the group it happened in, or by the bot a conversation is with alone. `answered`: it tells
    /// no more than that a bot answered, which is all that who wants only what waits for them
    /// turned off.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn is_muted(
        &self,
        person: PersonId,
        agent_id: Option<AgentId>,
        conversation_id: Option<ConversationId>,
        answered: bool,
        now: i64,
    ) -> Result<bool, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM mutes m
                WHERE m.person = ?1 AND (m.until IS NULL OR m.until > ?4) AND (?5 OR NOT m.waiting) AND (
                    m.id = ?3 AND m.kind = 'group'
                    OR m.kind = 'bot' AND (m.id = ?2 OR m.id IN (SELECT p.agent_id
                        FROM participants p WHERE p.conversation_id = ?3
                            AND (SELECT count(*) FROM participants q
                                WHERE q.conversation_id = ?3) = 1))))";
            let values = params![person, agent_id, conversation_id, now, answered];
            Ok(connection
                .prepare_cached(sql)?
                .query_row(values, |row| row.get(0))?)
        })
        .await
    }

    /// Keeps a bot of a person in a folder, or out of every one. The main bot stays on top of the
    /// list, out of them all, and a bot or a folder that is gone changes nothing. Says whether
    /// something changed.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn shelve(
        &self,
        person: PersonId,
        agent_id: AgentId,
        folder_id: Option<FolderId>,
    ) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let Some(folder_id) = folder_id else {
                let sql = "DELETE FROM bot_folders WHERE person = ?1 AND agent_id = ?2";
                return Ok(connection.execute(sql, params![person, agent_id])? > 0);
            };
            let sql = "INSERT INTO bot_folders (person, agent_id, folder_id)
                SELECT ?1, a.id, f.id FROM agents a, conversation_folders f
                WHERE a.id = ?2 AND f.id = ?3 AND a.removed_at IS NULL AND a.id IS NOT
                    (SELECT assistant_id FROM preferences WHERE person_id = ?1)
                ON CONFLICT (person, agent_id) DO UPDATE SET folder_id = excluded.folder_id
                    WHERE folder_id <> excluded.folder_id";
            let values = params![person, agent_id, folder_id];
            Ok(connection.execute(sql, values)? > 0)
        };
        self.writer.write(change).await
    }
}

/// A bot the person uses.
fn is_bot(connection: &Connection, person: &PersonId, id: &str) -> rusqlite::Result<bool> {
    let used = used("a", "?2");
    let sql = format!(
        "SELECT EXISTS (SELECT 1 FROM agents a WHERE a.id = ?1 AND a.removed_at IS NULL AND {used})"
    );
    connection.query_row(&sql, params![id, person], |row| row.get(0))
}

pub(crate) fn muted(connection: &Connection, person: &PersonId) -> rusqlite::Result<Vec<Muted>> {
    // Who is still told what waits for them is not shown as muted.
    let sql = "SELECT id, until FROM mutes WHERE person = ?1 AND NOT waiting ORDER BY id";
    let mut query = connection.prepare_cached(sql)?;
    let muted = query.query_map([person], |row| {
        Ok(Muted {
            id: row.get(0)?,
            until: row.get(1)?,
        })
    })?;
    muted.collect()
}

pub(crate) fn shelved(
    connection: &Connection,
    person: &PersonId,
) -> rusqlite::Result<Vec<Shelved>> {
    let sql = "SELECT agent_id, folder_id FROM bot_folders WHERE person = ?1 ORDER BY agent_id";
    let mut query = connection.prepare_cached(sql)?;
    let shelved = query.query_map([person], |row| {
        Ok(Shelved {
            id: row.get(0)?,
            folder: row.get(1)?,
        })
    })?;
    shelved.collect()
}
