//! What is being sent in pieces, and the largest file the owner lets in.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{ConversationId, PersonId, Store, StoreError};

/// A file of which only some pieces arrived.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingUpload {
    pub id: String,
    pub person: PersonId,
    /// Absent for a document.
    pub conversation_id: Option<ConversationId>,
    pub name: String,
    /// What the whole file weighs.
    pub bytes: i64,
}

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn add_upload(&self, pending: PendingUpload, at: i64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO uploads (id, person_id, conversation_id, name, bytes, at)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6)";
            connection.execute(
                sql,
                params![
                    pending.id,
                    pending.person,
                    pending.conversation_id,
                    pending.name,
                    pending.bytes,
                    at
                ],
            )?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// What a person is sending. That of another is none.
    ///
    /// # Errors
    ///
    /// Fails when there is no such upload.
    pub async fn upload(&self, id: String, person: PersonId) -> Result<PendingUpload, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT conversation_id, name, bytes FROM uploads
                WHERE id = ?1 AND person_id = ?2";
            connection
                .query_row(sql, params![id, person], |row| {
                    Ok(PendingUpload {
                        id: id.clone(),
                        person: person.clone(),
                        conversation_id: row.get(0)?,
                        name: row.get(1)?,
                        bytes: row.get(2)?,
                    })
                })
                .optional()?
                .ok_or(StoreError::NotFound("upload"))
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_upload(&self, id: String) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("DELETE FROM uploads WHERE id = ?1", [id])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Forgets those begun before `before` and tells the ones that may still go on.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn sweep_uploads(&self, before: i64) -> Result<Vec<String>, StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("DELETE FROM uploads WHERE at < ?1", [before])?;
            let mut query = connection.prepare("SELECT id FROM uploads")?;
            let kept = query.query_map([], |row| row.get(0))?;
            Ok(kept.collect::<Result<_, _>>()?)
        };
        self.writer.write(change).await
    }

    /// The largest file the owner chose to let in. None while they chose none.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn largest_file(&self) -> Result<Option<i64>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT largest_file FROM settings";
            Ok(connection.query_row(sql, [], |row| row.get(0))?)
        })
        .await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_largest_file(&self, bytes: Option<i64>) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("UPDATE settings SET largest_file = ?1", [bytes])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}
