//! MCP servers and services read by key that the agents use, the house's or one person's, and
//! what each agent may do with them. Their keys arrive here already encrypted.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    AgentId, ConnectorError, ConnectorId, PersonId, Sealed, ServiceLevel, Sight, Store, StoreError,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Connector {
    pub id: ConnectorId,
    pub name: String,
    pub address: String,
    pub key: Option<Sealed>,
    pub on: bool,
    /// How many tools it had the last time it answered.
    pub tools: Option<u32>,
    pub error: Option<ConnectorError>,
    /// Holds the tokens of a sign-in. Never written with the rest.
    pub signed_in: bool,
    /// Of a service read by its key: how the key goes and what may be read, as JSON. None for
    /// an MCP server.
    pub by_key: Option<String>,
    /// Whose account it is; none, the house's.
    pub owner: Option<PersonId>,
    /// Its key in the list of the store; none, added by its address.
    pub service: Option<String>,
    /// Has a picture of its site. Never written with the rest.
    pub icon: bool,
    /// Of a program of this computer: the words of its command, as JSON. It has no address.
    pub program: Option<String>,
}

impl Connector {
    /// Whether `person` sees it: the house's, or their own.
    #[must_use]
    pub fn reached_by(&self, person: &PersonId) -> bool {
        self.owner.as_ref().is_none_or(|owner| owner == person)
    }
}

/// A linked app a bot has for whoever it answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotApp {
    pub id: ConnectorId,
    /// None as long as nobody chose it: it goes by the level of the bot.
    pub level: Option<ServiceLevel>,
    /// Linked from the store, so it is not in the list of connectors of the bot.
    pub of_store: bool,
}

