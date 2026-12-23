//! Who uses each bot besides whose it is, and the turns that a change of who may do what leaves
//! with no right to go on.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::{AgentId, Audience, ConversationId, PersonId, Store, StoreError, access::used};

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
    pub async fn barred_turns(&self) -> Result<Vec<(ConversationId, AgentId)>, StoreError> {
        self.read(|connection| {
            let sql = format!("SELECT DISTINCT t.conversation_id, t.agent_id {}", barred());
            Ok(connection
                .prepare_cached(&sql)?
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect::<Result<_, _>>()?)
        })
        .await
    }
}

/// The turns those are, as the end of a query, each as `t`.
pub(crate) fn barred() -> String {
    let used = used("a", "t.asker");
    format!(
        "FROM turns t JOIN agents a ON a.id = t.agent_id
            WHERE t.state IN ('queued', 'running', 'waiting', 'limit', 'paused') AND t.asker <> ''
                AND (NOT {used} OR NOT EXISTS (SELECT 1 FROM people p
                    WHERE p.id = t.asker AND p.removed_at IS NULL AND p.role <> 'viewer'))"
    )
}

/// Turns off the routines that would have a bot work for someone kept from it.
pub(crate) fn turn_off_barred(connection: &Connection) -> rusqlite::Result<()> {
    let used = used("a", "routines.person_id");
    let sql = format!(
        "UPDATE routines SET enabled = 0, off_reason = 'agent', next_at = NULL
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
