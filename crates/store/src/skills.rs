//! The skills of the team, their versions, which agents use each, and what an agent suggests.
//!
//! As with the pages of the memory, a change says which version it was written from, and one
//! written from an older version is refused. Unlike them, what an agent writes is always kept
//! apart until the person says yes.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use crate::{
    AgentId, Color, ConversationId, PersonId, ProposalId, Sight, SkillFile, SkillFileId, SkillIcon,
    SkillId, Store, StoreError,
    access::{SEEN, seen},
    agents::joined_ids,
    memory::{KEPT_VERSIONS, title_key},
    proposals::make_room,
    skill_files,
    skill_users::write_users,
};

/// Skills the team may have.
const MOST_SKILLS: u32 = 100;

/// A skill as the person saves it.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillDraft {
    pub id: SkillId,
    pub name: String,
    pub about: String,
    pub text: String,
    pub icon: SkillIcon,
    pub color: Color,
    /// The version it was written from, 0 for a new skill.
    pub version: u32,
    /// Who uses it from now on.
    pub agent_ids: Vec<AgentId>,
    /// The files it goes with from now on. Absent: those it has.
    #[serde(default)]
    pub files: Option<Vec<SkillFileId>>,
}

/// A skill as the list shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillCard {
    pub id: SkillId,
    pub name: String,
    pub about: String,
    pub icon: SkillIcon,
    pub color: Color,
    pub version: u32,
    pub uses: u32,
    /// When a bot last read it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub used_at: Option<i64>,
    pub agent_ids: Vec<AgentId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Skill {
    #[serde(flatten)]
    pub card: SkillCard,
    pub text: String,
    pub files: Vec<SkillFile>,
    /// Who wrote this version.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<AgentId>,
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillVersion {
    pub version: u32,
    pub name: String,
    pub about: String,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<AgentId>,
    pub at: i64,
}

/// What an agent suggests: a new skill, or a change of one of its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillProposal {
    pub id: ProposalId,
    pub agent_id: AgentId,
    pub at: i64,
    /// The skill it changes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skill_id: Option<SkillId>,
    pub name: String,
    pub about: String,
    pub text: String,
    pub reason: String,
    /// The skill changed after this was written.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub stale: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct SkillsOverview {
    pub skills: Vec<SkillCard>,
    pub proposals: Vec<SkillProposal>,
}

/// A skill an agent wants to write.
#[derive(Debug, Clone)]
pub struct ProposedSkill {
    pub name: String,
    pub about: String,
    pub text: String,
    pub reason: String,
    /// The one who sees it. Absent: whoever sees the conversation it was proposed in.
    pub only: Option<PersonId>,
}

/// What an agent is told of one of its skills.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentSkill {
    pub id: SkillId,
    pub name: String,
    pub about: String,
}

/// The columns of a card, for `read_card`.
const CARD: &str = "s.id, s.name, s.about, s.icon, s.color, s.version, s.uses,
    CASE WHEN s.everyone
        THEN (SELECT group_concat(id ORDER BY id) FROM agents WHERE removed_at IS NULL)
        ELSE (SELECT group_concat(agent_id ORDER BY agent_id) FROM skill_agents
            WHERE skill_id = s.id)
    END, s.used_at";

