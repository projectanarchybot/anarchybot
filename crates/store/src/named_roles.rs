//! Roles with a name: a level, whether it answers what bots ask and which bots it talks to. Who
//! has one holds a copy of the first two, so that a role changed is worth at once.

use rusqlite::{Connection, OptionalExtension, params, types::Type};
use serde::{Deserialize, Serialize};

use crate::{AgentId, BrowserId, PersonId, Role, RoleId, Store, StoreError, browsers, people};

/// Roles with a name kept at the same time.
const MOST_ROLES: u32 = 20;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NamedRole {
    pub id: RoleId,
    pub name: String,
    pub role: Role,
    /// Says yes or no to what bots ask, spending included.
    pub answers: bool,
    /// The only bots it talks to. Absent: every bot the person may use.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bots: Option<Vec<AgentId>>,
}

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn named_roles(&self) -> Result<Vec<NamedRole>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT id, name, role, answers, bots FROM roles ORDER BY made_at, id";
            let mut query = connection.prepare_cached(sql)?;
            let roles = query.query_map([], |row| {
                let bots: Option<String> = row.get(4)?;
                let bots = bots
                    .map(|bots| serde_json::from_str(&bots))
                    .transpose()
                    .map_err(|error| {
                        rusqlite::Error::FromSqlConversionFailure(4, Type::Text, Box::new(error))
                    })?;
                Ok(NamedRole {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    role: row.get(2)?,
                    answers: row.get(3)?,
                    bots,
                })
            })?;
            Ok(roles.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Makes a role, or changes it for everyone who has it. Returns each of them with their
    /// browsers, whose tabs have to start again.
    ///
    /// # Errors
    ///
    /// Fails when too many roles are kept.
    pub async fn put_named_role(
        &self,
        named: NamedRole,
        at: i64,
    ) -> Result<Vec<(PersonId, Vec<BrowserId>)>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT count(*) FROM roles WHERE id <> ?1";
            let others: u32 = connection.query_row(sql, [&named.id], |row| row.get(0))?;
            if others >= MOST_ROLES {
                return Err(StoreError::NoRoom("roles"));
            }
            // Only maps with keys that are not text fail, and there are none here.
            let bots = named
                .bots
                .as_ref()
                .and_then(|bots| serde_json::to_string(bots).ok());
            let sql = "INSERT INTO roles (id, name, role, answers, bots, made_at)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                ON CONFLICT (id) DO UPDATE SET name = ?2, role = ?3, answers = ?4, bots = ?5";
            connection.execute(
                sql,
                params![named.id, named.name, named.role, named.answers, bots, at],
            )?;
            let sql = "SELECT id FROM people WHERE role_id = ?1 AND removed_at IS NULL";
            let holders: Vec<PersonId> = connection
                .prepare_cached(sql)?
                .query_map([&named.id], |row| row.get(0))?
                .collect::<Result<_, _>>()?;
            let mut ended = Vec::with_capacity(holders.len());
            for person in holders {
                people::held_to(
                    connection,
                    &person,
                    named.role,
                    named.answers,
                    Some(&named.id),
                )?;
                let theirs = browsers::of(connection, &person)?;
                ended.push((person, theirs));
            }
            Ok(ended)
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when somebody has the role: taking it from them would give them more.
    pub async fn remove_named_role(&self, id: RoleId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT 1 FROM people WHERE role_id = ?1 AND removed_at IS NULL";
            let held = connection
                .query_row(sql, [&id], |_| Ok(()))
                .optional()?
                .is_some();
            if held {
                return Err(StoreError::Refused(
                    "someone still has this role".to_owned(),
                ));
            }
            connection.execute("DELETE FROM roles WHERE id = ?1", [&id])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}

/// The level of a role with a name and whether it answers.
pub(crate) fn level(connection: &Connection, id: &RoleId) -> Result<(Role, bool), StoreError> {
    let sql = "SELECT role, answers FROM roles WHERE id = ?1";
    let found = connection
        .query_row(sql, [id], |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?;
    found.ok_or(StoreError::NotFound("role"))
}
