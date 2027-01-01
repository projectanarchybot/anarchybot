//! Secrets of the agents, which arrive here already encrypted.

use std::{collections::HashMap, hash::Hash};

use rusqlite::{
    Connection, OptionalExtension, Params, params,
    types::{FromSql, ToSql},
};

use crate::{AgentId, SecretId, Store, StoreError};

/// A value as the vault left it, with what may be shown of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sealed {
    pub nonce: Vec<u8>,
    pub value: Vec<u8>,
    /// Empty when nothing of it may be shown.
    pub tail: String,
}

/// A secret, without its value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretSummary {
    pub id: SecretId,
    pub name: String,
    pub tail: String,
    /// Who may use it.
    pub agent_ids: Vec<AgentId>,
}

/// Which bots each thing is granted to, from rows of a thing and a bot.
pub(crate) fn granted_to<Thing: FromSql + Eq + Hash>(
    connection: &Connection,
    sql: &str,
    params: impl Params,
) -> rusqlite::Result<HashMap<Thing, Vec<AgentId>>> {
    let mut query = connection.prepare_cached(sql)?;
    let mut rows = query.query(params)?;
    let mut allowed: HashMap<Thing, Vec<AgentId>> = HashMap::new();
    while let Some(row) = rows.next()? {
        allowed.entry(row.get(0)?).or_default().push(row.get(1)?);
    }
    Ok(allowed)
}

/// Grants a thing to each of these bots, by a statement that takes the thing and a bot.
pub(crate) fn grant(
    connection: &Connection,
    sql: &str,
    thing: &dyn ToSql,
    agent_ids: &[AgentId],
) -> rusqlite::Result<()> {
    let mut allow = connection.prepare(sql)?;
    for agent_id in agent_ids {
        allow.execute([thing, agent_id])?;
    }
    Ok(())
}

impl Store {
    /// Every secret, by name. Removed agents are left out of each.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn secrets(&self) -> Result<Vec<SecretSummary>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT s.secret_id, s.agent_id FROM secret_agents s
                JOIN agents a ON a.id = s.agent_id AND a.removed_at IS NULL
                ORDER BY a.created_at, a.id";
            let mut allowed = granted_to::<SecretId>(connection, sql, [])?;
            let sql = "SELECT id, name, tail FROM secrets ORDER BY name COLLATE NOCASE, id";
            let mut query = connection.prepare_cached(sql)?;
            let secrets = query.query_map([], |row| {
                let id = row.get(0)?;
                Ok(SecretSummary {
                    agent_ids: allowed.remove(&id).unwrap_or_default(),
                    name: row.get(1)?,
                    tail: row.get(2)?,
                    id,
                })
            })?;
            Ok(secrets.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// The secrets one agent may use, by name, each with its value as sealed.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn granted(
        &self,
        agent_id: AgentId,
    ) -> Result<Vec<(SecretId, String, Sealed)>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT s.id, s.name, s.nonce, s.value, s.tail FROM secret_agents a
                JOIN secrets s ON s.id = a.secret_id
                WHERE a.agent_id = ?1 ORDER BY s.name COLLATE NOCASE, s.id";
            let mut query = connection.prepare_cached(sql)?;
            let granted = query.query_map([&agent_id], |row| {
                let sealed = Sealed {
                    nonce: row.get(2)?,
                    value: row.get(3)?,
                    tail: row.get(4)?,
                };
                Ok((row.get(0)?, row.get(1)?, sealed))
            })?;
            Ok(granted.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// The one with this name, whatever its case: what the program itself uses, such as the key
    /// of a provider.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn secret_named(
        &self,
        name: &'static str,
    ) -> Result<Option<(SecretId, Sealed)>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT id, nonce, value, tail FROM secrets
                WHERE name = ?1 COLLATE NOCASE ORDER BY id LIMIT 1";
            Ok(connection
                .query_row(sql, [name], id_and_sealed)
                .optional()?)
        })
        .await
    }

    /// Creates or changes a secret. Without a value, keeps the one it has.
    ///
    /// # Errors
    ///
    /// Fails when a new secret comes without a value, or an agent does not exist.
    pub async fn put_secret(
        &self,
        id: SecretId,
        name: String,
        value: Option<Sealed>,
        agent_ids: Vec<AgentId>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            if let Some(Sealed { nonce, value, tail }) = value {
                let sql = "INSERT INTO secrets (id, name, nonce, value, tail)
                    VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT (id) DO UPDATE
                    SET name = ?2, nonce = ?3, value = ?4, tail = ?5";
                connection.execute(sql, params![id, name, nonce, value, tail])?;
            } else {
                let sql = "UPDATE secrets SET name = ?2 WHERE id = ?1";
                if connection.execute(sql, params![id, name])? == 0 {
                    return Err(StoreError::NotFound("secret"));
                }
            }
            connection.execute("DELETE FROM secret_agents WHERE secret_id = ?1", [&id])?;
            let sql = "INSERT OR IGNORE INTO secret_agents (secret_id, agent_id) VALUES (?1, ?2)";
            grant(connection, sql, &id, &agent_ids)?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_secret(&self, id: SecretId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("DELETE FROM secrets WHERE id = ?1", [id])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}

/// A row of an id and what is sealed under it.
pub(crate) fn id_and_sealed<T: rusqlite::types::FromSql>(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<(T, Sealed)> {
    let sealed = Sealed {
        nonce: row.get(1)?,
        value: row.get(2)?,
        tail: row.get(3)?,
    };
    Ok((row.get(0)?, sealed))
}
