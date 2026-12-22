//! What the whole workspace is told of: how much each project is used, and when each agent last
//! worked.

use rusqlite::{Connection, params};

use crate::{AgentId, Project, ProjectId, Store, StoreError};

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
    pub async fn project_uses(&self) -> Result<Vec<ProjectUse>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT p.id, p.name, p.path, count(c.id),
                    max(p.used_at, ifnull(max(c.updated_at), 0))
                FROM projects p LEFT JOIN conversations c
                    ON c.project_id = p.id AND c.removed_at IS NULL
                GROUP BY p.id ORDER BY p.name COLLATE NOCASE, p.path";
            let mut query = connection.prepare_cached(sql)?;
            let uses = query.query_map([], |row| {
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
