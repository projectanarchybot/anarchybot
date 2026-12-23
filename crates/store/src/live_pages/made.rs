//! What a bot already made: the pages it keeps and the files it created.

use rusqlite::params;
use serde::Serialize;

use crate::{AgentId, ConversationId, Sight, Store, StoreError};

/// Told of one bot at most, the latest first.
const MOST: u32 = 100;
const PICTURES: [&str; 5] = [".png", ".jpg", ".jpeg", ".webp", ".gif"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MadeKind {
    Page,
    Text,
    Photo,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Made {
    /// The id of a page; of a file, its conversation and its path.
    pub id: String,
    pub kind: MadeKind,
    pub title: String,
    pub at: i64,
    /// Of a page, its drawing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// Of a file, where it was made.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<ConversationId>,
}

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn made_by(&self, sight: Sight, agent: AgentId) -> Result<Vec<Made>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT id, title, changed_at, icon, NULL FROM pages
                    WHERE agent_id = ?1 AND kept AND (owner = ?2 OR everybody)
                UNION ALL
                SELECT c.conversation_id || '/' || f.path, f.path, v.updated_at, NULL,
                        c.conversation_id
                    FROM changes c
                    JOIN conversations v ON v.id = c.conversation_id
                        AND v.removed_at IS NULL AND v.unkept_of IS NULL
                        AND (v.owner IS NULL OR v.owner = ?2)
                    JOIN changed_files f ON f.conversation_id = c.conversation_id
                    WHERE c.agent_id = ?1 AND f.mode IS NULL
                ORDER BY 3 DESC LIMIT ?3";
            let mut query = connection.prepare_cached(sql)?;
            let made = query.query_map(params![agent, sight, MOST], |row| {
                let title: String = row.get(1)?;
                let conversation_id: Option<ConversationId> = row.get(4)?;
                let (kind, title) = match &conversation_id {
                    None => (MadeKind::Page, title),
                    Some(_) => file_of(&title),
                };
                Ok(Made {
                    id: row.get(0)?,
                    kind,
                    title,
                    at: row.get(2)?,
                    icon: row.get(3)?,
                    conversation_id,
                })
            })?;
            Ok(made.collect::<Result<_, _>>()?)
        })
        .await
    }
}

/// Whether a file is a picture or a text, and its name.
fn file_of(path: &str) -> (MadeKind, String) {
    let name = path.rsplit('/').next().unwrap_or(path);
    let lower = name.to_lowercase();
    let photo = PICTURES.iter().any(|end| lower.ends_with(end));
    let kind = if photo {
        MadeKind::Photo
    } else {
        MadeKind::Text
    };
    (kind, name.to_owned())
}
