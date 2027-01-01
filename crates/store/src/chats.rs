//! The chats of the people with the bot of the house, by each service that has one: the services
//! that are connected, who tied which chat, what each message is about and what already arrived.
//! Keys and tokens arrive here already encrypted.

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    ApprovalId, Asked, ConversationId, Language, NoticeWay, PersonId, Role, Sealed, Store,
    StoreError, approvals,
};

/// Messages of one chat remembered, for replies and buttons.
const MOST_MESSAGES: u32 = 200;
/// How long what arrived is remembered. Nothing older is taken, see [`Store::mark_seen`].
pub const SEEN_FOR: i64 = 8 * 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelegramBot {
    pub token: Sealed,
    /// The user name of the bot.
    pub bot: String,
    /// What the screen that connected it was in.
    pub language: Language,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhatsappNumber {
    pub keys: Sealed,
    /// How the service names the number.
    pub phone_id: String,
    /// The number people write to.
    pub number: String,
    pub language: Language,
}

/// The chat one person tied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chat {
    pub way: NoticeWay,
    pub person: PersonId,
    pub chat: String,
    /// Who in it may speak.
    pub user: String,
    pub language: Language,
    /// The next message begins a conversation.
    pub fresh: bool,
    /// When they last wrote, or zero.
    pub heard_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatMessage {
    pub message_id: String,
    pub conversation_id: Option<ConversationId>,
    /// The request its buttons answer.
    pub approval_id: Option<ApprovalId>,
    pub replaceable: bool,
}

/// A chat that waits for the answer of a conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Awaiting {
    pub chat: Chat,
    pub voice: bool,
    /// The channel or thread it was asked in; none for the person's own chat.
    pub place: Option<String>,
}

