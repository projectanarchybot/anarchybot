//! What a person lets each bot do without asking, and the rules they wrote in their own words.

use std::collections::{BTreeMap, HashMap};

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::{AgentId, ConnectorId, PersonId, ServiceLevel, Store, StoreError, items};

/// A kind of thing a bot does for the person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Area {
    Calendar,
    Mail,
    /// Talking to other people in their name.
    Messages,
    /// Buying and booking.
    Purchases,
    Files,
}

impl Area {
    /// As it is written.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Calendar => "calendar",
            Self::Mail => "mail",
            Self::Messages => "messages",
            Self::Purchases => "purchases",
            Self::Files => "files",
        }
    }
}

/// How far a bot goes in one area, from the least to the most.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Level {
    /// Changes nothing.
    Looks,
    /// Leaves it ready and waits for a yes.
    Prepares,
    /// Does it and tells afterwards.
    Does,
}

/// What a bot may do with the tools of a connected app, from the least to the most.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Reach {
    Reads,
    /// Changes, and never erases.
    Changes,
    All,
}

/// Only what someone chose. What is absent is as the level of the bot says.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Trust {
    pub areas: BTreeMap<Area, Level>,
    /// The only sites it may open. Absent: any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sites: Option<Vec<String>>,
    pub apps: HashMap<ConnectorId, Reach>,
    /// What was chosen of each linked app on its page. Kept with what the bot uses, not here.
    #[serde(skip)]
    pub services: HashMap<ConnectorId, ServiceLevel>,
    /// The tools of each app the person marked as spending credits, or not.
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    pub spends: HashMap<ConnectorId, BTreeMap<String, bool>>,
}

/// Something a person asked of all the bots, in their words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    pub id: String,
    pub text: String,
}

/// Rules a person may keep: all of them go with what each bot is told.
const MOST_RULES: u32 = 20;

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be read, or what is kept cannot.
    pub async fn trust(&self, agent_id: AgentId) -> Result<Trust, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT data FROM trust WHERE agent_id = ?1";
            let kept = connection
                .prepare_cached(sql)?
                .query_row([&agent_id], |row| items::json::<Trust>(row, 0))
                .optional()?;
            let mut trust = kept.flatten().unwrap_or_default();
            let sql = "SELECT connector_id, level FROM agent_connectors
                WHERE agent_id = ?1 AND level IS NOT NULL";
            let mut query = connection.prepare_cached(sql)?;
            let chosen = query.query_map([&agent_id], |row| Ok((row.get(0)?, row.get(1)?)))?;
            trust.services = chosen.collect::<rusqlite::Result<_>>()?;
            Ok(trust)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when there is no such agent, or the database cannot be written.
    pub async fn set_trust(&self, agent_id: AgentId, trust: Trust) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM agents WHERE id = ?1 AND removed_at IS NULL)";
            if !connection.query_row(sql, [&agent_id], |row| row.get(0))? {
                return Err(StoreError::NotFound("agent"));
            }
            let sql = "INSERT INTO trust (agent_id, data) VALUES (?1, ?2)
                ON CONFLICT (agent_id) DO UPDATE SET data = ?2";
            connection.execute(sql, params![agent_id, items::written(&trust)])?;
            // A Codex thread keeps what it was allowed when it began.
            let sql = "DELETE FROM sessions WHERE agent_id = ?1 AND engine = 'codex'";
            connection.execute(sql, [&agent_id])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The rules of a person, the oldest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn rules(&self, person: PersonId) -> Result<Vec<Rule>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT id, text FROM rules WHERE person = ?1 ORDER BY at, id";
            Ok(connection
                .prepare_cached(sql)?
                .query_map([&person], |row| {
                    Ok(Rule {
                        id: row.get(0)?,
                        text: row.get(1)?,
                    })
                })?
                .collect::<Result<_, _>>()?)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the person already has as many as they may, or the database cannot be written.
    pub async fn add_rule(
        &self,
        person: PersonId,
        id: String,
        text: String,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO rules (id, person, text, at)
                SELECT ?1, ?2, ?3, ?4
                WHERE (SELECT count(*) FROM rules WHERE person = ?2) < ?5";
            let added = connection.execute(sql, params![id, person, text, at, MOST_RULES])?;
            if added == 0 {
                return Err(StoreError::Refused("there are too many rules".to_owned()));
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the person has no such rule, or the database cannot be written.
    pub async fn remove_rule(&self, person: PersonId, id: String) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM rules WHERE id = ?1 AND person = ?2";
            match connection.execute(sql, params![id, person])? {
                0 => Err(StoreError::NotFound("rule")),
                _ => Ok(()),
            }
        };
        self.writer.write(change).await
    }
}
