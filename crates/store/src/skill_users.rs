//! Which bots use a skill, one by one or all of them, and how often each did.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::{AgentId, SkillId, Store, StoreError};

/// The month a use is counted in, as SQLite says it.
const MONTH: &str = "strftime('%Y-%m', 'now')";

/// How one bot used a skill.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillUse {
    pub agent_id: AgentId,
    /// This month.
    pub uses: u32,
    /// The last time, of any month.
    pub used_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkillUsers {
    /// Every bot uses it, the ones to come too.
    pub everyone: bool,
    /// The most used first.
    pub used: Vec<SkillUse>,
}

impl Store {
    /// # Errors
    ///
    /// Fails when there is no such skill.
    pub async fn skill_users(&self, id: SkillId) -> Result<SkillUsers, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT everyone FROM skills WHERE id = ?1";
            let everyone = connection
                .query_row(sql, [&id], |row| row.get(0))
                .optional()?
                .ok_or(StoreError::NotFound("skill"))?;
            let sql = format!(
                "SELECT agent_id, sum(CASE WHEN month = {MONTH} THEN uses ELSE 0 END) AS uses,
                    max(used_at)
                FROM skill_uses WHERE skill_id = ?1 GROUP BY agent_id
                ORDER BY uses DESC, max(used_at) DESC"
            );
            let used = connection
                .prepare_cached(&sql)?
                .query_map([&id], |row| {
                    Ok(SkillUse {
                        agent_id: row.get(0)?,
                        uses: row.get(1)?,
                        used_at: row.get(2)?,
                    })
                })?
                .collect::<Result<_, _>>()?;
            Ok(SkillUsers { everyone, used })
        })
        .await
    }

    /// Says who uses a skill from now on. Its text stays at the version it is.
    ///
    /// # Errors
    ///
    /// Fails when there is no such skill.
    pub async fn share_skill(
        &self,
        id: SkillId,
        agent_ids: Vec<AgentId>,
        everyone: bool,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE skills SET everyone = ?2 WHERE id = ?1";
            if connection.execute(sql, params![id, everyone])? == 0 {
                return Err(StoreError::NotFound("skill"));
            }
            write_users(connection, &id, &agent_ids)?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Notes that a turn of a bot read a skill.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn count_skill_use(&self, id: SkillId, agent_id: AgentId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let now = "CAST(unixepoch('subsec') * 1000 AS INTEGER)";
            let sql = format!("UPDATE skills SET uses = uses + 1, used_at = {now} WHERE id = ?1");
            if connection.execute(&sql, [&id])? == 0 {
                return Ok(());
            }
            let sql = format!(
                "INSERT INTO skill_uses (skill_id, agent_id, month, uses, used_at)
                VALUES (?1, ?2, {MONTH}, 1, {now})
                ON CONFLICT (skill_id, agent_id, month)
                DO UPDATE SET uses = uses + 1, used_at = excluded.used_at"
            );
            connection.execute(&sql, params![id, agent_id])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}

/// Makes the bots that use a skill these. One that was removed is left out.
pub(crate) fn write_users(
    connection: &Connection,
    id: &SkillId,
    agent_ids: &[AgentId],
) -> rusqlite::Result<()> {
    connection.execute("DELETE FROM skill_agents WHERE skill_id = ?1", [id])?;
    let sql = "INSERT OR IGNORE INTO skill_agents (skill_id, agent_id)
        SELECT ?1, id FROM agents WHERE id = ?2 AND removed_at IS NULL";
    let mut insert = connection.prepare_cached(sql)?;
    for agent_id in agent_ids {
        insert.execute(params![id, agent_id])?;
    }
    Ok(())
}
