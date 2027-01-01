//! How much of what a bot reads at once a conversation takes, as the engine told at the end of
//! its last answer, and what the server knows of the parts of it.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{AgentId, ConversationId, Engine, Store, StoreError};

/// Characters that make a token, near enough for an estimate.
const CHARS_PER_TOKEN: u32 = 4;
/// What a picture takes, near enough.
const PICTURE_TOKENS: u32 = 1_500;
/// What a page of a document takes, near enough.
const PAGE_TOKENS: u32 = 700;

/// The fullest of the bots of a conversation, at the end of their last answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Room {
    pub agent_id: AgentId,
    /// Tokens taken.
    pub used: u32,
    /// Tokens it reads at once.
    pub window: u32,
    /// Of `used`, about how many are of what it was told about itself and of its memory.
    pub memory: u32,
    /// The same, of the files that came with the messages.
    pub files: u32,
    /// The server can have the older part summarized when asked.
    pub summarizes: bool,
}

impl Store {
    /// `None` when no engine told it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn room(&self, conversation_id: ConversationId) -> Result<Option<Room>, StoreError> {
        self.read(move |connection| {
            // The latest answer of each bot that told, the fullest first. One whose session was
            // summarized since starts over, and has told nothing yet.
            let sql = "SELECT t.agent_id, t.context_tokens, t.window_tokens, s.engine = ?2
                FROM turns t JOIN sessions s
                    ON s.conversation_id = t.conversation_id AND s.agent_id = t.agent_id
                WHERE s.session <> '' AND t.id IN (SELECT max(id) FROM turns
                    WHERE conversation_id = ?1 AND window_tokens > 0 GROUP BY agent_id)
                ORDER BY t.context_tokens * 1.0 / t.window_tokens DESC LIMIT 1";
            let told = connection
                .prepare_cached(sql)?
                .query_row(params![conversation_id, Engine::Claude], |row| {
                    Ok(Room {
                        agent_id: row.get(0)?,
                        used: row.get(1)?,
                        window: row.get(2)?,
                        memory: 0,
                        files: 0,
                        summarizes: row.get(3)?,
                    })
                })
                .optional()?;
            let Some(mut room) = told else {
                return Ok(None);
            };
            room.memory = told_of(connection, &conversation_id, &room.agent_id)?.min(room.used);
            room.files = files_of(connection, &conversation_id)?.min(room.used - room.memory);
            Ok(Some(room))
        })
        .await
    }
}

/// What the session of this bot was told it is, and its memory.
fn told_of(
    connection: &Connection,
    conversation_id: &ConversationId,
    agent_id: &AgentId,
) -> rusqlite::Result<u32> {
    let sql = "SELECT ifnull(length(rules), 0) + ifnull(length(memory), 0) FROM sessions
        WHERE conversation_id = ?1 AND agent_id = ?2";
    let chars: Option<u32> = connection
        .prepare_cached(sql)?
        .query_row(params![conversation_id, agent_id], |row| row.get(0))
        .optional()?;
    Ok(chars.unwrap_or_default() / CHARS_PER_TOKEN)
}

fn files_of(connection: &Connection, conversation_id: &ConversationId) -> rusqlite::Result<u32> {
    let sql = "SELECT kind, bytes, pages FROM attachments WHERE conversation_id = ?1 AND NOT taken AND recorded IS NULL";
    let mut query = connection.prepare_cached(sql)?;
    let mut rows = query.query([conversation_id])?;
    let mut tokens = 0_u32;
    while let Some(row) = rows.next()? {
        let kind: String = row.get(0)?;
        let bytes: u32 = row.get(1)?;
        let pages: Option<u32> = row.get(2)?;
        tokens = tokens.saturating_add(match (kind.as_str(), pages) {
            ("image", _) => PICTURE_TOKENS,
            (_, Some(pages)) => pages.saturating_mul(PAGE_TOKENS),
            _ => bytes / CHARS_PER_TOKEN,
        });
    }
    Ok(tokens)
}
