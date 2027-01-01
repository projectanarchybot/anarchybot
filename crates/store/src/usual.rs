//! What a person themselves wrote to a bot, read to find what they ask again and again. Nothing of
//! another, of what keeps nothing or was taken away, nor what a routine or an app wrote for them.

use rusqlite::{OptionalExtension, params};

use crate::{AgentId, ConversationId, PersonId, Store, StoreError};

/// The most messages looked through, the newest.
const LOOKED_THROUGH: u32 = 500;

/// Messages `m` a person wrote themselves.
macro_rules! own {
    () => {
        "m.agent_id IS NULL AND ifnull(m.person_id, 'owner') = ?1
            AND m.routine IS NULL AND m.automation IS NULL AND m.app IS NULL"
    };
}

/// The bot that answered a message `m`: the one that wrote next.
macro_rules! answerer {
    () => {
        "(SELECT a.agent_id FROM messages a WHERE a.conversation_id = m.conversation_id
            AND a.seq > m.seq AND a.agent_id IS NOT NULL ORDER BY a.seq LIMIT 1)"
    };
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaidBefore {
    pub text: String,
    pub at: i64,
}

/// The last message of a person in a conversation, which a bot answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastSaid {
    pub seq: i64,
    pub text: String,
    pub at: i64,
    pub agent_id: AgentId,
}

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn last_said(
        &self,
        conversation_id: ConversationId,
        person: PersonId,
    ) -> Result<Option<LastSaid>, StoreError> {
        self.read(move |connection| {
            let sql = concat!(
                "SELECT m.seq, m.text, m.at, ",
                answerer!(),
                " FROM messages m WHERE m.conversation_id = ?2 AND ",
                own!(),
                " ORDER BY m.seq DESC LIMIT 1"
            );
            let found = connection
                .prepare_cached(sql)?
                .query_row(params![person, conversation_id], |row| {
                    let answerer: Option<AgentId> = row.get(3)?;
                    Ok(match answerer {
                        Some(agent_id) => Some(LastSaid {
                            seq: row.get(0)?,
                            text: row.get(1)?,
                            at: row.get(2)?,
                            agent_id,
                        }),
                        None => None,
                    })
                })
                .optional()?;
            Ok(found.flatten())
        })
        .await
    }

    /// What `person` wrote to a bot since `since`, before the message `before`, newest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn said_to(
        &self,
        agent_id: AgentId,
        person: PersonId,
        since: i64,
        before: i64,
    ) -> Result<Vec<SaidBefore>, StoreError> {
        self.read(move |connection| {
            let sql = concat!(
                "SELECT m.text, m.at FROM messages m
                    JOIN conversations c ON c.id = m.conversation_id
                    WHERE m.seq < ?4 AND m.at >= ?3 AND c.removed_at IS NULL
                        AND c.unkept_of IS NULL AND c.shadow_of IS NULL AND ",
                own!(),
                " AND ",
                answerer!(),
                " = ?2 ORDER BY m.seq DESC LIMIT ?5"
            );
            let mut query = connection.prepare_cached(sql)?;
            let said = query.query_map(
                params![person, agent_id, since, before, LOOKED_THROUGH],
                |row| {
                    Ok(SaidBefore {
                        text: row.get(0)?,
                        at: row.get(1)?,
                    })
                },
            )?;
            Ok(said.collect::<rusqlite::Result<_>>()?)
        })
        .await
    }
}
