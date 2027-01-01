use std::str::FromStr;

use rusqlite::{Connection, OptionalExtension, Row, Statement, params, types::Type};

use crate::{
    Agent, AgentId, InvalidId, PersonId, Profile, Project, Removal, Store, StoreError, Teamwork,
    Tools, TurnId,
    access::{owner_of_new, used},
    approvals,
    binned::{self, Gone},
    board, items, preferences, routines, teamwork,
};

/// Every agent, or only one.
const SELECT_AGENTS: &str = "SELECT id, name, role, instructions, engine, model, folder, shape,
    color, autonomy, tool_files, tool_commands, tool_web, limit_usd,
    removed_at IS NOT NULL OR retired_at IS NOT NULL,
    (SELECT group_concat(a.connector_id ORDER BY a.connector_id) FROM agent_connectors a
        JOIN connectors c ON c.id = a.connector_id
        WHERE a.agent_id = agents.id AND c.service IS NULL),
    delegates, calls, depth, fallback,
    (SELECT group_concat(id ORDER BY id) FROM skills s WHERE s.everyone OR EXISTS
        (SELECT 1 FROM skill_agents WHERE skill_id = s.id AND agent_id = agents.id)),
    tool_browser, chosen.calls_me, chosen.manner, chosen.length, chosen.remember, chosen.subjects,
    tool_calendar, tool_mail, effort, retired_at IS NOT NULL, paused_until, voice,
    NOT EXISTS (SELECT 1 FROM preferences WHERE person_id = 'owner' AND advanced)
    FROM agents LEFT JOIN preferences AS chosen ON chosen.assistant_id = agents.id
    WHERE ?1 IS NULL OR id = ?1 ORDER BY created_at, id";

