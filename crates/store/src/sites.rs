//! What is filled into pages for a person: passwords of sites and a card, which arrive here
//! already encrypted, and the plain details of the person.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use crate::{
    AgentId, PersonId, Sealed, SitePasswordId, Store, StoreError,
    secrets::{grant, granted_to},
};

/// A password of a site, without its value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SitePassword {
    pub id: SitePasswordId,
    /// Scheme, host and port.
    pub site: String,
    pub user: String,
    /// Who of the bots may use it.
    pub agent_ids: Vec<AgentId>,
}

/// One password with its value as sealed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SiteSecret {
    pub id: SitePasswordId,
    pub site: String,
    pub user: String,
    pub sealed: Sealed,
}

/// What may be shown of a card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CardKept {
    pub holder: String,
    /// As MM/YY.
    pub expiry: String,
    pub tail: String,
}

/// The plain details of a person, put into forms.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PersonalData {
    pub name: String,
    pub phone: String,
    pub email: String,
    pub street: String,
    pub city: String,
    pub region: String,
    pub postcode: String,
}

fn password_of(row: &Row<'_>) -> rusqlite::Result<SitePassword> {
    Ok(SitePassword {
        id: row.get(0)?,
        site: row.get(1)?,
        user: row.get(2)?,
        agent_ids: Vec::new(),
    })
}

