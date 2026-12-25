//! Where the copy of the backup is sent too, and whether copies of another server are taken here.

use rusqlite::{Connection, Row, params, types::FromSqlError};

use crate::{Sealed, Store, StoreError};

/// What kind of place copies are sent to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlaceKind {
    /// Another server of the person.
    #[default]
    Server,
    /// A bucket of a service that speaks S3.
    Bucket,
}

/// Where copies are sent, as it is kept: the secrets are sealed.
#[derive(Debug, Clone, Default)]
pub struct Elsewhere {
    pub sends: bool,
    pub kind: PlaceKind,
    pub address: String,
    pub region: String,
    pub access_key: String,
    pub secret: Option<Sealed>,
    /// What the copies are locked with.
    pub locked_with: Option<Sealed>,
    pub sent_at: Option<i64>,
    pub sent_bytes: Option<u64>,
    /// The last one could not be sent.
    pub failed: bool,
    /// Copies of another server are taken here.
    pub takes: bool,
}

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn elsewhere(&self) -> Result<Elsewhere, StoreError> {
        self.read(|connection| {
            let sql = "SELECT sends, kind, address, region, access_key, secret, secret_nonce,
                    locked_with, locked_with_nonce, sent_at, sent_bytes, failed,
                    takes IS NOT NULL
                FROM elsewhere";
            Ok(connection.prepare_cached(sql)?.query_row([], read)?)
        })
        .await
    }

    /// Keeps where copies are sent from now on. What was told of the last one is of the old place.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_elsewhere(&self, place: Elsewhere) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE elsewhere SET sends = ?1, kind = ?2, address = ?3, region = ?4,
                access_key = ?5, secret = ?6, secret_nonce = ?7, locked_with = ?8,
                locked_with_nonce = ?9, sent_at = NULL, sent_bytes = NULL, failed = 0";
            let kind = match place.kind {
                PlaceKind::Server => "server",
                PlaceKind::Bucket => "bucket",
            };
            let (secret, secret_nonce) = place.secret.map(|one| (one.value, one.nonce)).unzip();
            let locked = place.locked_with.map(|one| (one.value, one.nonce));
            let (locked, locked_nonce) = locked.unzip();
            connection.execute(
                sql,
                params![
                    place.sends,
                    kind,
                    place.address,
                    place.region,
                    place.access_key,
                    secret,
                    secret_nonce,
                    locked,
                    locked_nonce
                ],
            )?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn stop_elsewhere(&self) -> Result<(), StoreError> {
        let change = |connection: &Connection| {
            connection.execute("UPDATE elsewhere SET sends = 0, failed = 0", [])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Notes how the last copy went: when it was kept there and its size, or that it failed.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn elsewhere_sent(&self, sent: Option<(i64, u64)>) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            match sent {
                Some((at, bytes)) => {
                    let sql = "UPDATE elsewhere SET sent_at = ?1, sent_bytes = ?2, failed = 0";
                    let bytes = i64::try_from(bytes).unwrap_or(i64::MAX);
                    connection.execute(sql, params![at, bytes])?;
                }
                None => {
                    connection.execute("UPDATE elsewhere SET failed = 1", [])?;
                }
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Takes copies from now on with the key of this hash, or from nobody.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn take_copies(&self, hash: Option<Vec<u8>>) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("UPDATE elsewhere SET takes = ?1", [hash])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Whether this is the hash of the key copies are taken with.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn takes_copies_with(&self, hash: Vec<u8>) -> Result<bool, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM elsewhere WHERE takes = ?1)";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([hash], |row| row.get(0))?)
        })
        .await
    }
}

fn sealed(row: &Row<'_>, at: usize) -> rusqlite::Result<Option<Sealed>> {
    let value: Option<Vec<u8>> = row.get(at)?;
    let nonce: Option<Vec<u8>> = row.get(at + 1)?;
    Ok(value.zip(nonce).map(|(value, nonce)| Sealed {
        nonce,
        value,
        tail: String::new(),
    }))
}

fn read(row: &Row<'_>) -> rusqlite::Result<Elsewhere> {
    let kind = match row.get_ref(1)?.as_str()? {
        "server" => PlaceKind::Server,
        "bucket" => PlaceKind::Bucket,
        _ => return Err(FromSqlError::InvalidType.into()),
    };
    let bytes: Option<i64> = row.get(10)?;
    Ok(Elsewhere {
        sends: row.get(0)?,
        kind,
        address: row.get(2)?,
        region: row.get(3)?,
        access_key: row.get(4)?,
        secret: sealed(row, 5)?,
        locked_with: sealed(row, 7)?,
        sent_at: row.get(9)?,
        sent_bytes: bytes.and_then(|bytes| u64::try_from(bytes).ok()),
        failed: row.get(11)?,
        takes: row.get(12)?,
    })
}