impl Store {
    /// # Errors
    ///
    /// Fails with [`StoreError::Taken`] when the folder already is a project.
    pub async fn add_project(&self, project: Project, at: i64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO projects (id, name, path, created_at) VALUES (?1, ?2, ?3, ?4)";
            connection.execute(sql, params![project.id, project.name, project.path, at])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn projects(&self) -> Result<Vec<Project>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT id, name, path FROM projects ORDER BY name COLLATE NOCASE";
            let mut query = connection.prepare_cached(sql)?;
            let projects = query.query_map([], |row| {
                Ok(Project {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    path: row.get(2)?,
                })
            })?;
            Ok(projects.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Creating one that already exists changes nothing. It is `owner`'s: one made by whoever
    /// takes care of the installation is everybody's to use, one of another person is theirs. The first one
    /// a person makes is their main one.
    ///
    /// # Errors
    ///
    /// Fails with [`StoreError::Taken`] when a bot `owner` uses has this name.
    pub async fn create_agent(
        &self,
        id: AgentId,
        profile: Profile,
        owner: Option<PersonId>,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            // One of nobody in particular is looked after by whoever takes care of the installation.
            let named_by = owner.clone().unwrap_or_else(PersonId::owner);
            free_name(connection, &profile.name, &id, &named_by)?;
            if insert_agent(connection, owner.as_ref(), &id, &profile, at)?
                && let Some(owner) = &owner
            {
                first_of(connection, owner, &id)?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Takes effect in the agent's next turn.
    ///
    /// # Errors
    ///
    /// Fails when there is no such agent, or when another one has this name.
    pub async fn update_agent(&self, id: AgentId, profile: Profile) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            // A Codex thread keeps what it was allowed when it began.
            let before = agent(connection, &id).optional()?;
            let sql = "SELECT ifnull(owner, 'owner') FROM agents WHERE id = ?1";
            if let Some(owner) = connection
                .query_row(sql, [&id], |row| row.get(0))
                .optional()?
            {
                free_name(connection, &profile.name, &id, &owner)?;
            }
            let changed = before.is_some_and(|before| {
                let before = before.profile;
                (before.autonomy, &before.tools, &before.folder)
                    != (profile.autonomy, &profile.tools, &profile.folder)
            });
            if changed {
                let sql = "DELETE FROM sessions WHERE agent_id = ?1 AND engine = 'codex'";
                connection.execute(sql, [&id])?;
            }
            let sql = "UPDATE agents SET name = ?1, role = ?2, instructions = ?3, engine = ?4,
                model = ?5, folder = ?6, shape = ?7, color = ?8, autonomy = ?9, tool_files = ?10,
                tool_commands = ?11, tool_web = ?12, limit_usd = ?13, delegates = ?14,
                calls = ?15, depth = ?16, fallback = ?17, tool_browser = ?18,
                tool_calendar = ?19, tool_mail = ?20, effort = ?21, voice = ?22
                WHERE id = ?23 AND removed_at IS NULL";
            let mut update = connection.prepare(sql)?;
            bind_profile(&mut update, &profile)?;
            update.raw_bind_parameter(23, &id)?;
            match update.raw_execute()? {
                0 => Err(StoreError::NotFound("agent")),
                _ => {
                    equip(connection, &id, &profile.tools)?;
                    Ok(keep_from_everyone(connection, &profile.tools)?)
                }
            }
        };
        self.writer.write(change).await
    }

    /// Takes the agent out of every conversation and of the queue. Its messages stay.
    ///
    /// # Errors
    ///
    /// Fails when there is no such agent.
    pub async fn remove_agent(
        &self,
        id: AgentId,
        by: PersonId,
        at: i64,
    ) -> Result<Removal, StoreError> {
        let remove = move |connection: &Connection, id: &AgentId| {
            let sql = "UPDATE agents SET removed_at = ?2 WHERE id = ?1 AND removed_at IS NULL";
            if connection.execute(sql, params![id, at])? == 0 {
                return Err(StoreError::NotFound("agent"));
            }
            let sql = "SELECT conversation_id FROM turns WHERE agent_id = ?1 AND state = 'queued'";
            let mut query = connection.prepare(sql)?;
            let waiting = query.query_map([id], |row| row.get(0))?;
            let left_line = waiting.collect::<Result<_, _>>()?;
            routines::leave_shared(connection, id)?;
            for sql in [
                "DELETE FROM participants WHERE agent_id = ?1",
                "DELETE FROM group_agents WHERE agent_id = ?1",
                "DELETE FROM sessions WHERE agent_id = ?1",
                "DELETE FROM turns WHERE agent_id = ?1 AND state = 'queued'",
                "UPDATE turns SET state = 'stopped' WHERE agent_id = ?1 AND state = 'paused'",
                "DELETE FROM memory_proposals WHERE agent_id = ?1",
                "DELETE FROM skill_agents WHERE agent_id = ?1",
                "DELETE FROM skill_proposals WHERE agent_id = ?1",
                "UPDATE routines SET enabled = 0, off_reason = 'agent', next_at = NULL
                    WHERE agent_id = ?1 AND enabled",
            ] {
                connection.execute(sql, [id])?;
            }
            approvals::cancel(connection, None, id, at)?;
            teamwork::bot_left(connection, id, at)?;
            board::release(connection, id, at)?;
            board::settle(connection, at)?;
            let sql = "SELECT id FROM turns WHERE agent_id = ?1 AND state = 'running'";
            let mut query = connection.prepare(sql)?;
            let running = query.query_map([id], |row| row.get(0).map(TurnId))?;
            Ok(Removal {
                running: running.collect::<Result<_, _>>()?,
                left_line,
            })
        };
        let change = move |connection: &Connection| {
            binned::keeping(connection, Gone::Bot(&id), &by, |connection| {
                remove(connection, &id)
            })
        };
        self.writer.write(change).await
    }

    /// One agent as it is now.
    ///
    /// # Errors
    ///
    /// Fails when there is no such agent.
    pub async fn agent(&self, id: AgentId) -> Result<Agent, StoreError> {
        self.read(move |connection| {
            let found = agent(connection, &id).optional()?;
            found.ok_or(StoreError::NotFound("agent"))
        })
        .await
    }

    /// Every agent, removed ones included, oldest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn agents(&self) -> Result<Vec<Agent>, StoreError> {
        self.read(|connection| {
            let mut query = connection.prepare_cached(SELECT_AGENTS)?;
            let agents = query.query_map([None::<&AgentId>], read_agent)?;
            Ok(agents.collect::<Result<_, _>>()?)
        })
        .await
    }
}

/// The first bot a person makes is their main one, and a server with a bot of somebody is
/// prepared. Asked for in the one write that makes the bot, so that two made at once make one main.
pub(crate) fn first_of(
    connection: &Connection,
    maker: &PersonId,
    id: &AgentId,
) -> rusqlite::Result<()> {
    let sql = "INSERT INTO preferences (person_id, assistant_id) VALUES (?1, ?2)
        ON CONFLICT (person_id) DO UPDATE SET assistant_id = ifnull(assistant_id, ?2)";
    connection.execute(sql, params![maker, id])?;
    connection.execute("UPDATE settings SET preparing = NULL", [])?;
    Ok(())
}

/// Creating one that already exists changes nothing. It is of `owner`, or of everybody for who
/// shares what they make. Says whether it was made now.
pub(crate) fn insert_agent(
    connection: &Connection,
    owner: Option<&PersonId>,
    id: &AgentId,
    profile: &Profile,
    at: i64,
) -> rusqlite::Result<bool> {
    let sql = "INSERT INTO agents
        (name, role, instructions, engine, model, folder, shape, color, autonomy,
            tool_files, tool_commands, tool_web, limit_usd, delegates, calls, depth,
            fallback, tool_browser, tool_calendar, tool_mail, effort, voice, id, created_at, owner,
            audience)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16,
            ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26)
        ON CONFLICT (id) DO NOTHING";
    let mut insert = connection.prepare(sql)?;
    bind_profile(&mut insert, profile)?;
    insert.raw_bind_parameter(23, id)?;
    insert.raw_bind_parameter(24, at)?;
    insert.raw_bind_parameter(25, owner)?;
    let kept = match owner {
        Some(owner) => owner_of_new(connection, owner)?.is_some(),
        None => false,
    };
    insert.raw_bind_parameter(26, if kept { "mine" } else { "everybody" })?;
    let made = insert.raw_execute()? > 0;
    if made {
        equip(connection, id, &profile.tools)?;
    }
    Ok(made)
}