/// Whether the bot `?1` uses the skill `s`.
const USED_BY: &str = "(s.everyone
    OR EXISTS (SELECT 1 FROM skill_agents a WHERE a.skill_id = s.id AND a.agent_id = ?1))";

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn skills(&self, sight: Sight) -> Result<SkillsOverview, StoreError> {
        self.read(move |connection| {
            let sql = format!("SELECT {CARD} FROM skills s ORDER BY s.name_key");
            let skills = connection
                .prepare_cached(&sql)?
                .query_map([], read_card)?
                .collect::<Result<_, _>>()?;
            let seen = seen("p", 1);
            let sql = format!(
                "SELECT p.id, p.agent_id, p.at, p.skill_id, p.name, p.about, p.text,
                    p.reason, p.skill_id IS NOT NULL AND p.base_version != s.version
                FROM skill_proposals p LEFT JOIN skills s ON s.id = p.skill_id WHERE {seen}
                ORDER BY p.at, p.id"
            );
            let proposals = connection
                .prepare_cached(&sql)?
                .query_map([sight], read_proposal)?
                .collect::<Result<_, _>>()?;
            Ok(SkillsOverview { skills, proposals })
        })
        .await
    }

    /// How many suggestions wait for the person.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn skill_proposals_waiting(&self, sight: Sight) -> Result<u32, StoreError> {
        self.read(move |connection| {
            let sql = format!("SELECT count(*) FROM skill_proposals WHERE {SEEN}");
            Ok(connection
                .prepare_cached(&sql)?
                .query_row([sight], |row| row.get(0))?)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when there is no such skill.
    pub async fn skill(&self, id: SkillId) -> Result<Skill, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "SELECT {CARD}, s.text, s.agent_id, s.changed_at, s.files
                FROM skills s WHERE s.id = ?1"
            );
            let found = connection
                .prepare_cached(&sql)?
                .query_row([id], |row| {
                    let files: String = row.get(12)?;
                    Ok(Skill {
                        card: read_card(row)?,
                        text: row.get(9)?,
                        files: skill_files::described(connection, &files)?,
                        agent_id: row.get(10)?,
                        at: row.get(11)?,
                    })
                })
                .optional()?;
            found.ok_or(StoreError::NotFound("skill"))
        })
        .await
    }

    /// Creates a skill, or changes one, and says who uses it. What it says becomes another version
    /// only when it differs. `answers` is the suggestion the person is accepting with it, changed
    /// or not.
    ///
    /// # Errors
    ///
    /// Fails with [`StoreError::Changed`] when the skill is no longer at the version the draft was
    /// written from, with [`StoreError::Taken`] when another skill has the name, with
    /// [`StoreError::NoRoom`] when there are too many, and when there is no such skill.
    pub async fn save_skill(
        &self,
        draft: SkillDraft,
        answers: Option<ProposalId>,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let mut author = None;
            if let Some(proposal) = &answers {
                // Accepted as it was suggested, it is of who suggested it.
                let sql = "SELECT agent_id FROM skill_proposals
                    WHERE id = ?1 AND name = ?2 AND about = ?3 AND text = ?4";
                let SkillDraft {
                    name, about, text, ..
                } = &draft;
                author = connection
                    .query_row(sql, params![proposal, name, about, text], |row| row.get(0))
                    .optional()?;
            }
            write_skill(connection, &draft, author.as_ref(), at)?;
            write_users(connection, &draft.id, &draft.agent_ids)?;
            // A bot taken out here takes the skill from being everybody's.
            let chosen =
                serde_json::Value::from_iter(draft.agent_ids.iter().map(ToString::to_string));
            let sql = "UPDATE skills SET everyone = 0 WHERE id = ?1 AND EXISTS (SELECT 1
                FROM agents WHERE removed_at IS NULL
                    AND id NOT IN (SELECT value FROM json_each(?2)))";
            connection.execute(sql, params![draft.id, chosen.to_string()])?;
            if let Some(proposal) = &answers {
                refuse(connection, proposal)?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Removes a skill with its versions, suggestions, examples and files, if it is still there.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_skill(&self, id: SkillId) -> Result<(), StoreError> {
        let change =
            move |connection: &Connection| Ok(skill_files::remove_with_files(connection, &id)?);
        self.writer.write(change).await
    }

    /// What a skill was before, the latest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn skill_versions(&self, id: SkillId) -> Result<Vec<SkillVersion>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT version, name, about, text, agent_id, changed_at
                FROM skill_versions WHERE skill_id = ?1 ORDER BY version DESC";
            let mut statement = connection.prepare_cached(sql)?;
            let versions = statement.query_map([id], |row| {
                Ok(SkillVersion {
                    version: row.get(0)?,
                    name: row.get(1)?,
                    about: row.get(2)?,
                    text: row.get(3)?,
                    agent_id: row.get(4)?,
                    at: row.get(5)?,
                })
            })?;
            Ok(versions.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Makes a new version equal to an old one. Who uses it stays.
    ///
    /// # Errors
    ///
    /// Fails when there is no such version, or another skill has its name now.
    pub async fn restore_skill(
        &self,
        id: SkillId,
        version: u32,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT v.name, v.about, v.text, v.icon, v.color, s.version, v.files
                FROM skill_versions v JOIN skills s ON s.id = v.skill_id
                WHERE v.skill_id = ?1 AND v.version = ?2";
            let draft = connection
                .query_row(sql, params![id, version], |row| {
                    Ok(SkillDraft {
                        id: id.clone(),
                        name: row.get(0)?,
                        about: row.get(1)?,
                        text: row.get(2)?,
                        icon: row.get(3)?,
                        color: row.get(4)?,
                        version: row.get(5)?,
                        agent_ids: Vec::new(),
                        files: Some(skill_files::file_ids(row, 6)?),
                    })
                })
                .optional()?
                .ok_or(StoreError::NotFound("version"))?;
            write_skill(connection, &draft, None, at)
        };
        self.writer.write(change).await
    }

    /// Lets go of a suggestion, if it still waits.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn refuse_skill_proposal(&self, id: ProposalId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| Ok(refuse(connection, &id)?);
        self.writer.write(change).await
    }

    /// The skills of an agent, by name.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn skills_of(&self, agent_id: AgentId) -> Result<Vec<AgentSkill>, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "SELECT s.id, s.name, s.about FROM skills s WHERE {USED_BY} ORDER BY s.name_key"
            );
            let mut statement = connection.prepare_cached(&sql)?;
            let skills = statement.query_map([agent_id], |row| {
                Ok(AgentSkill {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    about: row.get(2)?,
                })
            })?;
            Ok(skills.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// The text of a skill of this agent, by its name however it is written. `None` when the agent
    /// has no such skill, even if another does.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn skill_of(
        &self,
        agent_id: AgentId,
        name: &str,
    ) -> Result<Option<(SkillId, String)>, StoreError> {
        let key = title_key(name);
        self.read(move |connection| {
            let sql =
                format!("SELECT s.id, s.text FROM skills s WHERE {USED_BY} AND s.name_key = ?2");
            Ok(connection
                .prepare_cached(&sql)?
                .query_row(params![agent_id, key], |row| Ok((row.get(0)?, row.get(1)?)))
                .optional()?)
        })
        .await
    }

    /// Leaves what an agent wrote for the person to say, whoever the agent is. It takes the place
    /// of what the same agent suggested before for the same name.
    ///
    /// # Errors
    ///
    /// Fails with [`StoreError::Taken`] when the name is of a skill the agent does not use, and
    /// with [`StoreError::NoRoom`] when too much already waits.
    pub async fn propose_skill(
        &self,
        agent_id: AgentId,
        conversation_id: ConversationId,
        skill: ProposedSkill,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let key = title_key(&skill.name);
            let sql = "SELECT s.id, s.version, s.name, EXISTS
                    (SELECT 1 FROM skill_agents WHERE skill_id = s.id AND agent_id = ?2)
                FROM skills s WHERE s.name_key = ?1";
            let current = connection
                .query_row(sql, params![key, agent_id], |row| {
                    let id: SkillId = row.get(0)?;
                    let version: u32 = row.get(1)?;
                    let name: String = row.get(2)?;
                    Ok((id, version, name, row.get::<_, bool>(3)?))
                })
                .optional()?;
            let (skill_id, base, name) = match current {
                Some((.., false)) => return Err(StoreError::Taken),
                Some((id, version, name, true)) => (Some(id), version, name),
                None => (None, 0, skill.name),
            };
            let sql = "DELETE FROM skill_proposals WHERE agent_id = ?1 AND name_key = ?2
                AND owner IS coalesce(?3, (SELECT owner FROM conversations WHERE id = ?4))";
            connection.execute(sql, params![agent_id, key, skill.only, conversation_id])?;
            make_room(connection, "skill_proposals", Some(&agent_id))?;
            // Who sees the conversation it was proposed in sees it.
            let sql = "INSERT INTO skill_proposals
                    (id, agent_id, at, skill_id, base_version, name, name_key, about, text, reason,
                    owner)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10,
                    coalesce(?12, (SELECT owner FROM conversations WHERE id = ?11)))";
            connection.execute(
                sql,
                params![
                    ProposalId::random(),
                    agent_id,
                    at,
                    skill_id,
                    base,
                    name,
                    key,
                    skill.about,
                    skill.text,
                    skill.reason,
                    conversation_id,
                    skill.only
                ],
            )?;
            Ok(())
        };
        self.writer.write(change).await
    }
}

