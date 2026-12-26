//! What is filled into pages for a person: passwords of sites and a card, which arrive here
//! already encrypted, and the plain details of the person.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use crate::{
    AgentId, ApprovalId, Ceilings, ConversationId, PersonId, Sealed, SitePasswordId, Store,
    StoreError, items,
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
    /// Changed only by a [`SecondChange`]; what is given here when saving is not read.
    #[serde(flatten)]
    pub second: SecondStep,
    /// When a bot last wrote it. Not read when saving.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub used: Option<LastUse>,
}

/// The last time a bot wrote a password into a page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LastUse {
    pub at: i64,
    /// Absent once the bot or the conversation is gone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bot: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conversation: Option<String>,
}

/// How the sign-in with a password goes beyond it, as its person is shown it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SecondStep {
    /// The key of an authenticator app is kept.
    pub has_key: bool,
    /// The code that comes by e-mail is read.
    pub by_mail: bool,
    /// The person says yes to each use.
    pub ask_each: bool,
}

/// What a person changes of the second step when they save a password. Absent stays as it is.
#[derive(Debug, Default)]
pub struct SecondChange {
    /// `Some(None)` takes the key away.
    pub key: Option<Option<Sealed>>,
    pub by_mail: Option<bool>,
    pub ask_each: Option<bool>,
}

/// What signing in beyond the password takes, with the key as sealed.
#[derive(Debug)]
pub struct SecondKept {
    pub key: Option<Sealed>,
    pub by_mail: bool,
    pub refused: bool,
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
    #[serde(flatten)]
    pub ceilings: Ceilings,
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

/// From the columns of a password and its value, as they are asked in this order.
fn secret_of(row: &Row<'_>) -> rusqlite::Result<SiteSecret> {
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
}

fn password_of(row: &Row<'_>) -> rusqlite::Result<SitePassword> {
    Ok(SitePassword {
        id: row.get(0)?,
        site: row.get(1)?,
        user: row.get(2)?,
        agent_ids: Vec::new(),
        second: SecondStep {
            has_key: row.get(3)?,
            by_mail: row.get(4)?,
            ask_each: row.get(5)?,
        },
        used: row
            .get::<_, Option<i64>>(6)?
            .map(|at| {
                Ok::<_, rusqlite::Error>(LastUse {
                    at,
                    bot: row.get(7)?,
                    conversation: row.get(8)?,
                })
            })
            .transpose()?,
    })
}

impl Store {
    /// The passwords of a person, by site and name. Removed bots are left out of each.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn site_passwords(&self, owner: PersonId) -> Result<Vec<SitePassword>, StoreError> {
        let mask = self.mask();
        self.read(move |connection| {
            let sql = "SELECT s.password_id, s.agent_id FROM site_password_agents s
                JOIN site_passwords p ON p.id = s.password_id AND p.owner = ?1
                JOIN agents a ON a.id = s.agent_id AND a.removed_at IS NULL
                ORDER BY a.created_at, a.id";
            let mut allowed = granted_to::<SitePasswordId>(connection, sql, [&owner])?;
            let sql = "SELECT p.id, p.site, p.user, p.code_value IS NOT NULL, p.code_by_mail,
                    p.ask_each, p.used_at, a.name, c.title
                FROM site_passwords p
                LEFT JOIN agents a ON a.id = p.used_bot AND a.removed_at IS NULL
                LEFT JOIN conversations c ON c.id = p.used_in
                WHERE p.owner = ?1 ORDER BY p.changed_at, p.site, p.user";
            let mut query = connection.prepare_cached(sql)?;
            let passwords = query.query_map([&owner], password_of)?;
            passwords
                .map(|found| {
                    let mut password = found?;
                    password.agent_ids = allowed.remove(&password.id).unwrap_or_default();
                    let title = password
                        .used
                        .as_mut()
                        .and_then(|used| used.conversation.as_mut());
                    if let Some(title) = title {
                        mask.hide(title);
                    }
                    Ok(password)
                })
                .collect()
        })
        .await
    }

