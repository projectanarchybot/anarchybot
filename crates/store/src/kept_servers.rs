//! The other servers each person keeps, to go to from this one. They are of who kept them: nobody
//! else sees, renames or removes them.

use rusqlite::{Connection, params};

use crate::{PersonId, Store, StoreError};

/// More than anybody goes between.
const MOST: u32 = 20;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct KeptServer {
    pub id: String,
    pub name: String,
    pub address: String,
}

impl Store {
    /// Those of a person, in the order they were kept.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn kept_servers(&self, person: PersonId) -> Result<Vec<KeptServer>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT id, name, address FROM kept_servers WHERE person = ?1
                ORDER BY at, id";
            Ok(connection
                .prepare_cached(sql)?
                .query_map([&person], |row| {
                    Ok(KeptServer {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        address: row.get(2)?,
                    })
                })?
                .collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Keeps one, or changes the one of this id that is the person's.
    ///
    /// # Errors
    ///
    /// Fails when the person already has as many as they may, the id is of somebody else's, or the
    /// database cannot be written.
    pub async fn keep_server(
        &self,
        person: PersonId,
        server: KeptServer,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let KeptServer { id, name, address } = server;
            let sql = "UPDATE kept_servers SET name = ?3, address = ?4
                WHERE id = ?1 AND person = ?2";
            if connection.execute(sql, params![id, person, name, address])? > 0 {
                return Ok(());
            }
            let sql = "INSERT INTO kept_servers (id, person, name, address, at)
                SELECT ?1, ?2, ?3, ?4, ?5
                WHERE (SELECT count(*) FROM kept_servers WHERE person = ?2) < ?6
                    AND NOT EXISTS (SELECT 1 FROM kept_servers WHERE id = ?1)";
            let values = params![id, person, name, address, at, MOST];
            match connection.execute(sql, values)? {
                0 => Err(StoreError::Refused(
                    "no other server can be kept".to_owned(),
                )),
                _ => Ok(()),
            }
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the person has no such server, or the database cannot be written.
    pub async fn forget_server(&self, person: PersonId, id: String) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM kept_servers WHERE id = ?1 AND person = ?2";
            match connection.execute(sql, params![id, person])? {
                0 => Err(StoreError::NotFound("server")),
                _ => Ok(()),
            }
        };
        self.writer.write(change).await
    }
}