const CHAT: &str = "c.way, c.person_id, c.chat, c.user, c.language, c.fresh, c.heard_at";
/// A person who was put out has no chat, even if a row were left.
const STILL_IN: &str = "JOIN people p ON p.id = c.person_id AND p.removed_at IS NULL";

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn telegram(&self) -> Result<Option<TelegramBot>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT nonce, token, bot, language FROM telegram";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([], |row| {
                    Ok(TelegramBot {
                        token: sealed(row, 0)?,
                        bot: row.get(2)?,
                        language: row.get(3)?,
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
            forget(connection, NoticeWay::Telegram)?;
            let sql = "INSERT OR REPLACE INTO telegram (id, nonce, token, bot, language)
                VALUES (1, ?1, ?2, ?3, ?4)";
            connection.execute(sql, params![token.nonce, token.value, bot, language])?;
            Ok(())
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
            forget(connection, NoticeWay::Telegram)
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn whatsapp(&self) -> Result<Option<WhatsappNumber>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT nonce, keys, phone_id, number, language FROM whatsapp";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([], |row| {
                    Ok(WhatsappNumber {
                        keys: sealed(row, 0)?,
                        phone_id: row.get(2)?,
                        number: row.get(3)?,
                        language: row.get(4)?,
                    })
                })
                .optional()?)
        })
        .await
    }

    /// Connects a number, tied to nobody yet.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn connect_whatsapp(&self, number: WhatsappNumber) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            forget(connection, NoticeWay::Whatsapp)?;
            let sql = "INSERT OR REPLACE INTO whatsapp
                (id, nonce, keys, phone_id, number, language) VALUES (1, ?1, ?2, ?3, ?4, ?5)";
            let WhatsappNumber {
                keys,
                phone_id,
                number,
                language,
            } = number;
            let values = params![keys.nonce, keys.value, phone_id, number, language];
            connection.execute(sql, values)?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Forgets the number, and everything about it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn disconnect_whatsapp(&self) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("DELETE FROM whatsapp", [])?;
            forget(connection, NoticeWay::Whatsapp)
        };
        self.writer.write(change).await
    }

    /// Forgets every chat of a way, whose bot is no longer the one they were tied to.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn forget_chats(&self, way: NoticeWay) -> Result<(), StoreError> {
        self.writer
            .write(move |connection| forget(connection, way))
            .await
    }

    /// The chats of everybody who is in.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn chats(&self) -> Result<Vec<Chat>, StoreError> {
        self.read(|connection| {
            let sql = format!("SELECT {CHAT} FROM chats c {STILL_IN} ORDER BY c.way, c.person_id");
            let mut query = connection.prepare_cached(&sql)?;
            let chats = query.query_map([], chat_of)?;
            Ok(chats.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// The chat a service names so, when a person who is in tied it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn chat_at(&self, way: NoticeWay, chat: String) -> Result<Option<Chat>, StoreError> {
        self.read(move |connection| {
            let sql =
                format!("SELECT {CHAT} FROM chats c {STILL_IN} WHERE c.way = ?1 AND c.chat = ?2");
            Ok(connection
                .prepare_cached(&sql)?
                .query_row(params![way, chat], chat_of)
                .optional()?)
        })
        .await
    }

    /// The chat of the person who is this `user` there, wherever they write from.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn chat_of_user(
        &self,
        way: NoticeWay,
        user: String,
    ) -> Result<Option<Chat>, StoreError> {
        self.read(move |connection| {
            let sql =
                format!("SELECT {CHAT} FROM chats c {STILL_IN} WHERE c.way = ?1 AND c.user = ?2");
            Ok(connection
                .prepare_cached(&sql)?
                .query_row(params![way, user], chat_of)
                .optional()?)
        })
        .await
    }

    /// Ties a chat to a person who is in, in the place of what either had. `false` when the
    /// person is not in.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn tie_chat(&self, chat: Chat) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| tie(connection, &chat);
        self.writer.write(change).await
    }

    /// Ties a chat as [`Self::tie_chat`] does, unless the chat or who writes in it is tied to
    /// another person, who keeps it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn tie_free_chat(&self, chat: Chat) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM chats
                WHERE way = ?1 AND (chat = ?2 OR user = ?3) AND person_id <> ?4)";
            let values = params![chat.way, chat.chat, chat.user, chat.person];
            let taken: bool = connection.query_row(sql, values, |row| row.get(0))?;
            Ok(!taken && tie(connection, &chat)?)
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn untie_chat(&self, way: NoticeWay, person: PersonId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            drop_chats(
                connection,
                "way = ?1 AND person_id = ?2",
                params![way, person],
            )
        };
        self.writer.write(change).await
    }

    /// Notes what a person just did in their chat.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn heard_chat(
        &self,
        way: NoticeWay,
        person: PersonId,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE chats SET heard_at = ?3 WHERE way = ?1 AND person_id = ?2";
            connection.execute(sql, params![way, person, at])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Whether the next message of a chat begins a conversation.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_fresh(
        &self,
        way: NoticeWay,
        person: PersonId,
        fresh: bool,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE chats SET fresh = ?3 WHERE way = ?1 AND person_id = ?2";
            connection.execute(sql, params![way, person, fresh])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// What a person who is in may do.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn role_of(&self, person: PersonId) -> Result<Option<Role>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT iif(leaves_at IS NULL, role, 'viewer') FROM people
                WHERE id = ?1 AND removed_at IS NULL";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([&person], |row| row.get(0))
                .optional()?)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn keep_chat_message(
        &self,
        way: NoticeWay,
        chat: String,
        message: ChatMessage,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT OR REPLACE INTO chat_messages
                (way, chat, message_id, conversation_id, approval_id, replaceable)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6)";
            connection.prepare_cached(sql)?.execute(params![
                way,
                chat,
                message.message_id,
                message.conversation_id,
                message.approval_id,
                message.replaceable
            ])?;
            let sql = "DELETE FROM chat_messages WHERE seq IN (
                SELECT seq FROM chat_messages WHERE way = ?1 AND chat = ?2
                ORDER BY seq DESC LIMIT -1 OFFSET ?3)";
            connection
                .prepare_cached(sql)?
                .execute(params![way, chat, MOST_MESSAGES])?;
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
        way: NoticeWay,
        chat: String,
        conversation_id: ConversationId,
    ) -> Result<Vec<String>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM chat_messages WHERE way = ?1 AND chat = ?2
                AND conversation_id = ?3 AND replaceable RETURNING message_id";
            let mut query = connection.prepare_cached(sql)?;
            let messages =
                query.query_map(params![way, chat, conversation_id], |row| row.get(0))?;
            Ok(messages.collect::<Result<_, _>>()?)
        };
        self.writer.write(change).await
    }

    /// Takes the buttons of a request from what is remembered, and returns where they were.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn take_buttons(
        &self,
        approval_id: ApprovalId,
    ) -> Result<Vec<(NoticeWay, String, String)>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE chat_messages SET approval_id = NULL WHERE approval_id = ?1
                RETURNING way, chat, message_id";
            messages_of(connection, sql, &approval_id)
        };
        self.writer.write(change).await
    }

    /// The requests that still have buttons in some chat.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn chat_requests(&self) -> Result<Vec<ApprovalId>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT DISTINCT approval_id FROM chat_messages
                WHERE approval_id IS NOT NULL";
            let mut query = connection.prepare_cached(sql)?;
            let requests = query.query_map([], |row| row.get(0))?;
            Ok(requests.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Whether a chat was sent the buttons of a request.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn sent_request(
        &self,
        way: NoticeWay,
        chat: String,
        approval_id: ApprovalId,
    ) -> Result<bool, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM chat_messages
                    WHERE way = ?1 AND chat = ?2 AND approval_id = ?3)
                OR EXISTS (SELECT 1 FROM chat_waiting
                    WHERE way = ?1 AND chat = ?2 AND approval_id = ?3 AND pressable)";
            Ok(connection
                .prepare_cached(sql)?
                .query_row(params![way, chat, approval_id], |row| row.get(0))?)
        })
        .await
    }

    /// Notes that a message of a chat holds a request, with its buttons or without them.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn keep_held(
        &self,
        way: NoticeWay,
        chat: String,
        message_id: String,
        approval_id: ApprovalId,
        pressable: bool,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT OR REPLACE INTO chat_waiting
                (way, chat, message_id, approval_id, pressable) VALUES (?1, ?2, ?3, ?4, ?5)";
            connection.prepare_cached(sql)?.execute(params![
                way,
                chat,
                message_id,
                approval_id,
                pressable
            ])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The latest message of a chat that holds a request still waiting.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn waiting_message(
        &self,
        way: NoticeWay,
        chat: String,
    ) -> Result<Option<String>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT w.message_id FROM chat_waiting w
                JOIN approvals a ON a.id = w.approval_id
                WHERE w.way = ?1 AND w.chat = ?2 AND a.answer IS NULL
                ORDER BY w.seq DESC LIMIT 1";
            let mut query = connection.prepare_cached(sql)?;
            Ok(query
                .query_row(params![way, chat], |row| row.get(0))
                .optional()?)
        })
        .await
    }

    /// The requests a message of a chat holds, in the order it took them, and whether each has
    /// its buttons there.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn held_in(
        &self,
        way: NoticeWay,
        chat: String,
        message_id: String,
    ) -> Result<Vec<(Asked, bool)>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT approval_id, pressable FROM chat_waiting
                WHERE way = ?1 AND chat = ?2 AND message_id = ?3 ORDER BY seq";
            let mut query = connection.prepare_cached(sql)?;
            let held = query
                .query_map(params![way, chat, message_id], |row| {
                    Ok((row.get::<_, ApprovalId>(0)?, row.get(1)?))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            held.into_iter()
                .map(|(id, pressable)| Ok((approvals::one(connection, &id)?, pressable)))
                .collect()
        })
        .await
    }

    /// The messages of the chats that hold a request.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn holding(
        &self,
        approval_id: ApprovalId,
    ) -> Result<Vec<(NoticeWay, String, String)>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT way, chat, message_id FROM chat_waiting WHERE approval_id = ?1";
            messages_of(connection, sql, &approval_id)
        })
        .await
    }

    /// The requests answered that some message still holds as one that waits.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn answered_held(&self) -> Result<Vec<Asked>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT DISTINCT w.approval_id FROM chat_waiting w
                JOIN approvals a ON a.id = w.approval_id WHERE a.answer IS NOT NULL";
            let mut query = connection.prepare_cached(sql)?;
            let ids = query
                .query_map([], |row| row.get::<_, ApprovalId>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            ids.iter()
                .map(|id| approvals::one(connection, id))
                .collect()
        })
        .await
    }

    /// Forgets the messages that hold nothing that still waits.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn forget_held(&self) -> Result<(), StoreError> {
        let change = |connection: &Connection| {
            let sql = "DELETE FROM chat_waiting WHERE (way, chat, message_id) NOT IN (
                SELECT w.way, w.chat, w.message_id FROM chat_waiting w
                JOIN approvals a ON a.id = w.approval_id WHERE a.answer IS NULL)";
            connection.prepare_cached(sql)?.execute([])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The conversation a message of a chat is about, or without one, that of the latest.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn chat_conversation(
        &self,
        way: NoticeWay,
        chat: String,
        message_id: Option<String>,
    ) -> Result<Option<ConversationId>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT m.conversation_id FROM chat_messages m
                JOIN conversations c ON c.id = m.conversation_id AND c.removed_at IS NULL
                WHERE m.way = ?1 AND m.chat = ?2 AND (?3 IS NULL OR m.message_id = ?3)
                ORDER BY m.seq DESC LIMIT 1";
            Ok(connection
                .prepare_cached(sql)?
                .query_row(params![way, chat, message_id], |row| row.get(0))
                .optional()?)
        })
        .await
    }

    /// The answers of a conversation go to this chat until no more comes.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn await_answer(
        &self,
        way: NoticeWay,
        person: PersonId,
        conversation_id: ConversationId,
        voice: bool,
        place: Option<String>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT OR REPLACE INTO chat_awaiting
                (way, person_id, conversation_id, voice, place) VALUES (?1, ?2, ?3, ?4, ?5)";
            let place = place.unwrap_or_default();
            connection.execute(sql, params![way, person, conversation_id, voice, place])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The chats that wait for the answers of a conversation.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn awaiting(
        &self,
        conversation_id: ConversationId,
    ) -> Result<Vec<Awaiting>, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "SELECT {CHAT}, a.voice, a.place FROM chat_awaiting a
                JOIN chats c ON c.way = a.way AND c.person_id = a.person_id
                {STILL_IN} WHERE a.conversation_id = ?1"
            );
            let mut query = connection.prepare_cached(&sql)?;
            let awaiting = query.query_map([&conversation_id], |row| {
                Ok(Awaiting {
                    chat: chat_of(row)?,
                    voice: row.get(7)?,
                    place: Some(row.get::<_, String>(8)?).filter(|place| !place.is_empty()),
                })
            })?;
            Ok(awaiting.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn stop_awaiting(&self, conversation_id: ConversationId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM chat_awaiting WHERE conversation_id = ?1";
            connection.execute(sql, [conversation_id])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Whether what a service names `key` was already done.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn seen(&self, way: NoticeWay, key: String) -> Result<bool, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM chat_seen WHERE way = ?1 AND key = ?2)";
            Ok(connection
                .prepare_cached(sql)?
                .query_row(params![way, key], |row| row.get(0))?)
        })
        .await
    }

    /// Notes that it was done, and forgets what is older than [`SEEN_FOR`].
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn mark_seen(&self, way: NoticeWay, key: String, at: i64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT OR IGNORE INTO chat_seen (way, key, at) VALUES (?1, ?2, ?3)";
            connection.execute(sql, params![way, key, at])?;
            connection.execute("DELETE FROM chat_seen WHERE at < ?1", [at - SEEN_FOR])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}

