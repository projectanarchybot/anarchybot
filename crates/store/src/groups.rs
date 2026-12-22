//! Saved groups of agents. A group only says who to put in a new conversation: nothing that
//! happens to it later reaches the conversations started from it.

use rusqlite::{Connection, Row, params};
use serde::Serialize;

use crate::{AgentId, GroupId, ProjectId, Store, StoreError};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub id: GroupId,
    pub project_id: ProjectId,
    pub name: String,
    /// In the order they were chosen.
    pub agent_ids: Vec<AgentId>,
}

impl Store {
    /// The groups of every project, oldest first. One whose agents were all removed is left out.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn groups(&self) -> Result<Vec<Group>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT g.id, g.project_id, g.name, a.agent_id
                FROM groups g JOIN group_agents a ON a.group_id = g.id
                ORDER BY g.position, a.position";
            let mut query = connection.prepare_cached(sql)?;
            let mut rows = query.query([])?;
            let mut groups: Vec<Group> = Vec::new();
            while let Some(row) = rows.next()? {
                add_member(&mut groups, row)?;
            }
            Ok(groups)
        })
        .await
    }

    /// Creates the group, or changes its name and agents. It stays in its project and place.
    ///
    /// # Errors
    ///
    /// Fails when there is no such project or agent.
    pub async fn put_group(&self, group: Group) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO groups (id, project_id, name, position)
                VALUES (?1, ?2, ?3, (SELECT ifnull(max(position), 0) + 1 FROM groups))
                ON CONFLICT (id) DO UPDATE SET name = excluded.name";
            connection.execute(sql, params![group.id, group.project_id, group.name])?;
            let sql = "DELETE FROM group_agents WHERE group_id = ?1";
            connection.execute(sql, [&group.id])?;
            let sql = "INSERT OR IGNORE INTO group_agents (group_id, agent_id, position)
                VALUES (?1, ?2, ?3)";
            let mut insert = connection.prepare_cached(sql)?;
            for (position, agent_id) in (0_i64..).zip(&group.agent_ids) {
                insert.execute(params![group.id, agent_id, position])?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Removing one that is already gone is harmless.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_group(&self, id: GroupId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("DELETE FROM groups WHERE id = ?1", [&id])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}

/// Rows of a group come together, one for each agent.
fn add_member(groups: &mut Vec<Group>, row: &Row<'_>) -> rusqlite::Result<()> {
    let id: GroupId = row.get(0)?;
    let agent_id = row.get(3)?;
    match groups.last_mut() {
        Some(group) if group.id == id => group.agent_ids.push(agent_id),
        _ => groups.push(Group {
            id,
            project_id: row.get(1)?,
            name: row.get(2)?,
            agent_ids: vec![agent_id],
        }),
    }
    Ok(())
}
