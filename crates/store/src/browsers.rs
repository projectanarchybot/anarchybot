//! The browsers that entered.

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{BrowserId, Store, StoreError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Browser {
    pub id: BrowserId,
    pub name: String,
    pub seen_at: i64,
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
        let change = move |connection: &Connection| {
            connection.execute("DELETE FROM browsers WHERE seen_at <= ?1", [expired])?;
            let sql = "INSERT INTO browsers (id, token_hash, name, seen_at)
                VALUES (?1, ?2, ?3, ?4)";
            let Browser { id, name, seen_at } = browser;
            connection.execute(sql, params![id, token_hash, name, seen_at])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The browser with this token, when it was seen after `expired`.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn browser(
        &self,
        token_hash: [u8; 32],
        expired: i64,
    ) -> Result<Option<Browser>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT id, name, seen_at FROM browsers
                WHERE token_hash = ?1 AND seen_at > ?2";
            let mut query = connection.prepare_cached(sql)?;
            let found = query.query_row(params![token_hash, expired], read_browser);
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
            let sql = "SELECT id, name, seen_at FROM browsers
                WHERE seen_at > ?1 ORDER BY seen_at DESC, id";
            let mut query = connection.prepare_cached(sql)?;
            let browsers = query.query_map([expired], read_browser)?;
            Ok(browsers.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Notes that a browser is in use, when the last note is older than `stale`.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn see_browser(&self, id: BrowserId, at: i64, stale: i64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE browsers SET seen_at = ?2 WHERE id = ?1 AND seen_at <= ?3";
            connection
                .prepare_cached(sql)?
                .execute(params![id, at, stale])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_browser(&self, id: BrowserId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("DELETE FROM browsers WHERE id = ?1", [id])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}

fn read_browser(row: &Row<'_>) -> rusqlite::Result<Browser> {
    Ok(Browser {
        id: row.get(0)?,
        name: row.get(1)?,
        seen_at: row.get(2)?,
    })
}
