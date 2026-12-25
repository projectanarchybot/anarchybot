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

/// The Google account a person linked their e-mail or calendar with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoogleLogin {
    pub person: PersonId,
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

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn google_login(&self, person: PersonId) -> Result<Option<GoogleLogin>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT email, nonce, value FROM google_logins WHERE person_id = ?1";
            let mut query = connection.prepare_cached(sql)?;
            let found = query.query_row([&person], |row| {
                Ok(GoogleLogin {
                    person: person.clone(),
                    email: row.get(0)?,
                    sealed: sealed(row, 1)?,
                })
            });
            Ok(found.optional()?)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn put_google_login(&self, login: GoogleLogin) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT OR REPLACE INTO google_logins (person_id, email, nonce, value)
                VALUES (?1, ?2, ?3, ?4)";
            let GoogleLogin {
                person,
                email,
                sealed,
            } = login;
            connection.execute(sql, params![person, email, sealed.nonce, sealed.value])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_google_login(&self, person: PersonId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM google_logins WHERE person_id = ?1";
            connection.execute(sql, [person])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}
