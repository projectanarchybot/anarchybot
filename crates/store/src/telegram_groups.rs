//! The groups of Telegram a bot was called in, each allowed or not by the person it is of.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::{PersonId, Store, StoreError};

/// Groups a person may have waiting or allowed: more than anyone is in by choice.
const MOST_GROUPS: u32 = 50;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TelegramGroup {
    pub chat: String,
    pub title: String,
    pub allowed: bool,
}

impl Store {
    /// Keeps a group a tied person called the bot in. One another person brought stays theirs.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn seen_group(
        &self,
        chat: String,
        person: PersonId,
        title: String,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO telegram_groups (chat, person, title, seen_at)
                SELECT ?1, ?2, ?3, ?4
                WHERE (SELECT count(*) FROM telegram_groups WHERE person = ?2) < ?5
                    OR EXISTS (SELECT 1 FROM telegram_groups WHERE chat = ?1)
                ON CONFLICT (chat) DO UPDATE SET title = ?3, seen_at = ?4";
            connection.execute(sql, params![chat, person, title, at, MOST_GROUPS])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Who allowed a group.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn group_allowed_by(&self, chat: String) -> Result<Option<PersonId>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT person FROM telegram_groups WHERE chat = ?1 AND allowed";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([chat], |row| row.get(0))
                .optional()?)
        })
        .await
    }

    /// The groups of a person, by name.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn telegram_groups(
        &self,
        person: PersonId,
    ) -> Result<Vec<TelegramGroup>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT chat, title, allowed FROM telegram_groups WHERE person = ?1
                ORDER BY title COLLATE NOCASE, chat";
            let found = connection
                .prepare_cached(sql)?
                .query_map([person], |row| {
                    Ok(TelegramGroup {
                        chat: row.get(0)?,
                        title: row.get(1)?,
                        allowed: row.get(2)?,
                    })
                })?
                .collect::<rusqlite::Result<_>>()?;
            Ok(found)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the person has no such group.
    pub async fn allow_group(
        &self,
        person: PersonId,
        chat: String,
        allowed: bool,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE telegram_groups SET allowed = ?3 WHERE chat = ?1 AND person = ?2";
            match connection.execute(sql, params![chat, person, allowed])? {
                0 => Err(StoreError::NotFound("group")),
                _ => Ok(()),
            }
        };
        self.writer.write(change).await
    }
}
