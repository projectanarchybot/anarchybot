//! What a look over the skills of the team found: one nobody used for months, one that no bot
//! uses, two that say nearly the same. What the person dismisses is not put to them again.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;

use crate::{
    FindingId, SkillDraft, SkillFindingKind, SkillId, Store, StoreError, skill_files,
    skills::write_skill,
};

/// A skill as a look over them reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookedSkill {
    pub id: SkillId,
    pub name: String,
    pub about: String,
    pub text: String,
    /// When it was last read by a bot, or else last changed.
    pub used_at: i64,
    /// Whether some bot has it.
    pub held: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillFinding {
    pub id: FindingId,
    pub kind: SkillFindingKind,
    pub skill_id: SkillId,
    /// The second of two that say nearly the same.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub other_id: Option<SkillId>,
}

/// What a look found, about to be kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSkillFinding {
    pub kind: SkillFindingKind,
    pub one: SkillId,
    pub other: Option<SkillId>,
}

/// The two skills of a finding that are joined into the first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinedSkill {
    pub name: String,
    pub about: String,
    pub text: String,
    /// The version of the first that the joined text was written from.
    pub version: u32,
}

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn looked_skills(&self) -> Result<Vec<LookedSkill>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT s.id, s.name, s.about, s.text,
                    max(ifnull(s.used_at, 0), s.changed_at),
                    s.everyone OR EXISTS (SELECT 1 FROM skill_agents WHERE skill_id = s.id)
                FROM skills s ORDER BY s.name_key";
            let skills = connection
                .prepare_cached(sql)?
                .query_map([], |row| {
                    Ok(LookedSkill {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        about: row.get(2)?,
                        text: row.get(3)?,
                        used_at: row.get(4)?,
                        held: row.get(5)?,
                    })
                })?
                .collect::<rusqlite::Result<_>>()?;
            Ok(skills)
        })
        .await
    }

    /// When the skills were last looked over.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn skills_tidied_at(&self) -> Result<Option<i64>, StoreError> {
        self.read(|connection| {
            Ok(connection
                .prepare_cached("SELECT at FROM skill_tidying")?
                .query_row([], |row| row.get(0))
                .optional()?)
        })
        .await
    }

    /// Keeps what a look found at `at`. What it no longer finds goes away, unless the person
    /// dismissed it: that stays, so that it is not found anew.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn put_skill_findings(
        &self,
        found: Vec<NewSkillFinding>,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("DELETE FROM skill_findings WHERE NOT dismissed", [])?;
            let sql = "INSERT OR IGNORE INTO skill_findings (id, kind, one, other)
                VALUES (?1, ?2, ?3, ?4)";
            let mut insert = connection.prepare_cached(sql)?;
            for one in &found {
                insert.execute(params![FindingId::random(), one.kind, one.one, one.other])?;
            }
            let sql = "INSERT INTO skill_tidying (one, at) VALUES (1, ?1)
                ON CONFLICT (one) DO UPDATE SET at = excluded.at";
            connection.execute(sql, [at])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// What waits for the person to say. One that stopped being true since the look, because a
    /// bot used the skill or took it, is not shown.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn skill_findings(
        &self,
        unused_before: i64,
    ) -> Result<Vec<SkillFinding>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT f.id, f.kind, f.one, f.other FROM skill_findings f
                JOIN skills s ON s.id = f.one
                WHERE NOT f.dismissed
                    AND (f.kind <> 'unused' OR max(ifnull(s.used_at, 0), s.changed_at) < ?1)
                    AND (f.kind <> 'orphan'
                        OR NOT s.everyone AND NOT EXISTS (SELECT 1 FROM skill_agents WHERE skill_id = s.id))
                ORDER BY s.name_key, f.kind";
            let findings = connection
                .prepare_cached(sql)?
                .query_map([unused_before], read_finding)?
                .collect::<rusqlite::Result<_>>()?;
            Ok(findings)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when there is no such finding.
    pub async fn skill_finding(&self, id: FindingId) -> Result<SkillFinding, StoreError> {
        self.read(move |connection| finding(connection, &id)).await
    }

    /// Leaves things as they are, and does not ask again.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn dismiss_skill_finding(&self, id: FindingId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE skill_findings SET dismissed = 1 WHERE id = ?1";
            connection.execute(sql, [&id])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Puts the joined text in the first skill, gives it to whoever had either, and takes the
    /// second away.
    ///
    /// # Errors
    ///
    /// Fails with [`StoreError::Changed`] when the first changed since the text was written, and
    /// when there are no longer two skills to join.
    pub async fn join_skills(
        &self,
        id: FindingId,
        joined: JoinedSkill,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let found = finding(connection, &id)?;
            let Some(other) = found.other_id else {
                return Err(StoreError::NotFound("finding"));
            };
            let sql = "SELECT icon, color FROM skills WHERE id = ?1";
            let (icon, color) = connection
                .query_row(sql, [&found.skill_id], |row| Ok((row.get(0)?, row.get(1)?)))?;
            let files = skill_files::of_both(connection, &found.skill_id, &other)?;
            let draft = SkillDraft {
                id: found.skill_id.clone(),
                name: joined.name,
                about: joined.about,
                text: joined.text,
                icon,
                color,
                version: joined.version,
                agent_ids: Vec::new(),
                files: Some(files),
            };
            let sql = "INSERT OR IGNORE INTO skill_agents (skill_id, agent_id)
                SELECT ?1, agent_id FROM skill_agents WHERE skill_id = ?2";
            connection.execute(sql, params![found.skill_id, other])?;
            let sql = "UPDATE skills SET everyone = 1 WHERE id = ?1
                AND (SELECT everyone FROM skills WHERE id = ?2)";
            connection.execute(sql, params![found.skill_id, other])?;
            connection.execute("DELETE FROM skills WHERE id = ?1", [&other])?;
            // After the second is gone, the first may take its name.
            write_skill(connection, &draft, None, at)
        };
        self.writer.write(change).await
    }
}

fn finding(connection: &Connection, id: &FindingId) -> Result<SkillFinding, StoreError> {
    let sql = "SELECT id, kind, one, other FROM skill_findings WHERE id = ?1 AND NOT dismissed";
    connection
        .prepare_cached(sql)?
        .query_row([id], read_finding)
        .optional()?
        .ok_or(StoreError::NotFound("finding"))
}

fn read_finding(row: &Row<'_>) -> rusqlite::Result<SkillFinding> {
    Ok(SkillFinding {
        id: row.get(0)?,
        kind: row.get(1)?,
        skill_id: row.get(2)?,
        other_id: row.get(3)?,
    })
}