    /// Whether the person says yes to each use of this one.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn asks_each_use(&self, id: SitePasswordId) -> Result<bool, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT ask_each FROM site_passwords WHERE id = ?1";
            let mut query = connection.prepare_cached(sql)?;
            Ok(query
                .query_row([&id], |row| row.get(0))
                .optional()?
                .unwrap_or_default())
        })
        .await
    }

    /// Notes that a bot wrote a password just now.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn site_password_used(
        &self,
        id: SitePasswordId,
        agent_id: AgentId,
        conversation_id: Option<ConversationId>,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE site_passwords SET used_at = ?2, used_bot = ?3, used_in = ?4
                WHERE id = ?1";
            connection.execute(sql, params![id, at, agent_id, conversation_id])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Every password kept, with whose it is and its value as sealed.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn sealed_passwords(&self) -> Result<Vec<(PersonId, SiteSecret)>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT id, site, user, nonce, value, owner FROM site_passwords";
            let mut query = connection.prepare_cached(sql)?;
            let found = query.query_map([], |row| Ok((row.get(5)?, secret_of(row)?)))?;
            Ok(found.collect::<Result<_, _>>()?)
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
            let found = query.query_row(params![owner, site, agent_id], secret_of);
            Ok(found.optional()?)
        })
        .await
    }

    /// Creates or changes a password of a person. Without a value, keeps the one it has. A bot
    /// that is not named keeps no right to it. Saved by the person, it is tried again, however
    /// the site took it before.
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
        second: SecondChange,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let SitePassword {
                id,
                site,
                user,
                agent_ids,
                second: _,
                used: _,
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
            let sql = "UPDATE site_passwords SET refused = 0, called = NULL,
                code_by_mail = ifnull(?2, code_by_mail), ask_each = ifnull(?3, ask_each)
                WHERE id = ?1";
            connection.execute(sql, params![id, second.by_mail, second.ask_each])?;
            if let Some(key) = second.key {
                let (nonce, value) = key.map(|key| (key.nonce, key.value)).unzip();
                let sql = "UPDATE site_passwords
                    SET code_nonce = ?2, code_value = ?3, code_step = NULL WHERE id = ?1";
                connection.execute(sql, params![id, nonce, value])?;
            }
            // Only those taken out: one that stays keeps the date it was let.
            let sql = "DELETE FROM site_password_agents WHERE password_id = ?1
                AND agent_id NOT IN (SELECT value FROM json_each(?2))";
            connection.execute(sql, params![id, items::written(&agent_ids)])?;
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
                SET nonce = ?5, value = ?6, changed_at = ?7, refused = 0, called = NULL
                WHERE owner = ?2";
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

    /// What a password of a person takes beyond itself.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read, or the person keeps no such password.
    pub async fn second_step(
        &self,
        owner: PersonId,
        id: SitePasswordId,
    ) -> Result<SecondKept, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT code_nonce, code_value, code_by_mail, refused
                FROM site_passwords WHERE id = ?1 AND owner = ?2";
            let mut query = connection.prepare_cached(sql)?;
            let found = query.query_row(params![id, owner], |row| {
                let nonce: Option<Vec<u8>> = row.get(0)?;
                let value: Option<Vec<u8>> = row.get(1)?;
                Ok(SecondKept {
                    key: nonce.zip(value).map(|(nonce, value)| Sealed {
                        nonce,
                        value,
                        tail: String::new(),
                    }),
                    by_mail: row.get(2)?,
                    refused: row.get(3)?,
                })
            });
            found.optional()?.ok_or(StoreError::NotFound("password"))
        })
        .await
    }

    /// The site refused a password: no bot writes it again until the person saves it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn refuse_site_password(&self, id: SitePasswordId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE site_passwords SET refused = 1 WHERE id = ?1";
            connection.execute(sql, [&id])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Takes the code of a step of the clock to be written. Returns whether it is this caller's:
    /// none is written twice, nor one before the last written.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn claim_code_step(&self, id: SitePasswordId, step: i64) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE site_passwords SET code_step = ?2
                WHERE id = ?1 AND ifnull(code_step, -1) < ?2";
            Ok(connection.execute(sql, params![id, step])? > 0)
        };
        self.writer.write(change).await
    }

    /// Keeps the request by which the person was called to sign in with a password.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn call_for_site(
        &self,
        id: SitePasswordId,
        request: ApprovalId,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE site_passwords SET called = ?2 WHERE id = ?1";
            connection.execute(sql, params![id, request])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Whether the person was called for a password and has not answered, at this time.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn site_call_waits(&self, id: SitePasswordId, at: i64) -> Result<bool, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM site_passwords p
                JOIN approvals a ON a.id = p.called
                WHERE p.id = ?1 AND a.answer IS NULL AND a.expires_at > ?2)";
            Ok(connection
                .prepare_cached(sql)?
                .query_row(params![id, at], |row| row.get(0))?)
        })
        .await
    }

    /// Whose sign-in a request calls for, when it is one that does.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn called_to_sign_in(
        &self,
        request: ApprovalId,
    ) -> Result<Option<PersonId>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT owner FROM site_passwords WHERE called = ?1";
            let mut query = connection.prepare_cached(sql)?;
            Ok(query.query_row([&request], |row| row.get(0)).optional()?)
        })
        .await
    }

    /// The card of a person and its number as sealed.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn card(&self, owner: PersonId) -> Result<Option<(CardKept, Sealed)>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT holder, expiry, tail, nonce, value, currency, each_limit, day_limit
                FROM cards WHERE owner = ?1";
            let mut query = connection.prepare_cached(sql)?;
            let found = query.query_row([&owner], |row| {
                let card = CardKept {
                    holder: row.get(0)?,
                    expiry: row.get(1)?,
                    tail: row.get(2)?,
                    ceilings: Ceilings {
                        currency: row.get(5)?,
                        each_limit: row.get(6)?,
                        day_limit: row.get(7)?,
                    },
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
            // A card put in place of another keeps the ceilings the person set.
            let sql = "INSERT INTO cards (owner, holder, expiry, tail, nonce, value)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6) ON CONFLICT (owner) DO UPDATE
                SET holder = ?2, expiry = ?3, tail = ?4, nonce = ?5, value = ?6";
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