impl Store {
    /// The passwords of a person, by site and name. Removed bots are left out of each.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn site_passwords(&self, owner: PersonId) -> Result<Vec<SitePassword>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT s.password_id, s.agent_id FROM site_password_agents s
                JOIN site_passwords p ON p.id = s.password_id AND p.owner = ?1
                JOIN agents a ON a.id = s.agent_id AND a.removed_at IS NULL
                ORDER BY a.created_at, a.id";
            let mut allowed = granted_to::<SitePasswordId>(connection, sql, [&owner])?;
            let sql = "SELECT id, site, user FROM site_passwords WHERE owner = ?1
                ORDER BY changed_at, site, user";
            let mut query = connection.prepare_cached(sql)?;
            let passwords = query.query_map([&owner], password_of)?;
            passwords
                .map(|found| {
                    let mut password = found?;
                    password.agent_ids = allowed.remove(&password.id).unwrap_or_default();
                    Ok(password)
                })
                .collect()
        })
        .await
    }

    /// The password a bot may use for a site of a person: the one changed last.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn site_secret(
        &self,
        owner: PersonId,
        site: String,
        agent_id: AgentId,
    ) -> Result<Option<SiteSecret>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT p.id, p.site, p.user, p.nonce, p.value FROM site_passwords p
                JOIN site_password_agents a ON a.password_id = p.id AND a.agent_id = ?3
                WHERE p.owner = ?1 AND p.site = ?2
                ORDER BY p.changed_at DESC, p.user LIMIT 1";
            let mut query = connection.prepare_cached(sql)?;
            let found = query.query_row(params![owner, site, agent_id], |row| {
                Ok(SiteSecret {
                    id: row.get(0)?,
                    site: row.get(1)?,
                    user: row.get(2)?,
                    sealed: Sealed {
                        nonce: row.get(3)?,
                        value: row.get(4)?,
                        tail: String::new(),
                    },
                })
            });
            Ok(found.optional()?)
        })
        .await
    }

    /// Creates or changes a password of a person. Without a value, keeps the one it has. A bot
    /// that is not named keeps no right to it.
    ///
    /// # Errors
    ///
    /// Fails when another password of the person is already kept for that site and name, when a
    /// new one comes without a value, or when a bot does not exist.
    pub async fn put_site_password(
        &self,
        owner: PersonId,
        password: SitePassword,
        value: Option<Sealed>,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let SitePassword {
                id,
                site,
                user,
                agent_ids,
            } = password;
            let sql = "SELECT EXISTS (SELECT 1 FROM site_passwords
                WHERE owner = ?1 AND site = ?2 AND user = ?3 AND id <> ?4)";
            let taken: bool =
                connection.query_row(sql, params![owner, site, user, id], |row| row.get(0))?;
            if taken {
                return Err(StoreError::Taken);
            }
            let changed = match value {
                Some(Sealed { nonce, value, .. }) => {
                    let sql = "INSERT INTO site_passwords
                        (id, owner, site, user, nonce, value, changed_at)
                        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) ON CONFLICT (id) DO UPDATE
                        SET site = ?3, user = ?4, nonce = ?5, value = ?6, changed_at = ?7
                        WHERE owner = ?2";
                    let row = params![id, owner, site, user, nonce, value, at];
                    connection.execute(sql, row)?
                }
                None => {
                    let sql = "UPDATE site_passwords SET site = ?3, user = ?4, changed_at = ?5
                        WHERE id = ?1 AND owner = ?2";
                    connection.execute(sql, params![id, owner, site, user, at])?
                }
            };
            // One of another person is as one that does not exist.
            if changed == 0 {
                return Err(StoreError::NotFound("password"));
            }
            let sql = "DELETE FROM site_password_agents WHERE password_id = ?1";
            connection.execute(sql, [&id])?;
            let sql = "INSERT OR IGNORE INTO site_password_agents (password_id, agent_id)
                VALUES (?1, ?2)";
            grant(connection, sql, &id, &agent_ids)?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Keeps many passwords of a person at once, each under its id: a new one, or the one already
    /// kept for that site and name, whose bots stay.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn import_site_passwords(
        &self,
        owner: PersonId,
        passwords: Vec<SiteSecret>,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO site_passwords (id, owner, site, user, nonce, value, changed_at)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) ON CONFLICT (id) DO UPDATE
                SET nonce = ?5, value = ?6, changed_at = ?7 WHERE owner = ?2";
            let mut keep = connection.prepare(sql)?;
            for password in passwords {
                let SiteSecret {
                    id,
                    site,
                    user,
                    sealed,
                } = password;
                keep.execute(params![
                    id,
                    owner,
                    site,
                    user,
                    sealed.nonce,
                    sealed.value,
                    at
                ])?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_site_password(
        &self,
        owner: PersonId,
        id: SitePasswordId,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM site_passwords WHERE id = ?1 AND owner = ?2";
            connection.execute(sql, params![id, owner])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The card of a person and its number as sealed.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn card(&self, owner: PersonId) -> Result<Option<(CardKept, Sealed)>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT holder, expiry, tail, nonce, value FROM cards WHERE owner = ?1";
            let mut query = connection.prepare_cached(sql)?;
            let found = query.query_row([&owner], |row| {
                let card = CardKept {
                    holder: row.get(0)?,
                    expiry: row.get(1)?,
                    tail: row.get(2)?,
                };
                let sealed = Sealed {
                    nonce: row.get(3)?,
                    value: row.get(4)?,
                    tail: String::new(),
                };
                Ok((card, sealed))
            });
            Ok(found.optional()?)
        })
        .await
    }

    /// Keeps the card of a person in place of the one before, or forgets it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_card(
        &self,
        owner: PersonId,
        card: Option<(CardKept, Sealed)>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let Some((card, sealed)) = card else {
                connection.execute("DELETE FROM cards WHERE owner = ?1", [&owner])?;
                return Ok(());
            };
            let sql = "INSERT OR REPLACE INTO cards (owner, holder, expiry, tail, nonce, value)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6)";
            let row = params![
                owner,
                card.holder,
                card.expiry,
                card.tail,
                sealed.nonce,
                sealed.value
            ];
            connection.execute(sql, row)?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The details of a person, empty when they gave none.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn personal_data(&self, owner: PersonId) -> Result<PersonalData, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT data FROM personal_data WHERE owner = ?1";
            let mut query = connection.prepare_cached(sql)?;
            let kept: Option<String> = query.query_row([&owner], |row| row.get(0)).optional()?;
            Ok(kept
                .and_then(|data| serde_json::from_str(&data).ok())
                .unwrap_or_default())
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_personal_data(
        &self,
        owner: PersonId,
        data: PersonalData,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT OR REPLACE INTO personal_data (owner, data) VALUES (?1, ?2)";
            let written = serde_json::to_string(&data).unwrap_or_default();
            connection.execute(sql, params![owner, written])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Whether a person already let their details be filled into a site.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn knows_site(&self, owner: PersonId, site: String) -> Result<bool, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT EXISTS
                (SELECT 1 FROM personal_data_sites WHERE owner = ?1 AND site = ?2)";
            Ok(connection
                .prepare_cached(sql)?
                .query_row(params![owner, site], |row| row.get(0))?)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn know_site(&self, owner: PersonId, site: String) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT OR IGNORE INTO personal_data_sites (owner, site) VALUES (?1, ?2)";
            connection.execute(sql, params![owner, site])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}