/// A skill that a bot was saved without is no longer of every bot.
fn keep_from_everyone(connection: &Connection, tools: &Tools) -> rusqlite::Result<()> {
    let kept = tools.skills.iter().map(ToString::to_string);
    let kept = items::written(&kept.collect::<Vec<_>>());
    let sql = "UPDATE skills SET everyone = 0
        WHERE everyone AND id NOT IN (SELECT value FROM json_each(?1))";
    connection.execute(sql, [kept])?;
    Ok(())
}

/// Sets which connectors and skills an agent uses. A connector that does not exist is refused; a
/// skill the person removed meanwhile is left out. Those of the store are not of this list, and
/// the level chosen for one that stays is kept.
fn equip(connection: &Connection, agent_id: &AgentId, tools: &Tools) -> rusqlite::Result<()> {
    let kept = tools.connectors.iter().map(ToString::to_string);
    let kept = items::written(&kept.collect::<Vec<_>>());
    let sql = "DELETE FROM agent_connectors WHERE agent_id = ?1
        AND connector_id NOT IN (SELECT value FROM json_each(?2))
        AND connector_id IN (SELECT id FROM connectors WHERE service IS NULL)";
    connection.execute(sql, params![agent_id, kept])?;
    let sql = "INSERT INTO agent_connectors (agent_id, connector_id) VALUES (?1, ?2)
        ON CONFLICT DO NOTHING";
    let mut insert = connection.prepare_cached(sql)?;
    for connector_id in &tools.connectors {
        insert.execute(params![agent_id, connector_id])?;
    }
    let sql = "DELETE FROM skill_agents WHERE agent_id = ?1";
    connection.execute(sql, [agent_id])?;
    let sql = "INSERT OR IGNORE INTO skill_agents (skill_id, agent_id)
        SELECT id, ?1 FROM skills WHERE id = ?2";
    let mut insert = connection.prepare_cached(sql)?;
    for skill_id in &tools.skills {
        insert.execute(params![agent_id, skill_id])?;
    }
    Ok(())
}

