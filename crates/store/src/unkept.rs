//! Conversations that keep nothing: chosen as they begin, never indexed, seen only by whose they
//! are, and gone entirely when they end.

use rusqlite::{Connection, OpenFlags, OptionalExtension, params};

use crate::{
    AgentId, Conversation, ConversationId, ConversationSummary, NewMessage, PersonId, ProjectId,
    Store, StoreError, conversations,
};

impl Store {
    /// Creates a conversation of a person that keeps nothing, as
    /// [`Store::create_conversation`] does one that does. It gets no title.
    ///
    /// # Errors
    ///
    /// Fails when the project or an agent does not exist.
    pub async fn create_unkept_conversation(
        &self,
        conversation: Conversation,
        message: NewMessage,
        answering: Vec<AgentId>,
        person: PersonId,
    ) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let conversation = Conversation {
                title: String::new(),
                ..conversation
            };
            let id = conversation.id.clone();
            let created = conversations::create(
                connection,
                conversation,
                &message,
                &answering,
                Some(&person),
            )?;
            // A file sent ahead of the first message may already be waited for.
            let sql = "DELETE FROM automation_runs WHERE state = 'pending'
                AND data ->> 'file' IN (SELECT id FROM attachments WHERE conversation_id = ?1)";
            connection.execute(sql, [&id])?;
            Ok(created)
        };
        self.writer.write(change).await
    }

    /// The ones of a person that are open in a project, the most recently used first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn unkept_conversations(
        &self,
        project_id: ProjectId,
        person: PersonId,
    ) -> Result<Vec<ConversationSummary>, StoreError> {
        let mask = self.mask();
        self.read(move |connection| {
            Ok(conversations::summaries(
                connection,
                &project_id,
                Some(&person),
                Some(&person),
                &mask,
            )?)
        })
        .await
    }

    /// The ones with no message since `before`.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn unkept_idle_since(&self, before: i64) -> Result<Vec<ConversationId>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT id FROM conversations
                WHERE unkept_of IS NOT NULL AND updated_at < ?1 AND removed_at IS NULL";
            let ids = connection
                .prepare_cached(sql)?
                .query_map([before], |row| row.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            Ok(ids)
        })
        .await
    }

    /// When the one quiet for longest last had a message.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn oldest_unkept(&self) -> Result<Option<i64>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT updated_at FROM conversations
                WHERE unkept_of IS NOT NULL AND removed_at IS NULL ORDER BY updated_at LIMIT 1";
            let oldest = connection
                .prepare_cached(sql)?
                .query_row(params![], |row| row.get(0))
                .optional()?;
            Ok(oldest)
        })
        .await
    }

    /// Empties the log of changes into the database, where what was deleted is overwritten, so
    /// that nothing of it stays in a file.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn scrub(&self) -> Result<(), StoreError> {
        // Outside a transaction, so not through the writer.
        let path = self.readers.path().to_owned();
        tokio::task::spawn_blocking(move || {
            let connection = Connection::open_with_flags(
                path,
                OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
            )?;
            connection.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")?;
            Ok(())
        })
        .await
        .map_err(|_| StoreError::Stopped)?
    }
}

/// Whether a conversation keeps nothing.
pub(crate) fn is_unkept(connection: &Connection, id: &ConversationId) -> rusqlite::Result<bool> {
    let sql = "SELECT EXISTS (SELECT 1 FROM conversations
        WHERE id = ?1 AND unkept_of IS NOT NULL)";
    connection
        .prepare_cached(sql)?
        .query_row([id], |row| row.get(0))
}
