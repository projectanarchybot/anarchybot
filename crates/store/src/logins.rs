//! What each connector that signs in keeps, which arrives here already encrypted.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{ConnectorId, Sealed, Store, StoreError};

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn login(&self, id: ConnectorId) -> Result<Option<Sealed>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT nonce, value FROM connector_logins WHERE connector_id = ?1";
            let found = connection.query_row(sql, [&id], |row| {
                Ok(Sealed {
                    nonce: row.get(0)?,
                    value: row.get(1)?,
                    tail: String::new(),
                })
            });
            Ok(found.optional()?)
        })
        .await
    }

    /// Without a login, forgets the one there was.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written or the connector does not exist.
    pub async fn set_login(
        &self,
        id: ConnectorId,
        login: Option<(Sealed, bool)>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let Some((sealed, signed_in)) = login else {
                let sql = "DELETE FROM connector_logins WHERE connector_id = ?1";
                connection.execute(sql, [&id])?;
                return Ok(());
            };
            let sql = "INSERT OR REPLACE INTO connector_logins
                (connector_id, nonce, value, signed_in) VALUES (?1, ?2, ?3, ?4)";
            connection.execute(sql, params![id, sealed.nonce, sealed.value, signed_in])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}
