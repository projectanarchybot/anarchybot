//! Where the copy of the backup is sent too, and whether copies of another server are taken here.

use rusqlite::{Connection, OptionalExtension as _, Row, params, types::FromSqlError};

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
    /// The server of the account copies are sent to, when one was chosen by its name.
    pub to: Peered,
    /// The server of the account whose copies are kept here.
    pub from: Peered,
    /// What those copies are locked with.
    pub from_locked: Option<Sealed>,
}

/// Another server of the account that copies go between.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Peered {
    /// Its name in the account, of the one copies are sent to only.
    pub name: String,
    /// What the person calls it. Empty when there is none now.
    pub label: String,
    /// The key it showed the first time, which a server put in its place does not hold.
    pub key: String,
}

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn elsewhere(&self) -> Result<Elsewhere, StoreError> {
        self.read(|connection| {
            let sql = "SELECT sends, kind, address, region, access_key, secret, secret_nonce,
                    locked_with, locked_with_nonce, sent_at, sent_bytes, failed,
                    takes IS NOT NULL, to_name, to_label, ifnull(pinned.key, ''), from_key,
                    from_label, from_locked, from_locked_nonce
                FROM elsewhere LEFT JOIN copy_servers AS pinned ON pinned.name = to_name";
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
                locked_with_nonce = ?9, sent_at = NULL, sent_bytes = NULL, failed = 0,
                to_label = ?10,
                to_name = CASE WHEN ?10 = '' THEN to_name ELSE ?11 END";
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
                    locked_nonce,
                    place.to.label,
                    place.to.name
                ],
            )?;
            if !place.to.label.is_empty() {
                let pin = "INSERT INTO copy_servers (name, key) VALUES (?1, ?2)
                    ON CONFLICT (name) DO NOTHING";
                connection.execute(pin, [place.to.name, place.to.key])?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The key the server of the account called `name` showed the first time, if it ever did.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn copy_server_key(&self, name: String) -> Result<Option<String>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT key FROM copy_servers WHERE name = ?1";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([name], |row| row.get(0))
                .optional()?)
        })
        .await
    }

    /// The owner said that the computer now under `name` is theirs: its key takes the place of
    /// the one before, for that name only.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn confirm_copy_server(&self, name: String, key: String) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE copy_servers SET key = ?2 WHERE name = ?1";
            connection.execute(sql, [name, key])?;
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

    /// Takes the copies of nobody from now on.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn stop_taking_copies(&self) -> Result<(), StoreError> {
        let change = |connection: &Connection| {
            let sql = "UPDATE elsewhere SET takes = NULL, from_key = '', from_label = '',
                from_locked = NULL, from_locked_nonce = NULL";
            connection.execute(sql, [])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Keeps the copies of the server of the account that holds `from`, asked for with the key of
    /// this hash. `false` when those of another are kept already.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn keep_copies_of(
        &self,
        from: Peered,
        locked: Sealed,
        hash: Vec<u8>,
    ) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE elsewhere SET takes = ?1, from_key = ?2, from_label = ?3,
                    from_locked = ?4, from_locked_nonce = ?5
                WHERE takes IS NULL OR from_key = ?2";
            let kept = connection.execute(
                sql,
                params![hash, from.key, from.label, locked.value, locked.nonce],
            )?;
            Ok(kept > 0)
        };
        self.writer.write(change).await
    }

    /// The server of the key `new` takes the place of the one of `old` as whose copies are kept
    /// here, with the same key of the copies. `false` when those of `old` no longer are.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn replace_copies_of(&self, old: String, new: Peered) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE elsewhere SET from_key = ?2, from_label = ?3
                WHERE takes IS NOT NULL AND from_key = ?1";
            Ok(connection.execute(sql, [old, new.key, new.label])? > 0)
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
        to: Peered {
            name: row.get(13)?,
            label: row.get(14)?,
            key: row.get(15)?,
        },
        from: Peered {
            name: String::new(),
            key: row.get(16)?,
            label: row.get(17)?,
        },
        from_locked: sealed(row, 18)?,
    })
}

#[cfg(test)]
mod tests {
    use anyhow::{Result, ensure};
    use tempfile::TempDir;

    use super::*;

    /// Catches a server pinned only while it is the one chosen, and a key written over the first.
    #[tokio::test]
    async fn the_key_a_server_showed_first_stays_by_its_name() -> Result<()> {
        let folder = TempDir::new()?;
        let store = Store::open(&folder.path().join("team.db"))?;
        let chosen = |name: &str, key: &str| Elsewhere {
            sends: true,
            to: Peered {
                name: name.to_owned(),
                label: "Casa".to_owned(),
                key: key.to_owned(),
            },
            ..Elsewhere::default()
        };

        store.set_elsewhere(chosen("loja", "first")).await?;
        store.set_elsewhere(chosen("estudio", "other")).await?;
        store.set_elsewhere(chosen("loja", "second")).await?;

        ensure!(store.elsewhere().await?.to.key == "first");
        ensure!(store.copy_server_key("loja".to_owned()).await? == Some("first".to_owned()));
        ensure!(store.copy_server_key("reserva".to_owned()).await?.is_none());

        let (loja, second) = ("loja".to_owned(), "second".to_owned());
        store.confirm_copy_server(loja.clone(), second).await?;
        ensure!(store.copy_server_key(loja).await? == Some("second".to_owned()));
        ensure!(store.copy_server_key("estudio".to_owned()).await? == Some("other".to_owned()));
        Ok(())
    }
}
