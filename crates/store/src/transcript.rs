//! What a conversation says, a page at a time, to be written out for who asks.

use rusqlite::params;

use crate::{ConversationId, MessageId, PersonId, Store, StoreError, conversations::listed};

/// Messages read at a time, and the text past which a page ends early: what a long conversation
/// takes of memory does not grow with it.
const PAGE: u32 = 200;
const PAGE_BYTES: usize = 64 * 1024;

/// One message as it is written out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    pub seq: i64,
    pub id: MessageId,
    pub at: i64,
    /// The bot, person, routine or app that wrote it. Absent for a person with no name kept.
    pub author: Option<String>,
    /// Who asks wrote it.
    pub mine: bool,
    pub text: String,
    /// The pieces of earlier messages it is about.
    pub quoted: Vec<String>,
}

impl Store {
    /// The messages of a conversation after `after`, the oldest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn written(
        &self,
        conversation_id: ConversationId,
        reader: PersonId,
        after: i64,
    ) -> Result<Vec<Written>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT m.seq, m.id, m.at, m.text,
                    ifnull(a.name, coalesce(m.routine, m.automation, m.app, nullif(p.name, ''))),
                    m.agent_id IS NULL AND m.routine IS NULL AND m.automation IS NULL
                        AND m.app IS NULL AND ifnull(m.person_id, 'owner') = ?2,
                    (SELECT json_group_array(piece) FROM
                        (SELECT piece FROM quotes WHERE message = m.seq ORDER BY place))
                FROM messages m LEFT JOIN agents a ON a.id = m.agent_id
                    LEFT JOIN people p
                        ON m.agent_id IS NULL AND p.id = ifnull(m.person_id, 'owner')
                WHERE m.conversation_id = ?1 AND m.seq > ?3
                ORDER BY m.seq LIMIT ?4";
            let mut query = connection.prepare_cached(sql)?;
            let mut rows = query.query(params![conversation_id, reader, after, PAGE])?;
            let (mut page, mut bytes) = (Vec::new(), 0);
            while bytes < PAGE_BYTES
                && let Some(row) = rows.next()?
            {
                let written = Written {
                    seq: row.get(0)?,
                    id: row.get(1)?,
                    at: row.get(2)?,
                    text: row.get(3)?,
                    author: row.get(4)?,
                    mine: row.get(5)?,
                    quoted: listed(row, 6)?,
                };
                bytes += written.text.len();
                page.push(written);
            }
            Ok(page)
        })
        .await
    }
}
