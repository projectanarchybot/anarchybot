//! The keys other programs ask the bots with, and what they asked.

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    AgentId, Autonomy, Ceiling, Conversation, ConversationId, Errand, NewMessage, PersonId, Store,
    StoreError, Tools, TurnId, conversations,
};

/// Asks listed of one key.
const LISTED: i64 = 50;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppKey {
    pub id: String,
    pub name: String,
    pub person: PersonId,
    pub bots: Vec<AgentId>,
    /// Absent when it has no date to end.
    pub until: Option<i64>,
}

/// Where the answer to something asked stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppAnswer {
    Working,
    Done(String),
    /// It asked for what an app may not.
    Refused,
    Failed,
}

/// One thing an app asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppAsk {
    pub number: i64,
    pub at: i64,
    pub text: String,
    /// Absent when it was refused before any bot was asked.
    pub conversation_id: Option<ConversationId>,
    pub bot: Option<AgentId>,
    pub refused: bool,
    /// How long the answer took, once it ended.
    pub took_ms: Option<i64>,
}

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn app_keys(&self) -> Result<Vec<AppKey>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT id, name, person_id, bots, until FROM app_keys ORDER BY name";
            let mut query = connection.prepare_cached(sql)?;
            let keys = query.query_map([], read_key)?;
            Ok(keys.collect::<rusqlite::Result<_>>()?)
        })
        .await
    }

    /// Only the hash of the key is kept.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn add_app_key(&self, key: AppKey, hash: Vec<u8>) -> Result<(), StoreError> {
        let bots = serde_json::to_string(&key.bots).map_err(std::io::Error::other)?;
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO app_keys (id, name, token_hash, person_id, bots, until)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6)";
            connection.execute(
                sql,
                params![key.id, key.name, hash, key.person, bots, key.until],
            )?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The key with this hash, while it is good.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn app_key(&self, hash: Vec<u8>, at: i64) -> Result<Option<AppKey>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT k.id, k.name, k.person_id, k.bots, k.until FROM app_keys k
                JOIN people p ON p.id = k.person_id AND p.removed_at IS NULL
                WHERE k.token_hash = ?1 AND (k.until IS NULL OR k.until > ?2)";
            let found = connection.query_row(sql, params![hash, at], read_key);
            Ok(found.optional()?)
        })
        .await
    }

    /// Takes a key away, with what is kept of what it asked. Returns the conversations where a
    /// bot is still answering it, which are deleted with the others of the key.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_app_key(&self, id: String) -> Result<Vec<ConversationId>, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT id FROM conversations WHERE app_key = ?1 AND removed_at IS NULL";
            let conversations = connection
                .prepare(sql)?
                .query_map([&id], |row| row.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            connection.execute("DELETE FROM app_keys WHERE id = ?1", [&id])?;
            Ok(conversations)
        };
        self.writer.write(change).await
    }

    /// Asks a bot in a conversation of its own, in the name of the app of `key`. Returns the
    /// number of what was asked.
    ///
    /// # Errors
    ///
    /// Fails when the key is gone or the database cannot be written.
    pub async fn app_ask(
        &self,
        key: AppKey,
        conversation: Conversation,
        message: NewMessage,
        bot: AgentId,
    ) -> Result<i64, StoreError> {
        let change = move |connection: &Connection| {
            let id = conversation.id.clone();
            let message_id = message.id.clone();
            conversations::create(connection, conversation, &message, &[bot], None)?;
            connection.execute(
                "UPDATE conversations SET app_key = ?2 WHERE id = ?1",
                params![id, key.id],
            )?;
            connection.execute(
                "UPDATE messages SET app = ?2 WHERE id = ?1",
                params![message_id, key.name],
            )?;
            let sql = "INSERT INTO app_asks (key_id, at, text, conversation_id)
                VALUES (?1, ?2, ?3, ?4)";
            connection.execute(sql, params![key.id, message.at, message.text, id])?;
            Ok(connection.last_insert_rowid())
        };
        self.writer.write(change).await
    }

    /// Notes something asked that was refused before any bot was asked.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn app_refused(&self, key: String, at: i64, text: String) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO app_asks (key_id, at, text, refused) VALUES (?1, ?2, ?3, 1)";
            connection.execute(sql, params![key, at, text])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Notes that a turn answering an app tried what it may not do.
    pub fn refused_in(&self, turn: TurnId) {
        self.writer.write_later(move |connection| {
            let sql = "UPDATE app_asks SET refused = 1 WHERE conversation_id =
                (SELECT conversation_id FROM turns WHERE id = ?1)";
            connection.execute(sql, [turn.0])?;
            Ok(())
        });
    }

    /// Where the answer to what the key `key` asked stands. Only what it asked itself.
    ///
    /// # Errors
    ///
    /// Fails when the key asked nothing with this number.
    pub async fn app_answer(&self, key: String, number: i64) -> Result<AppAnswer, StoreError> {
        let mask = self.mask();
        self.read(move |connection| {
            let sql = "SELECT a.refused, t.state, m.text FROM app_asks a
                LEFT JOIN turns t ON t.id =
                    (SELECT max(id) FROM turns WHERE conversation_id = a.conversation_id)
                LEFT JOIN messages m ON m.seq = t.answer
                WHERE a.seq = ?1 AND a.key_id = ?2";
            let found = connection
                .query_row(sql, params![number, key], |row| {
                    let state: Option<String> = row.get(1)?;
                    let text: Option<String> = row.get(2)?;
                    Ok((row.get::<_, bool>(0)?, state, text.unwrap_or_default()))
                })
                .optional()?;
            let (refused, state, text) = found.ok_or(StoreError::NotFound("request"))?;
            Ok(match state.as_deref() {
                Some("queued" | "running") => AppAnswer::Working,
                // It tried what it may not: nothing it says of that is taken for done.
                _ if refused => AppAnswer::Refused,
                Some("done") => AppAnswer::Done(mask.apply(&text).into_owned()),
                _ => AppAnswer::Failed,
            })
        })
        .await
    }

    /// What a key asked, the latest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn app_asks(&self, key: String) -> Result<Vec<AppAsk>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT a.seq, a.at, a.text, a.conversation_id, a.refused, t.agent_id,
                    t.ended_at - a.at
                FROM app_asks a LEFT JOIN turns t ON t.id =
                    (SELECT min(id) FROM turns WHERE conversation_id = a.conversation_id)
                WHERE a.key_id = ?1 ORDER BY a.seq DESC LIMIT ?2";
            let mut query = connection.prepare_cached(sql)?;
            let asks = query.query_map(params![key, LISTED], |row| {
                Ok(AppAsk {
                    number: row.get(0)?,
                    at: row.get(1)?,
                    text: row.get(2)?,
                    conversation_id: row.get(3)?,
                    refused: row.get(4)?,
                    bot: row.get(5)?,
                    took_ms: row.get(6)?,
                })
            })?;
            Ok(asks.collect::<rusqlite::Result<_>>()?)
        })
        .await
    }
}

