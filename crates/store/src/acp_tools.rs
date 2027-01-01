//! The other tools the person added or installed, and what a new bot answers with.

use rusqlite::{Connection, OptionalExtension, Row, params, types::Type};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::{Engine, ProviderId, Store, StoreError};

const SELECT: &str = "SELECT id, name, command, version, signed_in, unasked, models, newer,
    looked_at FROM acp_tools";

/// A published version of a tool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcpRelease {
    pub version: String,
    /// Its file for where the server runs.
    pub file: String,
    pub bytes: Option<u64>,
    /// The sum its makers publish, when they do: a SHA-256 or a SHA-512.
    #[serde(rename = "sha256")]
    pub sum: Option<String>,
}

/// A tool spoken to by the Agent Client Protocol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcpTool {
    /// The one of our list, or a random one for a tool of the person.
    pub id: ProviderId,
    pub name: String,
    /// Of a tool of the person: the program and its words.
    pub command: Option<Vec<String>>,
    /// Of one of our list, the version installed.
    pub version: String,
    pub signed_in: bool,
    /// It changed something without asking first.
    pub unasked: bool,
    /// The models it said it offers.
    pub models: Vec<String>,
    pub newer: Option<AcpRelease>,
    /// When a newer version was last looked for.
    pub looked_at: Option<i64>,
}

impl AcpTool {
    /// One with nothing known of it yet.
    #[must_use]
    pub fn new(id: ProviderId) -> Self {
        Self {
            id,
            name: String::new(),
            command: None,
            version: String::new(),
            signed_in: false,
            unasked: false,
            models: Vec::new(),
            newer: None,
            looked_at: None,
        }
    }
}

impl Store {
    /// Every one, by name.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn acp_tools(&self) -> Result<Vec<AcpTool>, StoreError> {
        self.read(|connection| {
            let sql = format!("{SELECT} ORDER BY name COLLATE NOCASE, id");
            let mut query = connection.prepare_cached(&sql)?;
            let tools = query.query_map([], read_tool)?;
            Ok(tools.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn acp_tool(&self, id: ProviderId) -> Result<Option<AcpTool>, StoreError> {
        self.read(move |connection| Ok(find(connection, &id)?))
            .await
    }

    /// Changes a tool as it is now, or creates it from an empty one with this id.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn change_acp_tool(
        &self,
        id: ProviderId,
        change: impl FnOnce(&mut AcpTool) + Send + 'static,
    ) -> Result<(), StoreError> {
        let write = move |connection: &Connection| {
            let mut tool = find(connection, &id)?.unwrap_or_else(|| AcpTool::new(id));
            change(&mut tool);
            let command = tool.command.as_ref().map(written).transpose()?;
            let sql = "INSERT OR REPLACE INTO acp_tools (id, name, command, version, signed_in,
                unasked, models, newer, looked_at)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)";
            connection.execute(
                sql,
                params![
                    tool.id,
                    tool.name,
                    command,
                    tool.version,
                    tool.signed_in,
                    tool.unasked,
                    written(&tool.models)?,
                    tool.newer.as_ref().map(written).transpose()?,
                    tool.looked_at
                ],
            )?;
            Ok(())
        };
        self.writer.write(write).await
    }

    /// Takes a tool away with its sessions. A new bot no longer begins with it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_acp_tool(&self, id: ProviderId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("DELETE FROM acp_tools WHERE id = ?1", [&id])?;
            connection.execute("DELETE FROM sessions WHERE account = ?1", [&id])?;
            let sql = "UPDATE settings SET new_engine = NULL, new_model = NULL
                WHERE new_engine = ?1 AND instr(new_model, '@' || ?2 || ':') = 1";
            connection.execute(sql, params![Engine::Acp, id])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The engine and model a new bot begins with, when the person chose them.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn new_bot(&self) -> Result<Option<(Engine, String)>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT new_engine, new_model FROM settings";
            let chosen = connection.query_row(sql, [], |row| {
                Ok((
                    row.get::<_, Option<Engine>>(0)?,
                    row.get::<_, Option<String>>(1)?,
                ))
            })?;
            Ok(chosen.0.zip(chosen.1))
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_new_bot(&self, engine: Engine, model: String) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE settings SET new_engine = ?1, new_model = ?2";
            connection.execute(sql, params![engine, model])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}

pub(crate) fn find(connection: &Connection, id: &ProviderId) -> rusqlite::Result<Option<AcpTool>> {
    let sql = format!("{SELECT} WHERE id = ?1");
    connection
        .prepare_cached(&sql)?
        .query_row([id], read_tool)
        .optional()
}

fn written(value: &impl Serialize) -> rusqlite::Result<String> {
    serde_json::to_string(value)
        .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))
}

/// A column kept as JSON.
fn kept<T: DeserializeOwned>(row: &Row<'_>, at: usize) -> rusqlite::Result<Option<T>> {
    let text: Option<String> = row.get(at)?;
    text.map(|text| serde_json::from_str(&text))
        .transpose()
        .map_err(|error| rusqlite::Error::FromSqlConversionFailure(at, Type::Text, Box::new(error)))
}

fn read_tool(row: &Row<'_>) -> rusqlite::Result<AcpTool> {
    Ok(AcpTool {
        id: row.get(0)?,
        name: row.get(1)?,
        command: kept(row, 2)?,
        version: row.get(3)?,
        signed_in: row.get(4)?,
        unasked: row.get(5)?,
        models: kept(row, 6)?.unwrap_or_default(),
        newer: kept(row, 7)?,
        looked_at: row.get(8)?,
    })
}
