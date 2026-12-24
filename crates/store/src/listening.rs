//! What the bots made that is worth hearing, for whoever cannot read: the latest answer of each
//! routine and what closed each meeting.

use rusqlite::{Row, params};

use crate::{
    AgentId, ConversationId, Mask, MessageId, PersonId, Store, StoreError, Voice, access::seen,
};

/// One answer to be spoken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hearable {
    pub message_id: MessageId,
    pub conversation_id: ConversationId,
    pub agent_id: AgentId,
    pub voice: Voice,
    /// The name of the routine, or the title of the meeting.
    pub title: String,
    pub at: i64,
    pub text: String,
}

fn hearable(row: &Row<'_>) -> rusqlite::Result<Hearable> {
    Ok(Hearable {
        message_id: row.get(0)?,
        conversation_id: row.get(1)?,
        agent_id: row.get(2)?,
        title: row.get(3)?,
        at: row.get(4)?,
        text: row.get(5)?,
        voice: row.get(6)?,
    })
}

/// What was heard, without the words hidden.
fn said(
    found: impl Iterator<Item = rusqlite::Result<Hearable>>,
    mask: &Mask,
) -> rusqlite::Result<Vec<Hearable>> {
    let hidden = |mut one: Hearable| {
        mask.hide(&mut one.text);
        one
    };
    found.map(|one| one.map(hidden)).collect()
}

impl Store {
    /// The latest answer since `since` of each routine `person` sees. Of one that only watches,
    /// only an answer with news.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn routines_heard(
        &self,
        person: PersonId,
        since: i64,
        watches: bool,
    ) -> Result<Vec<Hearable>, StoreError> {
        let mask = self.mask();
        self.read(move |connection| {
            let seen = seen("r", 1);
            let kind = if watches {
                "r.watch IS NOT NULL AND u.news IS NOT NULL"
            } else {
                "r.watch IS NULL"
            };
            let sql = format!(
                "SELECT m.id, m.conversation_id, m.agent_id, r.name, m.at, m.text, a.voice
                FROM routines r JOIN routine_runs u ON u.rowid = (
                    SELECT max(v.rowid) FROM routine_runs v JOIN turns x ON x.id = v.turn
                    WHERE v.routine_id = r.id AND x.state = 'done' AND x.answer IS NOT NULL)
                JOIN turns t ON t.id = u.turn
                JOIN messages m ON m.seq = t.answer
                JOIN agents a ON a.id = m.agent_id
                JOIN conversations c ON c.id = m.conversation_id AND c.removed_at IS NULL
                WHERE {seen} AND m.at >= ?2 AND m.text <> '' AND {kind}
                ORDER BY m.at DESC"
            );
            let mut query = connection.prepare_cached(&sql)?;
            let found = query.query_map(params![person, since], hearable)?;
            Ok(said(found, &mask)?)
        })
        .await
    }

    /// What closed each meeting that ended since `since`, of whoever marked it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn meetings_heard(
        &self,
        person: PersonId,
        since: i64,
    ) -> Result<Vec<Hearable>, StoreError> {
        let mask = self.mask();
        self.read(move |connection| {
            let sql = "SELECT msg.id, msg.conversation_id, msg.agent_id, m.title, m.ended_at,
                    msg.text, a.voice
                FROM meetings m JOIN turns t ON t.id = (
                    SELECT max(x.id) FROM turns x WHERE x.meeting = m.id
                        AND x.meeting_part = 'close' AND x.state = 'done')
                JOIN messages msg ON msg.seq = t.answer
                JOIN agents a ON a.id = msg.agent_id
                JOIN conversations c ON c.id = m.conversation_id AND c.removed_at IS NULL
                WHERE m.person_id = ?1 AND m.ended_at >= ?2 AND msg.text <> ''
                ORDER BY m.ended_at DESC";
            let mut query = connection.prepare_cached(sql)?;
            let found = query.query_map(params![person, since], hearable)?;
            Ok(said(found, &mask)?)
        })
        .await
    }
}
