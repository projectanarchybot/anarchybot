//! Secrets and API keys, which arrive here already encrypted.

use std::collections::HashMap;

use rusqlite::{Connection, params};

use crate::{AgentId, Engine, SecretId, Store, StoreError};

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

impl Store {
    /// The key of each engine that has one.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn api_keys(&self) -> Result<Vec<(Engine, Sealed)>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT engine, nonce, value, tail FROM api_keys";
            let mut query = connection.prepare_cached(sql)?;
            let keys = query.query_map([], |row| {
                Ok((
                    row.get(0)?,
                    Sealed {
                        nonce: row.get(1)?,
                        value: row.get(2)?,
                        tail: row.get(3)?,
                    },
                ))
            })?;
            Ok(keys.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Without a key, removes the one there was.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_api_key(&self, engine: Engine, key: Option<Sealed>) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let Some(Sealed { nonce, value, tail }) = key else {
                connection.execute("DELETE FROM api_keys WHERE engine = ?1", [engine])?;
                return Ok(());
            };
            let sql = "INSERT OR REPLACE INTO api_keys (engine, nonce, value, tail)
                VALUES (?1, ?2, ?3, ?4)";
            connection.execute(sql, params![engine, nonce, value, tail])?;
            Ok(())
        };
        self.writer.write(change).await
    }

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
            let mut query = connection.prepare_cached(sql)?;
            let mut rows = query.query([])?;
            let mut allowed: HashMap<SecretId, Vec<AgentId>> = HashMap::new();
            while let Some(row) = rows.next()? {
                allowed.entry(row.get(0)?).or_default().push(row.get(1)?);
            }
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
            let mut allow = connection.prepare(sql)?;
            for agent_id in &agent_ids {
                allow.execute(params![id, agent_id])?;
            }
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
