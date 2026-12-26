//! What the person wants to be told about and where their browsers are reached. Keys arrive here
//! already encrypted.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::{BrowserId, Language, NoticeWay, PersonId, Sealed, Store, StoreError, chats::sealed};

/// Browsers told at once. The oldest gives way to a new one.
const MOST_SUBSCRIPTIONS: u32 = 20;

/// Which events one way tells about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoticeKinds {
    pub requests: bool,
    /// Answers that ended or failed.
    pub answers: bool,
    pub routines: bool,
    /// The limit of the whole team for the month, near its end and at it.
    pub limit: bool,
    /// The reminders of the things.
    pub reminders: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoticePreferences {
    pub push: NoticeKinds,
    pub telegram: NoticeKinds,
    pub whatsapp: NoticeKinds,
    pub slack: NoticeKinds,
    pub discord: NoticeKinds,
    /// Whether a notice carries the beginning of what was said.
    pub with_text: bool,
    /// Whether what was not read after a while is reminded in Telegram.
    pub remind_unread: bool,
}

impl NoticePreferences {
    /// What is told by one way.
    #[must_use]
    pub const fn of(&self, way: NoticeWay) -> NoticeKinds {
        match way {
            NoticeWay::Push => self.push,
            NoticeWay::Telegram => self.telegram,
            NoticeWay::Whatsapp => self.whatsapp,
            NoticeWay::Slack => self.slack,
            NoticeWay::Discord => self.discord,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushSubscription {
    pub browser_id: BrowserId,
    pub endpoint: String,
    pub p256dh: String,
    pub auth: String,
    pub language: Language,
}

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn notice_preferences(&self) -> Result<NoticePreferences, StoreError> {
        self.read(|connection| {
            let kinds = |way: NoticeWay| {
                let sql = "SELECT requests, answers, routines, spending, reminders
                    FROM notice_ways WHERE way = ?1";
                connection.prepare_cached(sql)?.query_row([way], |row| {
                    Ok(NoticeKinds {
                        requests: row.get(0)?,
                        answers: row.get(1)?,
                        routines: row.get(2)?,
                        limit: row.get(3)?,
                        reminders: row.get(4)?,
                    })
                })
            };
            let sql = "SELECT notice_text, remind_unread FROM settings";
            let (with_text, remind_unread) =
                connection.query_row(sql, [], |row| Ok((row.get(0)?, row.get(1)?)))?;
            Ok(NoticePreferences {
                push: kinds(NoticeWay::Push)?,
                telegram: kinds(NoticeWay::Telegram)?,
                whatsapp: kinds(NoticeWay::Whatsapp)?,
                slack: kinds(NoticeWay::Slack)?,
                discord: kinds(NoticeWay::Discord)?,
                with_text,
                remind_unread,
            })
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_notice_kinds(
        &self,
        way: NoticeWay,
        kinds: NoticeKinds,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE notice_ways
                SET requests = ?2, answers = ?3, routines = ?4, spending = ?5, reminders = ?6
                WHERE way = ?1";
            let NoticeKinds {
                requests,
                answers,
                routines,
                limit,
                reminders,
            } = kinds;
            let values = params![way, requests, answers, routines, limit, reminders];
            connection.execute(sql, values)?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_notice_text(&self, with_text: bool) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("UPDATE settings SET notice_text = ?1", [with_text])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_remind_unread(&self, remind: bool) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("UPDATE settings SET remind_unread = ?1", [remind])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn push_key(&self) -> Result<Option<Sealed>, StoreError> {
        self.read(push_key).await
    }

    /// Keeps the key in the place of `unreadable`, unless another did it first. Returns the one that
    /// stands. The subscriptions made with one that is gone would never be reached again.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn keep_push_key(
        &self,
        key: Sealed,
        unreadable: Option<Sealed>,
    ) -> Result<Sealed, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE settings SET vapid_nonce = ?1, vapid_key = ?2
                WHERE vapid_key IS ?3";
            let old = unreadable.map(|old| old.value);
            let changed = connection.execute(sql, params![key.nonce, key.value, old])? > 0;
            if changed && old.is_some() {
                connection.execute("DELETE FROM push_subscriptions", [])?;
            }
            push_key(connection)?.ok_or(StoreError::NotFound("push key"))
        };
        self.writer.write(change).await
    }

    /// Takes the place of what this browser or address had.
    ///
    /// # Errors
    ///
    /// Fails when there is no such browser.
    pub async fn subscribe(
        &self,
        subscription: PushSubscription,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let PushSubscription {
                browser_id,
                endpoint,
                p256dh,
                auth,
                language,
            } = subscription;
            let sql = "DELETE FROM push_subscriptions WHERE browser_id = ?1 OR endpoint = ?2";
            connection.execute(sql, params![browser_id, endpoint])?;
            let sql = "INSERT INTO push_subscriptions
                (browser_id, endpoint, p256dh, auth, language, created_at)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6)";
            let values = params![browser_id, endpoint, p256dh, auth, language, at];
            connection.execute(sql, values)?;
            let sql = "DELETE FROM push_subscriptions WHERE browser_id IN (
                SELECT browser_id FROM push_subscriptions
                ORDER BY created_at DESC, browser_id LIMIT -1 OFFSET ?1)";
            connection.execute(sql, [MOST_SUBSCRIPTIONS])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn unsubscribe(&self, browser_id: BrowserId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM push_subscriptions WHERE browser_id = ?1";
            connection.execute(sql, [browser_id])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The push service said the address is gone.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn forget_endpoint(&self, endpoint: String) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM push_subscriptions WHERE endpoint = ?1";
            connection.execute(sql, [endpoint])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Those of the browser sessions seen after `expired`, of everybody or of one person.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn subscriptions(
        &self,
        expired: i64,
        of: Option<PersonId>,
    ) -> Result<Vec<(PersonId, PushSubscription)>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT s.browser_id, s.endpoint, s.p256dh, s.auth, s.language, b.person_id
                FROM push_subscriptions s JOIN browsers b ON b.id = s.browser_id
                WHERE b.seen_at > ?1 AND (?2 IS NULL OR b.person_id = ?2)";
            let mut query = connection.prepare_cached(sql)?;
            let subscriptions = query.query_map(params![expired, of], |row| {
                let subscription = PushSubscription {
                    browser_id: row.get(0)?,
                    endpoint: row.get(1)?,
                    p256dh: row.get(2)?,
                    auth: row.get(3)?,
                    language: row.get(4)?,
                };
                Ok((row.get(5)?, subscription))
            })?;
            Ok(subscriptions.collect::<Result<_, _>>()?)
        })
        .await
    }
}

fn push_key(connection: &Connection) -> Result<Option<Sealed>, StoreError> {
    let sql = "SELECT vapid_nonce, vapid_key FROM settings WHERE vapid_key IS NOT NULL";
    Ok(connection
        .query_row(sql, [], |row| sealed(row, 0))
        .optional()?)
}
