//! What each conversation changed in a repository.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    AgentId, Before, Changed, ConversationId, Store, StoreError, conversations::is_removed,
};

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn changed(
        &self,
        conversation_id: ConversationId,
    ) -> Result<Option<Changed>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT root, agent_id FROM changes WHERE conversation_id = ?1";
            let found = connection
                .prepare_cached(sql)?
                .query_row([&conversation_id], |row| Ok((row.get(0)?, row.get(1)?)))
                .optional()?;
            let Some((root, agent_id)) = found else {
                return Ok(None);
            };
            let sql = "SELECT path, mode, blob FROM changed_files
                WHERE conversation_id = ?1 ORDER BY path";
            let mut query = connection.prepare_cached(sql)?;
            let files = query.query_map([&conversation_id], |row| {
                let mode: Option<u32> = row.get(1)?;
                Ok(Before {
                    path: row.get(0)?,
                    blob: mode.zip(row.get(2)?),
                })
            })?;
            Ok(Some(Changed {
                root,
                agent_id,
                files: files.collect::<Result<_, _>>()?,
            }))
        })
        .await
    }

    /// Notes that an agent changed files. A file already known keeps how it was first. Only one
    /// repository is followed in a conversation: the first one something changed in.
    ///
    /// Returns `false`, keeping nothing, when the conversation was deleted.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn add_changes(
        &self,
        conversation_id: ConversationId,
        root: String,
        agent_id: AgentId,
        files: Vec<Before>,
    ) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            if is_removed(connection, &conversation_id)? {
                return Ok(false);
            }
            let sql = "INSERT INTO changes (conversation_id, root, agent_id) VALUES (?1, ?2, ?3)
                ON CONFLICT DO UPDATE SET agent_id = excluded.agent_id WHERE root = excluded.root";
            if connection.execute(sql, params![conversation_id, root, agent_id])? == 0 {
                return Ok(true);
            }
            let sql = "INSERT INTO changed_files (conversation_id, path, mode, blob)
                VALUES (?1, ?2, ?3, ?4) ON CONFLICT DO NOTHING";
            let mut insert = connection.prepare_cached(sql)?;
            for Before { path, blob } in &files {
                let (mode, blob) = blob.clone().unzip();
                insert.execute(params![conversation_id, path, mode, blob])?;
            }
            Ok(true)
        };
        self.writer.write(change).await
    }

    /// The conversations something is remembered of.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn changed_conversations(&self) -> Result<Vec<ConversationId>, StoreError> {
        self.read(|connection| {
            let mut query = connection.prepare("SELECT conversation_id FROM changes")?;
            let found = query.query_map([], |row| row.get(0))?;
            Ok(found.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn forget_changes(&self, conversation_id: ConversationId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM changes WHERE conversation_id = ?1";
            connection.execute(sql, [&conversation_id])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}