/// The messages a statement about one request names: the way, the chat and the message.
fn messages_of(
    connection: &Connection,
    sql: &str,
    approval_id: &ApprovalId,
) -> Result<Vec<(NoticeWay, String, String)>, StoreError> {
    let mut query = connection.prepare_cached(sql)?;
    let messages = query.query_map([approval_id], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
    })?;
    Ok(messages.collect::<Result<_, _>>()?)
}

/// Takes chats away, with what was remembered of them.
pub(crate) fn drop_chats(
    connection: &Connection,
    which: &str,
    values: impl rusqlite::Params + Copy,
) -> Result<(), StoreError> {
    for table in ["chat_messages", "chat_waiting"] {
        let messages = format!(
            "DELETE FROM {table} WHERE (way, chat) IN (SELECT way, chat FROM chats WHERE {which})"
        );
        connection.execute(&messages, values)?;
    }
    let awaiting = format!(
        "DELETE FROM chat_awaiting WHERE (way, person_id) IN
            (SELECT way, person_id FROM chats WHERE {which})"
    );
    connection.execute(&awaiting, values)?;
    connection.execute(&format!("DELETE FROM chats WHERE {which}"), values)?;
    Ok(())
}

/// Takes away everything of a way.
fn forget(connection: &Connection, way: NoticeWay) -> Result<(), StoreError> {
    drop_chats(connection, "way = ?1", [way])?;
    for table in [
        "chat_messages",
        "chat_waiting",
        "chat_awaiting",
        "chat_seen",
    ] {
        connection.execute(&format!("DELETE FROM {table} WHERE way = ?1"), [way])?;
    }
    Ok(())
}

