//! Who uses each bot besides whose it is, and the turns that a change of who may do what leaves
//! with no right to go on.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::{
    AgentId, Audience, ConversationId, FlowRunId, PersonId, Store, StoreError, TurnId,
    access::used, asker::AUTHOR, flows, meetings,
};

/// One chosen to use a bot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsesBot {
    pub id: PersonId,
    /// Changes it too, not only talks to it.
    pub changes: bool,
}

/// Who uses a bot, as one person is shown it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BotUsers {
    /// Absent: it is from before people had their own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner: Option<PersonId>,
    /// This person says who uses it.
    pub sets: bool,
    pub audience: Audience,
    pub people: Vec<UsesBot>,
}

impl Store {
    /// # Errors
    ///
    /// Fails when there is no such bot.
    pub async fn bot_users(&self, id: AgentId, by: PersonId) -> Result<BotUsers, StoreError> {
        self.read(move |connection| users(connection, &id, &by))
            .await
    }

    /// Who uses a bot, said by whose it is. A bot of nobody is said by who takes care of the
    /// installation, and is theirs from the moment they keep it from someone.
    ///
    /// # Errors
    ///
    /// Fails when there is no such bot, or `by` does not say who uses it.
    pub async fn set_bot_users(
        &self,
        id: AgentId,
        by: PersonId,
        audience: Audience,
        people: Vec<UsesBot>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let before = users(connection, &id, &by)?;
            if !before.sets {
                return Err(StoreError::Refused(
                    "only whose the bot is says who uses it".to_owned(),
                ));
            }
            let kept_from_someone = audience != Audience::Everybody;
            let owner = before
                .owner
                .or_else(|| kept_from_someone.then(|| by.clone()));
            let sql = "UPDATE agents SET audience = ?2, owner = ?3 WHERE id = ?1";
            connection.execute(sql, params![id, audience, owner])?;
            connection.execute("DELETE FROM agent_people WHERE agent_id = ?1", [&id])?;
            if audience != Audience::Chosen {
                turn_off_barred(connection)?;
                return Ok(());
            }
            // Only who is in, and never whose it is, who needs no choosing.
            let sql = "INSERT INTO agent_people (agent_id, person_id, changes)
                SELECT ?1, id, ?3 FROM people
                    WHERE id = ?2 AND removed_at IS NULL AND id IS NOT ?4
                ON CONFLICT DO UPDATE SET changes = ?3";
            let mut insert = connection.prepare_cached(sql)?;
            for one in &people {
                insert.execute(params![id, one.id, one.changes, owner])?;
            }
            turn_off_barred(connection)?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The bots at work, or waiting to be, for someone who may no longer have them work: taken
    /// out, left only reading, or kept from the bot.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn barred_turns(&self) -> Result<Vec<BarredTurn>, StoreError> {
        self.read(|connection| {
            let sql = format!(
                "SELECT DISTINCT t.conversation_id, t.person, t.run,
                    (SELECT name FROM flow_runs WHERE id = t.run), t.agent_id {}",
                barred()
            );
            Ok(connection
                .prepare_cached(&sql)?
                .query_map([], |row| {
                    Ok(BarredTurn {
                        barred: Barred {
                            conversation_id: row.get(0)?,
                            person: row.get(1)?,
                            path: row.get(3)?,
                        },
                        run: row.get(2)?,
                        agent_id: row.get(4)?,
                    })
                })?
                .collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Ends a path that lost who it runs for, with what would begin it again.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn stop_path(&self, run: FlowRunId, at: i64) -> Result<(), StoreError> {
        self.writer
            .write(move |connection| turn_off_path(connection, &run, at))
            .await
    }
}

/// A bot with one person: what the browser keeps one profile for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paired {
    pub agent_id: AgentId,
    pub person: PersonId,
    /// This person made the bot, or takes care of the installation where nobody is kept as
    /// having made it.
    pub made: bool,
    /// They may not have it work: gone, only reading, or not among who uses it.
    pub kept_from: bool,
}

impl Store {
    /// Every bot with every person there ever was, gone ones too.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn bots_by_person(&self) -> Result<Vec<Paired>, StoreError> {
        self.read(|connection| {
            let used = used("a", "p.id");
            let sql = format!(
                "SELECT a.id, p.id, ifnull(a.owner, 'owner') = p.id,
                        p.removed_at IS NOT NULL OR p.role = 'viewer' OR p.leaves_at IS NOT NULL
                            OR NOT {used}
                    FROM agents a, people p"
            );
            let mut query = connection.prepare_cached(&sql)?;
            let pairs = query.query_map([], |row| {
                Ok(Paired {
                    agent_id: row.get(0)?,
                    person: row.get(1)?,
                    made: row.get(2)?,
                    kept_from: row.get(3)?,
                })
            })?;
            Ok(pairs.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Who made a bot.
    ///
    /// # Errors
    ///
    /// Fails when there is no such bot.
    pub async fn maker_of(&self, id: AgentId) -> Result<PersonId, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT ifnull(owner, 'owner') FROM agents WHERE id = ?1";
            connection
                .prepare_cached(sql)?
                .query_row([&id], |row| row.get(0))
                .optional()?
                .ok_or(StoreError::NotFound("agent"))
        })
        .await
    }
}

/// The turns those are, as the end of a query, each as `t`, with who it is run for as
/// `t.person`. A step of a path is run for who began it, whoever answered along the way.
pub(crate) fn barred() -> String {
    let used = used("a", "t.person");
    format!(
        "FROM (SELECT t.id, t.conversation_id, t.agent_id, t.run,
                coalesce((SELECT {AUTHOR} FROM flow_runs f JOIN messages m ON m.seq = f.request
                    WHERE f.id = t.run), t.asker) AS person
            FROM turns t WHERE t.state IN ('queued', 'running', 'waiting', 'limit', 'paused')) t
            JOIN agents a ON a.id = t.agent_id
            WHERE t.person <> '' AND (NOT {used} OR NOT EXISTS (SELECT 1 FROM people p
                WHERE p.id = t.person AND p.removed_at IS NULL AND p.role <> 'viewer'
                    AND p.leaves_at IS NULL))"
    )
}

/// A turn at work, or waiting to be, for who may no longer have its bot do it.
#[derive(Debug)]
pub struct BarredTurn {
    pub agent_id: AgentId,
    /// The path it is a step of.
    pub run: Option<FlowRunId>,
    pub barred: Barred,
}

fn turn_off_path(connection: &Connection, run: &FlowRunId, at: i64) -> Result<(), StoreError> {
    for sql in [
        "UPDATE automations SET enabled = 0, off_reason = 'access'
            WHERE id IN (SELECT automation FROM automation_runs WHERE run = ?1)",
        "UPDATE routines SET enabled = 0, off_reason = 'access', next_at = NULL
            WHERE id = (SELECT routine_id FROM flow_runs WHERE id = ?1)",
    ] {
        connection.execute(sql, [run])?;
    }
    flows::settle(connection, at)
}

/// A turn that was taken out of the line because who it is for may not have its bot work.
#[derive(Debug)]
pub struct Barred {
    pub conversation_id: ConversationId,
    pub person: PersonId,
    /// The path it was a step of, which stops with it, as does what would begin it again.
    pub path: Option<String>,
}

/// The one place that holds a turn about to begin to who uses the bot today: routines, paths
/// and automations answer to it when they run.
pub(crate) fn bar(
    connection: &Connection,
    turn: TurnId,
    at: i64,
) -> Result<Option<Barred>, StoreError> {
    let sql = format!(
        "SELECT t.conversation_id, t.person, t.run {} AND t.id = ?1",
        barred()
    );
    let found: Option<(ConversationId, PersonId, Option<FlowRunId>)> = connection
        .prepare_cached(&sql)?
        .query_row([turn.0], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .optional()?;
    let Some((conversation_id, person, run)) = found else {
        return Ok(None);
    };
    let sql = "UPDATE turns SET state = 'stopped', ended_at = ?2 WHERE id = ?1";
    connection.execute(sql, params![turn.0, at])?;
    let path = match &run {
        None => {
            meetings::settle(connection, at)?;
            None
        }
        Some(run) => {
            turn_off_path(connection, run, at)?;
            let sql = "SELECT name FROM flow_runs WHERE id = ?1";
            Some(connection.query_row(sql, [run], |row| row.get(0))?)
        }
    };
    Ok(Some(Barred {
        conversation_id,
        person,
        path,
    }))
}

/// Turns off the routines that would have a bot work for someone kept from it.
pub(crate) fn turn_off_barred(connection: &Connection) -> rusqlite::Result<()> {
    let used = used("a", "routines.person_id");
    let sql = format!(
        "UPDATE routines SET enabled = 0, off_reason = 'access', next_at = NULL
            WHERE enabled AND EXISTS (SELECT 1 FROM agents a
                WHERE a.id = routines.agent_id AND NOT {used})"
    );
    connection.execute(&sql, [])?;
    Ok(())
}

fn users(connection: &Connection, id: &AgentId, by: &PersonId) -> Result<BotUsers, StoreError> {
    let sql = "SELECT a.owner, a.audience,
            ifnull(a.owner = ?2, EXISTS (SELECT 1 FROM people
                WHERE id = ?2 AND role IN ('owner', 'admin')))
        FROM agents a WHERE a.id = ?1 AND a.removed_at IS NULL";
    let found = connection
        .prepare_cached(sql)?
        .query_row(params![id, by], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })
        .optional()?;
    let (owner, audience, sets) = found.ok_or(StoreError::NotFound("agent"))?;
    let sql = "SELECT person_id, changes FROM agent_people WHERE agent_id = ?1 ORDER BY person_id";
    let people = connection
        .prepare_cached(sql)?
        .query_map([id], |row| {
            Ok(UsesBot {
                id: row.get(0)?,
                changes: row.get(1)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(BotUsers {
        owner,
        sets,
        audience,
        people,
    })
}
