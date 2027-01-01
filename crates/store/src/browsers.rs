//! The browsers that entered.

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{BrowserId, PersonId, Role, Store, StoreError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Browser {
    pub id: BrowserId,
    pub name: String,
    pub seen_at: i64,
    /// Whose it is.
    pub person_id: PersonId,
    /// The extension of a browser, which does not open the screen.
    pub extension: bool,
    /// Came in through the account.
    pub anywhere: bool,
}

impl Store {
    /// What tells the data of this server from that of any other.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn server_id(&self) -> Result<String, StoreError> {
        self.read(|connection| {
            let sql = "SELECT server_id FROM settings";
            Ok(connection.query_row(sql, [], |row| row.get(0))?)
        })
        .await
    }

    /// What the person chose about the terminal in the browser.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn terminal_choice(&self) -> Result<Option<bool>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT terminal FROM settings";
            Ok(connection.query_row(sql, [], |row| row.get(0))?)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_terminal_choice(&self, on: Option<bool>) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("UPDATE settings SET terminal = ?1", [on])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Adds a browser, and forgets the ones not seen since `expired`.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn add_browser(
        &self,
        token_hash: [u8; 32],
        browser: Browser,
        expired: i64,
    ) -> Result<(), StoreError> {
        let change =
            move |connection: &Connection| Ok(add(connection, token_hash, &browser, expired)?);
        self.writer.write(change).await
    }

    /// The browser with this token and what its person may do, when it was seen after `expired`
    /// and the person was not removed. The key of an extension is only found as `extension`, and
    /// that of a screen only as not one.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn browser(
        &self,
        token_hash: [u8; 32],
        expired: i64,
        extension: bool,
    ) -> Result<Option<(Browser, Role, bool)>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT b.id, b.name, b.seen_at, b.person_id, b.extension, b.anywhere,
                    iif(p.guest_of IS NOT NULL, 'guest', iif(p.leaves_at IS NULL, p.role, 'viewer')),
                    p.answers
                FROM browsers b JOIN people p ON p.id = b.person_id
                WHERE b.token_hash = ?1 AND b.seen_at > ?2 AND b.extension = ?3
                    AND p.removed_at IS NULL";
            let mut query = connection.prepare_cached(sql)?;
            let found = query.query_row(params![token_hash, expired, extension], |row| {
                Ok((read_browser(row)?, row.get(6)?, row.get(7)?))
            });
            Ok(found.optional()?)
        })
        .await
    }

    /// Every browser seen after `expired`, the latest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn browsers(&self, expired: i64) -> Result<Vec<Browser>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT id, name, seen_at, person_id, extension, anywhere FROM browsers
                WHERE seen_at > ?1 ORDER BY seen_at DESC, id";
            let mut query = connection.prepare_cached(sql)?;
            let browsers = query.query_map([expired], read_browser)?;
            Ok(browsers.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Notes that a browser is in use, and so its person, when the last note is older than
    /// `stale`.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn see_browser(&self, id: BrowserId, at: i64, stale: i64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE browsers SET seen_at = ?2 WHERE id = ?1 AND seen_at <= ?3";
            let noted = connection
                .prepare_cached(sql)?
                .execute(params![id, at, stale])?;
            if noted > 0 {
                let sql = "UPDATE people SET seen_at = ?2
                    WHERE id = (SELECT person_id FROM browsers WHERE id = ?1)";
                connection.prepare_cached(sql)?.execute(params![id, at])?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Ends a browser. With `of`, only one of that person: `false` when it is of another.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_browser(
        &self,
        id: BrowserId,
        of: Option<PersonId>,
    ) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM browsers WHERE id = ?1 AND (?2 IS NULL OR person_id = ?2)";
            Ok(connection.execute(sql, params![id, of])? > 0)
        };
        self.writer.write(change).await
    }
}

/// Adds a browser, and forgets the ones not seen since `expired`.
pub(crate) fn add(
    connection: &Connection,
    token_hash: [u8; 32],
    browser: &Browser,
    expired: i64,
) -> rusqlite::Result<()> {
    connection.execute("DELETE FROM browsers WHERE seen_at <= ?1", [expired])?;
    let sql = "INSERT INTO browsers (id, token_hash, name, seen_at, person_id, extension, anywhere)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)";
    let Browser {
        id,
        name,
        seen_at,
        person_id,
        extension,
        anywhere,
    } = browser;
    let values = params![
        id, token_hash, name, seen_at, person_id, extension, anywhere
    ];
    connection.execute(sql, values)?;
    Ok(())
}

pub(crate) fn of(connection: &Connection, person: &PersonId) -> rusqlite::Result<Vec<BrowserId>> {
    let sql = "SELECT id FROM browsers WHERE person_id = ?1";
    connection
        .prepare_cached(sql)?
        .query_map([person], |row| row.get(0))?
        .collect()
}

fn read_browser(row: &Row<'_>) -> rusqlite::Result<Browser> {
    Ok(Browser {
        id: row.get(0)?,
        name: row.get(1)?,
        seen_at: row.get(2)?,
        person_id: row.get(3)?,
        extension: row.get(4)?,
        anywhere: row.get(5)?,
    })
}
