//! What was registered at a service before anyone could use it, and the Google logins behind the
//! e-mail and calendars linked there. What is secret arrives here already encrypted.

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{AgentId, PersonId, Sealed, Store, StoreError, chats::sealed};

/// One registration, of the house or of one person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registration {
    pub provider: String,
    /// Absent for the house's.
    pub owner: Option<PersonId>,
    /// What may be shown of it.
    pub shown: String,
    /// The bots that may use a password vault.
    pub agents: Vec<AgentId>,
    pub sealed: Sealed,
}

/// An account of another a person linked their e-mail or calendar with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppLogin {
    pub person: PersonId,
    pub provider: String,
    pub email: String,
    pub sealed: Sealed,
}

const REGISTRATION: &str = "provider, owner, shown, agents, nonce, value";

fn registration_of(row: &Row<'_>) -> rusqlite::Result<Registration> {
    let owner: String = row.get(1)?;
    let agents: String = row.get(3)?;
    Ok(Registration {
        provider: row.get(0)?,
        owner: (!owner.is_empty()).then(|| owner.parse().ok()).flatten(),
        shown: row.get(2)?,
        agents: serde_json::from_str(&agents).unwrap_or_default(),
        sealed: sealed(row, 4)?,
    })
}

fn kept_as(owner: Option<&PersonId>) -> String {
    owner.map(ToString::to_string).unwrap_or_default()
}

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn registrations(&self) -> Result<Vec<Registration>, StoreError> {
        self.read(|connection| {
            let sql = format!("SELECT {REGISTRATION} FROM registrations ORDER BY provider, owner");
            let mut query = connection.prepare_cached(&sql)?;
            let found = query.query_map([], registration_of)?;
            Ok(found.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn registration(
        &self,
        provider: &'static str,
        owner: Option<PersonId>,
    ) -> Result<Option<Registration>, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "SELECT {REGISTRATION} FROM registrations WHERE provider = ?1 AND owner = ?2"
            );
            let mut query = connection.prepare_cached(&sql)?;
            let found =
                query.query_row(params![provider, kept_as(owner.as_ref())], registration_of);
            Ok(found.optional()?)
        })
        .await
    }

    /// Keeps a registration, in the place of the one before of the same owner.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn put_registration(&self, registration: Registration) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let Registration {
                provider,
                owner,
                shown,
                agents,
                sealed,
            } = registration;
            let agents = serde_json::to_string(&agents).unwrap_or_default();
            let sql = "INSERT OR REPLACE INTO registrations
                (provider, owner, shown, agents, nonce, value) VALUES (?1, ?2, ?3, ?4, ?5, ?6)";
            let owner = kept_as(owner.as_ref());
            connection.execute(
                sql,
                params![provider, owner, shown, agents, sealed.nonce, sealed.value],
            )?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_registration(
        &self,
        provider: &'static str,
        owner: Option<PersonId>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM registrations WHERE provider = ?1 AND owner = ?2";
            connection.execute(sql, params![provider, kept_as(owner.as_ref())])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The accounts of others the apps of a person sign in with, the first linked first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn app_logins(&self, person: PersonId) -> Result<Vec<AppLogin>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT provider, email, nonce, value FROM app_logins WHERE person_id = ?1
                ORDER BY rowid";
            let mut query = connection.prepare_cached(sql)?;
            let found = query.query_map([&person], |row| {
                Ok(AppLogin {
                    person: person.clone(),
                    provider: row.get(0)?,
                    email: row.get(1)?,
                    sealed: sealed(row, 2)?,
                })
            })?;
            Ok(found.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Whether any person of this server signs in with this provider.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn any_app_login(&self, provider: &'static str) -> Result<bool, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM app_logins WHERE provider = ?1)";
            Ok(connection.query_row(sql, [provider], |row| row.get(0))?)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn put_app_login(&self, login: AppLogin) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO app_logins (person_id, provider, email, nonce, value)
                VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT (person_id, provider, email)
                DO UPDATE SET nonce = excluded.nonce, value = excluded.value";
            let AppLogin {
                person,
                provider,
                email,
                sealed,
            } = login;
            let row = params![person, provider, email, sealed.nonce, sealed.value];
            connection.execute(sql, row)?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_app_login(
        &self,
        person: PersonId,
        provider: String,
        email: String,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM app_logins WHERE person_id = ?1 AND provider = ?2
                AND email = ?3";
            connection.execute(sql, params![person, provider, email])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}