fn tie(connection: &Connection, chat: &Chat) -> Result<bool, StoreError> {
    let Chat {
        way,
        person,
        chat,
        user,
        language,
        fresh: _,
        heard_at,
    } = chat;
    drop_chats(connection, "way = ?1 AND chat = ?2", params![way, chat])?;
    drop_chats(
        connection,
        "way = ?1 AND person_id = ?2",
        params![way, person],
    )?;
    let sql = "INSERT INTO chats (way, person_id, chat, user, language, heard_at)
        SELECT ?1, id, ?3, ?4, ?5, ?6 FROM people WHERE id = ?2 AND removed_at IS NULL";
    let values = params![way, person, chat, user, language, heard_at];
    Ok(connection.execute(sql, values)? > 0)
}

fn chat_of(row: &Row<'_>) -> rusqlite::Result<Chat> {
    Ok(Chat {
        way: row.get(0)?,
        person: row.get(1)?,
        chat: row.get(2)?,
        user: row.get(3)?,
        language: row.get(4)?,
        fresh: row.get(5)?,
        heard_at: row.get(6)?,
    })
}

pub(crate) fn sealed(row: &Row<'_>, first: usize) -> rusqlite::Result<Sealed> {
    Ok(Sealed {
        nonce: row.get(first)?,
        value: row.get(first + 1)?,
        tail: String::new(),
    })
}
