//! What the person wants to be told about, where their browsers are reached, and the Telegram bot.
//! Keys and tokens arrive here already encrypted.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use crate::{
    ApprovalId, BrowserId, ConversationId, Language, NoticeWay, PersonId, Sealed, Store, StoreError,
};

/// Browsers told at once. The oldest gives way to a new one.
const MOST_SUBSCRIPTIONS: u32 = 20;
/// Messages of the bot remembered, for replies and buttons.
const MOST_MESSAGES: u32 = 200;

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
    /// Whether a notice carries the beginning of what was said.
    pub with_text: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushSubscription {
    pub browser_id: BrowserId,
    pub endpoint: String,
    pub p256dh: String,
    pub auth: String,
    pub language: Language,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelegramLink {
    pub token: Sealed,
    /// The user name of the bot.
    pub bot: String,
    /// The one chat and person it answers to, once tied.
    pub tied: Option<(i64, i64)>,
    pub language: Language,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelegramMessage {
    pub message_id: i64,
    pub conversation_id: Option<ConversationId>,
    /// The request its buttons answer.
    pub approval_id: Option<ApprovalId>,
    pub replaceable: bool,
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
            let sql = "SELECT notice_text FROM settings";
            Ok(NoticePreferences {
                push: kinds(NoticeWay::Push)?,
                telegram: kinds(NoticeWay::Telegram)?,
                with_text: connection.query_row(sql, [], |row| row.get(0))?,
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

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn telegram(&self) -> Result<Option<TelegramLink>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT nonce, token, bot, chat_id, user_id, language FROM telegram";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([], |row| {
                    let chat: Option<i64> = row.get(3)?;
                    let user: Option<i64> = row.get(4)?;
                    Ok(TelegramLink {
                        token: sealed(row, 0)?,
                        bot: row.get(2)?,
                        tied: chat.zip(user),
                        language: row.get(5)?,
                    })
                })
                .optional()?)
        })
        .await
    }

    /// Connects a bot, tied to nobody yet.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn connect_telegram(
        &self,
        token: Sealed,
        bot: String,
        language: Language,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("DELETE FROM telegram_messages", [])?;
            let sql = "INSERT OR REPLACE INTO telegram (id, nonce, token, bot, language)
                VALUES (1, ?1, ?2, ?3, ?4)";
            connection.execute(sql, params![token.nonce, token.value, bot, language])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Ties the bot to a chat, when it is tied to none.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn tie_telegram(&self, chat: i64, user: i64) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE telegram SET chat_id = ?1, user_id = ?2 WHERE chat_id IS NULL";
            Ok(connection.execute(sql, [chat, user])? > 0)
        };
        self.writer.write(change).await
    }

    /// Forgets the bot, and everything about it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn disconnect_telegram(&self) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("DELETE FROM telegram", [])?;
            connection.execute("DELETE FROM telegram_messages", [])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn keep_telegram_message(&self, message: TelegramMessage) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT OR REPLACE INTO telegram_messages
                (message_id, conversation_id, approval_id, replaceable) VALUES (?1, ?2, ?3, ?4)";
            connection.execute(
                sql,
                params![
                    message.message_id,
                    message.conversation_id,
                    message.approval_id,
                    message.replaceable
                ],
            )?;
            let sql = "DELETE FROM telegram_messages WHERE message_id IN (
                SELECT message_id FROM telegram_messages
                ORDER BY message_id DESC LIMIT -1 OFFSET ?1)";
            connection.execute(sql, [MOST_MESSAGES])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Forgets the notices of a conversation that a new one replaces, and returns their messages.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn take_replaced(
        &self,
        conversation_id: ConversationId,
    ) -> Result<Vec<i64>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM telegram_messages WHERE conversation_id = ?1 AND replaceable
                RETURNING message_id";
            let mut query = connection.prepare_cached(sql)?;
            let messages = query.query_map([&conversation_id], |row| row.get(0))?;
            Ok(messages.collect::<Result<_, _>>()?)
        };
        self.writer.write(change).await
    }

    /// Takes the buttons of a request from what is remembered, and returns its messages.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn take_buttons(&self, approval_id: ApprovalId) -> Result<Vec<i64>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE telegram_messages SET approval_id = NULL WHERE approval_id = ?1
                RETURNING message_id";
            let mut query = connection.prepare_cached(sql)?;
            let messages = query.query_map([&approval_id], |row| row.get(0))?;
            Ok(messages.collect::<Result<_, _>>()?)
        };
        self.writer.write(change).await
    }

    /// The requests that still have buttons in the chat.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn telegram_requests(&self) -> Result<Vec<ApprovalId>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT approval_id FROM telegram_messages WHERE approval_id IS NOT NULL";
            let mut query = connection.prepare_cached(sql)?;
            let requests = query.query_map([], |row| row.get(0))?;
            Ok(requests.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// The conversation a message of the bot is about, or without one, that of the latest.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn telegram_conversation(
        &self,
        message_id: Option<i64>,
    ) -> Result<Option<ConversationId>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT conversation_id FROM telegram_messages
                WHERE conversation_id IS NOT NULL AND (?1 IS NULL OR message_id = ?1)
                ORDER BY message_id DESC LIMIT 1";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([message_id], |row| row.get(0))
                .optional()?)
        })
        .await
    }
}

fn sealed(row: &Row<'_>, first: usize) -> rusqlite::Result<Sealed> {
    Ok(Sealed {
        nonce: row.get(first)?,
        value: row.get(first + 1)?,
        tail: String::new(),
    })
}

fn push_key(connection: &Connection) -> Result<Option<Sealed>, StoreError> {
    let sql = "SELECT vapid_nonce, vapid_key FROM settings WHERE vapid_key IS NOT NULL";
    Ok(connection
        .query_row(sql, [], |row| sealed(row, 0))
        .optional()?)
}
