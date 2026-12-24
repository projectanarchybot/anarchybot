//! MCP servers and services read by key that the agents use. Their keys arrive here already
//! encrypted.

use rusqlite::{Connection, params};

use crate::{ConnectorError, ConnectorId, Sealed, Store, StoreError};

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
                    c.error, COALESCE(l.signed_in, 0), c.by_key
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
            } = connector;
            let (nonce, value) = key.map(|key| (key.nonce, key.value)).unzip();
            let sql = "INSERT INTO connectors
                (id, name, address, nonce, value, enabled, tools, error, by_key)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9) ON CONFLICT (id) DO UPDATE
                SET name = ?2, address = ?3, nonce = ?4, value = ?5, enabled = ?6, tools = ?7,
                    error = ?8, by_key = ?9";
            let values = params![id, name, address, nonce, value, on, tools, error, by_key];
            connection.execute(sql, values)?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Notes what was seen of a connector the last time it was asked.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn note_connector(
        &self,
        id: ConnectorId,
        tools: Option<u32>,
        error: Option<ConnectorError>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE connectors SET tools = ?2, error = ?3 WHERE id = ?1";
            connection.execute(sql, params![id, tools, error])?;
            Ok(())
        };
        self.writer.write(change).await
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
