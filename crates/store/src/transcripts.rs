//! The records of conversations that the engines keep on disk, so that what is taken away leaves
//! them too.

use rusqlite::{Connection, params};

use crate::{AgentId, ConversationId, Engine, Store, StoreError, TurnId};

/// One record kept by an engine, under an account of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineRecord {
    pub engine: Engine,
    pub session: String,
    pub account: String,
}

impl Store {
    /// Notes that the turn writes the record `session` on disk, without waiting. One of words
    /// that are not to stay is to be deleted at once.
    pub fn note_record(&self, turn: TurnId, engine: Engine, session: &str) {
        // The name of a thread of Codex ends at the sign of which tools it was given.
        let session = session.split('#').next().unwrap_or(session).to_owned();
        self.writer.write_later(move |connection| {
            let sql = "INSERT INTO transcripts
                    (engine, session, account, conversation_id, agent_id, gone)
                SELECT ?1, ?2, t.account, t.conversation_id, t.agent_id,
                    t.forgot OR c.removed_at IS NOT NULL
                FROM turns t JOIN conversations c ON c.id = t.conversation_id
                WHERE t.id = ?3 AND t.account IS NOT NULL
                ON CONFLICT DO UPDATE SET account = excluded.account,
                    gone = max(gone, excluded.gone)";
            connection
                .prepare_cached(sql)?
                .execute(params![engine, session, turn.0])?;
            Ok(())
        });
    }

    /// The records waiting to be deleted, but for those a turn may still be writing: they go when
    /// it ends.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn gone_transcripts(&self) -> Result<Vec<EngineRecord>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT engine, session, account FROM transcripts g WHERE g.gone
                AND NOT EXISTS (SELECT 1 FROM turns t WHERE t.conversation_id = g.conversation_id
                    AND t.agent_id = g.agent_id AND t.state = 'running')";
            let gone = connection
                .prepare_cached(sql)?
                .query_map([], |row| {
                    Ok(EngineRecord {
                        engine: row.get(0)?,
                        session: row.get(1)?,
                        account: row.get(2)?,
                    })
                })?
                .collect::<rusqlite::Result<_>>()?;
            Ok(gone)
        })
        .await
    }

    /// Forgets the ones deleted from the disk.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn transcripts_deleted(&self, deleted: Vec<EngineRecord>) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM transcripts WHERE engine = ?1 AND session = ?2 AND gone";
            for one in &deleted {
                connection
                    .prepare_cached(sql)?
                    .execute(params![one.engine, one.session])?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }
}

/// Every record of a conversation, or of one of its bots, is to be deleted.
pub(crate) fn gone(
    connection: &Connection,
    conversation_id: &ConversationId,
    agent_id: Option<&AgentId>,
) -> rusqlite::Result<()> {
    let sql = "UPDATE transcripts SET gone = 1
        WHERE conversation_id = ?1 AND ifnull(agent_id = ?2, 1)";
    connection
        .prepare_cached(sql)?
        .execute(params![conversation_id, agent_id])?;
    Ok(())
}
