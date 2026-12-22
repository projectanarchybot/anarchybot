//! The people who may use this server, and the invitations that wait for one.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{Browser, BrowserId, InvitationId, PersonId, Role, Store, StoreError, browsers};

/// Invitations waiting at the same time.
const MOST_INVITATIONS: u32 = 20;

/// Someone who is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub id: PersonId,
    /// Empty while the owner has written none.
    pub name: String,
    pub role: Role,
    pub seen_at: i64,
}

/// What to call whoever wrote or answered, gone or not.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct PersonName {
    pub id: PersonId,
    pub name: String,
}

/// A link waiting to be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invitation {
    pub id: InvitationId,
    pub label: String,
    pub role: Role,
    pub ends_at: i64,
}

impl Store {
    /// Everyone who ever entered, the owner first. Empty while the owner is the only one, when
    /// there is nobody to tell apart.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn person_names(&self) -> Result<Vec<PersonName>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT id, name FROM people
                WHERE EXISTS (SELECT 1 FROM people WHERE role <> 'owner')
                ORDER BY joined_at, id";
            let mut query = connection.prepare_cached(sql)?;
            let names = query.query_map([], |row| {
                Ok(PersonName {
                    id: row.get(0)?,
                    name: row.get(1)?,
                })
            })?;
            Ok(names.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Who is in, the owner first, and the invitations still good at `at`.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn people(&self, at: i64) -> Result<(Vec<Person>, Vec<Invitation>), StoreError> {
        self.read(move |connection| {
            let sql = "SELECT id, name, role, seen_at FROM people WHERE removed_at IS NULL
                ORDER BY joined_at, id";
            let people = connection
                .prepare_cached(sql)?
                .query_map([], |row| {
                    Ok(Person {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        role: row.get(2)?,
                        seen_at: row.get(3)?,
                    })
                })?
                .collect::<Result<_, _>>()?;
            let sql = "SELECT id, label, role, ends_at FROM invitations WHERE ends_at > ?1
                ORDER BY ends_at, id";
            let invitations = connection
                .prepare_cached(sql)?
                .query_map([at], |row| {
                    Ok(Invitation {
                        id: row.get(0)?,
                        label: row.get(1)?,
                        role: row.get(2)?,
                        ends_at: row.get(3)?,
                    })
                })?
                .collect::<Result<_, _>>()?;
            Ok((people, invitations))
        })
        .await
    }

    /// Keeps an invitation, and forgets the ones that ended before `at`.
    ///
    /// # Errors
    ///
    /// Fails when too many are waiting.
    pub async fn add_invitation(
        &self,
        invitation: Invitation,
        token_hash: [u8; 32],
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("DELETE FROM invitations WHERE ends_at <= ?1", [at])?;
            let sql = "SELECT count(*) FROM invitations";
            let waiting: u32 = connection.query_row(sql, [], |row| row.get(0))?;
            if waiting >= MOST_INVITATIONS {
                return Err(StoreError::NoRoom("invitations"));
            }
            let sql = "INSERT INTO invitations (id, label, role, token_hash, ends_at)
                VALUES (?1, ?2, ?3, ?4, ?5)";
            let Invitation {
                id,
                label,
                role,
                ends_at,
            } = invitation;
            connection.execute(sql, params![id, label, role, token_hash, ends_at])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Gives an invitation still good at `at` another token, which ends the older link, and
    /// another end.
    ///
    /// # Errors
    ///
    /// Fails when there is no such invitation.
    pub async fn renew_invitation(
        &self,
        id: InvitationId,
        token_hash: [u8; 32],
        ends_at: i64,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE invitations SET token_hash = ?2, ends_at = ?3
                WHERE id = ?1 AND ends_at > ?4";
            let renewed = connection.execute(sql, params![id, token_hash, ends_at, at])?;
            found(renewed, "invitation")
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_invitation(&self, id: InvitationId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("DELETE FROM invitations WHERE id = ?1", [id])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Spends the invitation with this token on a new person and their first browser, all or
    /// nothing. `false` when no invitation good at `at` has it: ended, used or unknown.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn accept_invitation(
        &self,
        invited: [u8; 32],
        name: String,
        token_hash: [u8; 32],
        browser: Browser,
        expired: i64,
    ) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let at = browser.seen_at;
            let sql = "DELETE FROM invitations WHERE token_hash = ?1 AND ends_at > ?2
                RETURNING role";
            let role: Option<Role> = connection
                .query_row(sql, params![invited, at], |row| row.get(0))
                .optional()?;
            let Some(role) = role else {
                return Ok(false);
            };
            let sql = "INSERT INTO people (id, name, role, joined_at, seen_at)
                VALUES (?1, ?2, ?3, ?4, ?4)";
            connection.execute(sql, params![browser.person_id, name, role, at])?;
            browsers::add(connection, token_hash, &browser, expired)?;
            Ok(true)
        };
        self.writer.write(change).await
    }

    /// Changes what a person other than the owner may do. Returns their browsers, whose tabs
    /// have to start again.
    ///
    /// # Errors
    ///
    /// Fails when there is no such person.
    pub async fn set_role(&self, id: PersonId, role: Role) -> Result<Vec<BrowserId>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE people SET role = ?2
                WHERE id = ?1 AND role <> 'owner' AND removed_at IS NULL";
            found(connection.execute(sql, params![id, role])?, "person")?;
            Ok(browsers::of(connection, &id)?)
        };
        self.writer.write(change).await
    }

    /// Takes a person other than the owner out: every browser of theirs ends, and with it what it
    /// was told through. Returns those browsers.
    ///
    /// # Errors
    ///
    /// Fails when there is no such person.
    pub async fn remove_person(&self, id: PersonId, at: i64) -> Result<Vec<BrowserId>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE people SET removed_at = ?2
                WHERE id = ?1 AND role <> 'owner' AND removed_at IS NULL";
            found(connection.execute(sql, params![id, at])?, "person")?;
            let ended = browsers::of(connection, &id)?;
            connection.execute("DELETE FROM browsers WHERE person_id = ?1", [id])?;
            Ok(ended)
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn rename_person(&self, id: PersonId, name: String) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE people SET name = ?2 WHERE id = ?1 AND removed_at IS NULL";
            found(connection.execute(sql, params![id, name])?, "person")
        };
        self.writer.write(change).await
    }
}

fn found(changed: usize, what: &'static str) -> Result<(), StoreError> {
    match changed {
        0 => Err(StoreError::NotFound(what)),
        _ => Ok(()),
    }
}
