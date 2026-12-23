//! The link to look at a page from outside: what is left of it is hashes, and a copy of the page
//! as it was when the link was made.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use super::{MISSING, one};
use crate::{LivePageId, PersonId, Store, StoreError};

/// What the owner of a page is told of its link: never the link itself, which is not kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct LinkState {
    pub until: i64,
    pub password: bool,
}

/// A link as it is kept.
#[derive(Debug, Clone)]
pub struct LinkRow {
    pub token: String,
    pub salt: String,
    pub password: Option<String>,
    pub until: i64,
    pub copy: String,
}

/// What a link that is still good opens.
#[derive(Debug, Clone)]
pub struct Opened {
    pub salt: String,
    pub password: Option<String>,
    pub copy: String,
}

impl Store {
    /// Makes the link of a page of `person`, in the place of the one it had.
    ///
    /// # Errors
    ///
    /// Fails when they keep no such page.
    pub async fn put_link(
        &self,
        person: PersonId,
        id: LivePageId,
        link: LinkRow,
    ) -> Result<(), StoreError> {
        let write = move |connection: &Connection| {
            let sql = "INSERT OR REPLACE INTO page_links
                    (page_id, token, salt, password, until, copy)
                SELECT id, ?3, ?4, ?5, ?6, ?7 FROM pages WHERE id = ?1 AND owner = ?2 AND kept";
            one(connection.execute(
                sql,
                params![
                    id,
                    person,
                    link.token,
                    link.salt,
                    link.password,
                    link.until,
                    link.copy
                ],
            )?)
        };
        self.writer.write(write).await
    }

    /// Changes how long the link lasts and, when given as salt and hash, its password. The link
    /// and its copy stay.
    ///
    /// # Errors
    ///
    /// Fails when `person` has no such page with a link.
    pub async fn change_link(
        &self,
        person: PersonId,
        id: LivePageId,
        until: i64,
        password: Option<(String, Option<String>)>,
    ) -> Result<(), StoreError> {
        let write = move |connection: &Connection| {
            let (changed, salt, hash) = match password {
                Some((salt, hash)) => (true, salt, hash),
                None => (false, String::new(), None),
            };
            let sql = "UPDATE page_links SET until = ?3,
                    salt = iif(?4, ?5, salt), password = iif(?4, ?6, password)
                WHERE page_id = (SELECT id FROM pages WHERE id = ?1 AND owner = ?2)";
            one(connection.execute(sql, params![id, person, until, changed, salt, hash])?)
        };
        self.writer.write(write).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_link(&self, person: PersonId, id: LivePageId) -> Result<(), StoreError> {
        let write = move |connection: &Connection| {
            let sql = "DELETE FROM page_links
                WHERE page_id = (SELECT id FROM pages WHERE id = ?1 AND owner = ?2)";
            connection.execute(sql, params![id, person])?;
            Ok::<_, StoreError>(())
        };
        self.writer.write(write).await
    }

    /// What the link of this hash opens at `now`. One past its date is as one that never was.
    ///
    /// # Errors
    ///
    /// Fails when there is none.
    pub async fn opened_link(&self, token: String, now: i64) -> Result<Opened, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT salt, password, copy FROM page_links
                WHERE token = ?1 AND until > ?2";
            let opened = connection
                .query_row(sql, params![token, now], |row| {
                    Ok(Opened {
                        salt: row.get(0)?,
                        password: row.get(1)?,
                        copy: row.get(2)?,
                    })
                })
                .optional()?;
            opened.ok_or(StoreError::NotFound(MISSING))
        })
        .await
    }
}