impl Store {
    /// Every connector, by name.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn connectors(&self) -> Result<Vec<Connector>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT c.id, c.name, c.address, c.nonce, c.value, c.enabled, c.tools,
                    c.error, COALESCE(l.signed_in, 0), c.by_key, c.owner, c.service,
                    c.icon IS NOT NULL, c.program
                FROM connectors c LEFT JOIN connector_logins l ON l.connector_id = c.id
                ORDER BY c.name, c.id";
            let mut query = connection.prepare_cached(sql)?;
            let connectors = query.query_map([], |row| {
                let nonce: Option<Vec<u8>> = row.get(3)?;
                let value: Option<Vec<u8>> = row.get(4)?;
                Ok(Connector {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    address: row.get(2)?,
                    key: nonce.zip(value).map(|(nonce, value)| Sealed {
                        nonce,
                        value,
                        tail: String::new(),
                    }),
                    on: row.get(5)?,
                    tools: row.get(6)?,
                    error: row.get(7)?,
                    signed_in: row.get(8)?,
                    by_key: row.get(9)?,
                    owner: row.get(10)?,
                    service: row.get(11)?,
                    icon: row.get(12)?,
                    program: row.get(13)?,
                })
            })?;
            Ok(connectors.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Creates or changes a connector, as it is given: what was seen of it before included.
    ///
    /// # Errors
    ///
    /// Fails with [`StoreError::Taken`] when another has this name.
    pub async fn put_connector(&self, connector: Connector) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let Connector {
                id,
                name,
                address,
                key,
                on,
                tools,
                error,
                signed_in: _,
                by_key,
                owner,
                service,
                icon: _,
                program,
            } = connector;
            let (nonce, value) = key.map(|key| (key.nonce, key.value)).unzip();
            // Whose it is and from where it came never change.
            let sql = "INSERT INTO connectors
                (id, name, address, nonce, value, enabled, tools, error, by_key, owner, service,
                    program)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                ON CONFLICT (id) DO UPDATE
                SET name = ?2, address = ?3, nonce = ?4, value = ?5, enabled = ?6, tools = ?7,
                    error = ?8, by_key = ?9, program = ?12, icon = iif(address = ?3, icon, NULL),
                    icon_kind = iif(address = ?3, icon_kind, NULL)";
            let values = params![
                id, name, address, nonce, value, on, tools, error, by_key, owner, service, program
            ];
            connection.execute(sql, values)?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Notes what was seen of a connector the last time it was asked, and tells what had been
    /// seen before.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn note_connector(
        &self,
        id: ConnectorId,
        tools: Option<u32>,
        error: Option<ConnectorError>,
    ) -> Result<Option<ConnectorError>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT error FROM connectors WHERE id = ?1";
            let before = connection
                .query_row(sql, [&id], |row| row.get(0))
                .optional()?
                .flatten();
            let sql = "UPDATE connectors SET tools = ?2, error = ?3 WHERE id = ?1";
            connection.execute(sql, params![id, tools, error])?;
            Ok(before)
        };
        self.writer.write(change).await
    }

    /// What a bot has for whoever it answers: the house's and, in the place of the house's of the
    /// same service, their own.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn bot_apps(
        &self,
        agent_id: AgentId,
        person: Sight,
    ) -> Result<Vec<BotApp>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT c.id, a.level, c.service IS NOT NULL
                FROM agent_connectors a JOIN connectors c ON c.id = a.connector_id
                WHERE a.agent_id = ?1 AND (c.owner IS NULL OR c.owner = ?2)
                    AND NOT (c.owner IS NULL AND c.service IS NOT NULL AND EXISTS (
                        SELECT 1 FROM agent_connectors b
                        JOIN connectors mine ON mine.id = b.connector_id
                        WHERE b.agent_id = a.agent_id AND mine.service = c.service
                            AND mine.owner = ?2))
                ORDER BY c.id";
            let mut query = connection.prepare_cached(sql)?;
            let apps = query.query_map(params![agent_id, person], |row| {
                Ok(BotApp {
                    id: row.get(0)?,
                    level: row.get(1)?,
                    of_store: row.get(2)?,
                })
            })?;
            Ok(apps.collect::<rusqlite::Result<_>>()?)
        })
        .await
    }

    /// Which agents use each connector, and at what level.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn connector_bots(
        &self,
    ) -> Result<Vec<(ConnectorId, AgentId, Option<ServiceLevel>)>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT connector_id, agent_id, level FROM agent_connectors
                ORDER BY connector_id, agent_id";
            let mut query = connection.prepare_cached(sql)?;
            let bots = query.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
            Ok(bots.collect::<rusqlite::Result<_>>()?)
        })
        .await
    }

    /// Sets what some agents may do with a connector; none takes it from that agent.
    ///
    /// # Errors
    ///
    /// Fails when there is no such connector or agent, or the database cannot be written.
    pub async fn set_levels(
        &self,
        id: ConnectorId,
        levels: Vec<(AgentId, Option<ServiceLevel>)>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            for (agent_id, level) in &levels {
                match level {
                    Some(level) => {
                        let sql = "INSERT INTO agent_connectors (agent_id, connector_id, level)
                            VALUES (?1, ?2, ?3) ON CONFLICT DO UPDATE SET level = ?3";
                        connection.execute(sql, params![agent_id, id, level])?;
                    }
                    None => {
                        let sql = "DELETE FROM agent_connectors
                            WHERE agent_id = ?1 AND connector_id = ?2";
                        connection.execute(sql, params![agent_id, id])?;
                    }
                }
                // A Codex thread keeps what it was allowed when it began.
                let sql = "DELETE FROM sessions WHERE agent_id = ?1 AND engine = 'codex'";
                connection.execute(sql, [agent_id])?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Keeps the picture of the site of a connector, and its kind.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn put_connector_icon(
        &self,
        id: ConnectorId,
        kind: &'static str,
        picture: Vec<u8>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE connectors SET icon = ?2, icon_kind = ?3 WHERE id = ?1";
            connection.execute(sql, params![id, picture, kind])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The picture of a connector and its kind, when `person` sees it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn connector_icon(
        &self,
        id: ConnectorId,
        person: PersonId,
    ) -> Result<Option<(String, Vec<u8>)>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT icon_kind, icon FROM connectors
                WHERE id = ?1 AND icon IS NOT NULL AND (owner IS NULL OR owner = ?2)";
            Ok(connection
                .prepare_cached(sql)?
                .query_row(params![id, person], |row| Ok((row.get(0)?, row.get(1)?)))
                .optional()?)
        })
        .await
    }

    /// Also takes it from the agents.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_connector(&self, id: ConnectorId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("DELETE FROM connectors WHERE id = ?1", [id])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}