/// Saves what a skill says, keeping what it was before. Saving what it already is changes nothing,
/// so that sending a change again after a lost answer is harmless.
pub(crate) fn write_skill(
    connection: &Connection,
    draft: &SkillDraft,
    author: Option<&AgentId>,
    at: i64,
) -> Result<(), StoreError> {
    let SkillDraft {
        id,
        name,
        about,
        text,
        icon,
        color,
        version,
        files,
        ..
    } = draft;
    let sql = "SELECT version, name = ?2 AND about = ?3 AND text = ?4 AND icon = ?5
            AND color = ?6, files
        FROM skills WHERE id = ?1";
    let current: Option<(u32, bool, String)> = connection
        .query_row(sql, params![id, name, about, text, icon, color], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })
        .optional()?;
    let held = current.as_ref().map_or("[]", |(.., files)| files.as_str());
    let files = match files {
        Some(ids) => skill_files::column(connection, ids)?,
        None => held.to_owned(),
    };
    let same_files = files == held;
    let next = match current {
        None if *version == 0 => {
            let sql = "SELECT count(*) >= ?1 FROM skills";
            if connection.query_row(sql, [MOST_SKILLS], |row| row.get(0))? {
                return Err(StoreError::NoRoom("skills"));
            }
            1
        }
        None => return Err(StoreError::NotFound("skill")),
        Some((_, true, _)) if same_files => return Ok(()),
        Some((current, ..)) if current != *version => return Err(StoreError::Changed),
        Some((current, ..)) => {
            let sql = "INSERT INTO skill_versions
                SELECT id, version, name, about, text, icon, color, agent_id, changed_at, files
                FROM skills WHERE id = ?1";
            connection.execute(sql, [id])?;
            let sql = "DELETE FROM skill_versions WHERE skill_id = ?1 AND version <= ?2";
            connection.execute(sql, params![id, current.saturating_sub(KEPT_VERSIONS)])?;
            current + 1
        }
    };
    let sql = "INSERT INTO skills (id, name, name_key, about, text, icon, color, version,
            agent_id, changed_at, files)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
        ON CONFLICT (id) DO UPDATE SET name = ?2, name_key = ?3, about = ?4, text = ?5,
            icon = ?6, color = ?7, version = ?8, agent_id = ?9, changed_at = ?10, files = ?11";
    let key = title_key(name);
    connection.execute(
        sql,
        params![
            id, name, key, about, text, icon, color, next, author, at, files
        ],
    )?;
    Ok(())
}

fn refuse(connection: &Connection, id: &ProposalId) -> rusqlite::Result<()> {
    connection.execute("DELETE FROM skill_proposals WHERE id = ?1", [id])?;
    Ok(())
}

fn read_card(row: &Row<'_>) -> rusqlite::Result<SkillCard> {
    Ok(SkillCard {
        id: row.get(0)?,
        name: row.get(1)?,
        about: row.get(2)?,
        icon: row.get(3)?,
        color: row.get(4)?,
        version: row.get(5)?,
        uses: row.get(6)?,
        agent_ids: joined_ids(row, 7)?,
        used_at: row.get(8)?,
    })
}

fn read_proposal(row: &Row<'_>) -> rusqlite::Result<SkillProposal> {
    Ok(SkillProposal {
        id: row.get(0)?,
        agent_id: row.get(1)?,
        at: row.get(2)?,
        skill_id: row.get(3)?,
        name: row.get(4)?,
        about: row.get(5)?,
        text: row.get(6)?,
        reason: row.get(7)?,
        stale: row.get(8)?,
    })
}