/// Fills the first twenty-two values of a statement, in the order of the fields.
fn bind_profile(statement: &mut Statement<'_>, profile: &Profile) -> rusqlite::Result<()> {
    let calls = serde_json::to_string(&profile.team.calls)
        .map_err(|error| rusqlite::Error::ToSqlConversionFailure(error.into()))?;
    let values = params![
        profile.name,
        profile.role,
        profile.instructions,
        profile.engine,
        profile.model,
        profile.folder,
        profile.shape,
        profile.color,
        profile.autonomy,
        profile.tools.files,
        profile.tools.commands,
        profile.tools.web,
        profile.limit_usd,
        profile.team.delegates,
        calls,
        profile.team.depth,
        profile.team.fallback,
        profile.tools.browser,
        profile.tools.calendar,
        profile.tools.mail,
        profile.effort,
        profile.voice,
    ];
    (1_usize..)
        .zip(values)
        .try_for_each(|(index, value)| statement.raw_bind_parameter(index, value))
}

pub(crate) fn agent(connection: &Connection, id: &AgentId) -> rusqlite::Result<Agent> {
    connection
        .prepare_cached(SELECT_AGENTS)?
        .query_row([Some(id)], read_agent)
}

/// The ids a column of `group_concat` joins.
pub(crate) fn joined_ids<T: FromStr<Err = InvalidId>>(
    row: &Row<'_>,
    column: usize,
) -> rusqlite::Result<Vec<T>> {
    let joined: Option<String> = row.get(column)?;
    let Some(joined) = joined else {
        return Ok(Vec::new());
    };
    joined
        .split(',')
        .map(|id| {
            id.parse().map_err(|error| {
                rusqlite::Error::FromSqlConversionFailure(column, Type::Text, Box::new(error))
            })
        })
        .collect()
}

fn read_agent(row: &Row<'_>) -> rusqlite::Result<Agent> {
    Ok(Agent {
        id: row.get(0)?,
        profile: Profile {
            name: row.get(1)?,
            role: row.get(2)?,
            instructions: row.get(3)?,
            engine: row.get(4)?,
            model: row.get(5)?,
            folder: row.get(6)?,
            shape: row.get(7)?,
            color: row.get(8)?,
            autonomy: row.get(9)?,
            tools: Tools {
                files: row.get(10)?,
                commands: row.get(11)?,
                web: row.get(12)?,
                connectors: joined_ids(row, 15)?,
                skills: joined_ids(row, 20)?,
                browser: row.get(21)?,
                calendar: row.get(27)?,
                mail: row.get(28)?,
            },
            limit_usd: row.get(13)?,
            team: Teamwork {
                delegates: row.get(16)?,
                calls: serde_json::from_str(&row.get::<_, String>(17)?).map_err(|error| {
                    rusqlite::Error::FromSqlConversionFailure(17, Type::Text, error.into())
                })?,
                depth: row.get(18)?,
                fallback: row.get(19)?,
            },
            effort: row.get(29)?,
            voice: row.get(32)?,
        },
        removed: row.get(14)?,
        retired: row.get(30)?,
        paused_until: row.get(31)?,
        plain: row.get(33)?,
        persona: match row.get::<_, Option<String>>(22)? {
            Some(_) => Some(preferences::read_persona(row, 22)?),
            None => None,
        },
    })
}

/// Two bots one person uses never have the same name. What another keeps to themselves does not
/// count, or the name would tell that it exists.
pub(crate) fn free_name(
    connection: &Connection,
    name: &str,
    id: &AgentId,
    owner: &PersonId,
) -> Result<(), StoreError> {
    let used = used("a", "?3");
    let sql = format!(
        "SELECT EXISTS (SELECT 1 FROM agents a
            WHERE a.name = ?1 AND a.id <> ?2 AND a.removed_at IS NULL AND {used})"
    );
    let taken: bool = connection.query_row(&sql, params![name, id, owner], |row| row.get(0))?;
    match taken {
        true => Err(StoreError::Taken),
        false => Ok(()),
    }
}