fn read_key(row: &Row<'_>) -> rusqlite::Result<AppKey> {
    let bots: String = row.get(3)?;
    let bots = serde_json::from_str(&bots).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(3, rusqlite::types::Type::Text, error.into())
    })?;
    Ok(AppKey {
        id: row.get(0)?,
        name: row.get(1)?,
        person: row.get(2)?,
        bots,
        until: row.get(4)?,
    })
}

/// What a turn is held to when what it answers came from an app: it reads in the folder of the bot
/// and nothing else. `None` when the latest message a person wrote there is not from an app.
pub(crate) fn errand(
    connection: &Connection,
    conversation_id: &ConversationId,
    until: i64,
    turn: TurnId,
    folder: &str,
) -> rusqlite::Result<Option<Errand>> {
    let sql = "SELECT app, text FROM messages
        WHERE conversation_id = ?1 AND agent_id IS NULL AND seq <= ?2 ORDER BY seq DESC LIMIT 1";
    let latest: Option<(Option<String>, String)> = connection
        .prepare_cached(sql)?
        .query_row(params![conversation_id, until], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .optional()?;
    let Some((Some(app), task)) = latest else {
        return Ok(None);
    };
    Ok(Some(Errand {
        from: app,
        task,
        outside: true,
        own: false,
        ceiling: Ceiling {
            autonomy: Autonomy::Read,
            tools: Tools {
                files: true,
                commands: false,
                web: false,
                browser: false,
                calendar: false,
                mail: false,
                connectors: Vec::new(),
                skills: Vec::new(),
            },
            secrets: Vec::new(),
            folder: folder.to_owned(),
            chain: Vec::new(),
            depth: 0,
            root: turn,
            // Another program changes nothing at all, which `outside` says.
            fed: false,
        },
    }))
}
