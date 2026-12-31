//! What the whole workspace is told of: how much each project is used, and when each agent last
//! worked.

use rusqlite::{Connection, params};
use serde::Serialize;

use crate::{
    AgentId, ConversationId, FirstSteps, HelpOffer, PersonId, Project, ProjectId, Sight, Stopped,
    Store, StoreError, WeekNumber, access::seen,
};

/// How many of each thing the first screen lists.
const SHOWN_AT_HOME: u32 = 3;

/// What the first screen shows that the workspace does not already say.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Home {
    /// What the person's assistant calls them. Empty for no name.
    pub calls_me: String,
    /// The conversations where a bot last finished, the latest first.
    pub ready: Vec<Ready>,
    /// The routines next in line, the soonest first.
    pub coming: Vec<Coming>,
    /// The question about keeping the routines on, while it waits for an answer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub away: Option<Away>,
    /// What the main bot offers to help with.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<HelpOffer>,
    /// A linked app that waits for them to sign in again.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stopped: Option<Stopped>,
    /// What makes their week a good one.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub week: Vec<WeekNumber>,
    /// The card of the first steps, while the person has it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_steps: Option<FirstSteps>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Away {
    /// How long nobody had come when it was asked.
    pub days: i64,
    /// How many of the person's routines are on.
    pub routines: u32,
    /// When they pause for lack of an answer.
    pub pauses_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ready {
    pub conversation_id: ConversationId,
    pub title: String,
    pub agent_id: AgentId,
    pub at: i64,
    /// That bot changed files in it, so what is ready has a file to show.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub files: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Coming {
    pub agent_id: AgentId,
    pub name: String,
    pub at: i64,
}

/// A project and how it has been used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectUse {
    pub project: Project,
    pub conversations: u32,
    /// When it was last chosen or had something written in it.
    pub used_at: i64,
}

impl Store {
    /// Every project, by name.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn project_uses(&self, sight: Sight) -> Result<Vec<ProjectUse>, StoreError> {
        self.read(move |connection| {
            let seen = seen("c", 1);
            let sql = format!(
                "SELECT p.id, p.name, p.path, count(c.id),
                    max(p.used_at, ifnull(max(c.updated_at), 0))
                FROM projects p LEFT JOIN conversations c
                    ON c.project_id = p.id AND c.removed_at IS NULL AND c.unkept_of IS NULL
                        AND c.app_key IS NULL AND {seen}
                GROUP BY p.id ORDER BY p.name COLLATE NOCASE, p.path"
            );
            let mut query = connection.prepare_cached(&sql)?;
            let uses = query.query_map([sight], |row| {
                Ok(ProjectUse {
                    project: Project {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        path: row.get(2)?,
                    },
                    conversations: row.get(3)?,
                    used_at: row.get(4)?,
                })
            })?;
            Ok(uses.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// The first screen of a person in a project, read in one go.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn home(
        &self,
        project_id: ProjectId,
        person_id: PersonId,
    ) -> Result<Home, StoreError> {
        let calls_me = self.persona(person_id.clone()).await?.calls_me;
        self.read(move |connection| {
            let seen_conversation = seen("c", 3);
            let sql = format!(
                "SELECT c.id, c.title, t.agent_id, t.ended_at, EXISTS (
                    SELECT 1 FROM changes k
                    WHERE k.conversation_id = c.id AND k.agent_id = t.agent_id)
                FROM conversations c JOIN turns t ON t.id = (
                    SELECT id FROM turns WHERE conversation_id = c.id AND state = 'done'
                    ORDER BY ended_at DESC, id DESC LIMIT 1)
                WHERE c.project_id = ?1 AND c.removed_at IS NULL AND c.unkept_of IS NULL
                    AND c.app_key IS NULL AND {seen_conversation}
                ORDER BY t.ended_at DESC LIMIT ?2"
            );
            let mut query = connection.prepare_cached(&sql)?;
            let ready = query.query_map(params![project_id, SHOWN_AT_HOME, person_id], |row| {
                Ok(Ready {
                    conversation_id: row.get(0)?,
                    title: row.get(1)?,
                    agent_id: row.get(2)?,
                    at: row.get(3)?,
                    files: row.get(4)?,
                })
            })?;
            let ready = ready.collect::<Result<_, _>>()?;
            let seen_routine = seen("r", 3);
            let sql = format!(
                "SELECT agent_id, name, next_at FROM routines r
                WHERE project_id = ?1 AND enabled AND next_at IS NOT NULL AND {seen_routine}
                ORDER BY next_at, id LIMIT ?2"
            );
            let mut query = connection.prepare_cached(&sql)?;
            let coming = query.query_map(params![project_id, SHOWN_AT_HOME, person_id], |row| {
                Ok(Coming {
                    agent_id: row.get(0)?,
                    name: row.get(1)?,
                    at: row.get(2)?,
                })
            })?;
            Ok(Home {
                calls_me,
                ready,
                coming: coming.collect::<Result<_, _>>()?,
                away: None,
                help: None,
                stopped: None,
                week: Vec::new(),
                first_steps: None,
            })
        })
        .await
    }

    /// Notes that a project was chosen.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn use_project(&self, id: ProjectId, at: i64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE projects SET used_at = ?2 WHERE id = ?1";
            connection.execute(sql, params![id, at])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// When the latest turn of each agent ended, for the ones that ever had a turn end.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn last_turn_ends(&self) -> Result<Vec<(AgentId, i64)>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT id, ended FROM (
                    SELECT id, (SELECT max(ended_at) FROM turns WHERE agent_id = agents.id) AS ended
                    FROM agents)
                WHERE ended IS NOT NULL";
            let mut query = connection.prepare_cached(sql)?;
            let ends = query.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
            Ok(ends.collect::<Result<_, _>>()?)
        })
        .await
    }
}
