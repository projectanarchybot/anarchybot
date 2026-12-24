//! Folders of conversations. A conversation is in one folder of its project, or loose.

use rusqlite::{Connection, params};
use serde::Serialize;

use crate::{
    ConversationId, FolderId, PersonId, ProjectId, Sight, Store, StoreError,
    access::{SEEN, owner_of_new},
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationFolder {
    pub id: FolderId,
    pub project_id: ProjectId,
    pub name: String,
}

impl Store {
    /// The folders of every project that `sight` sees, by name.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn folders(&self, sight: Sight) -> Result<Vec<ConversationFolder>, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "SELECT id, project_id, name FROM conversation_folders WHERE {SEEN}
                ORDER BY name COLLATE NOCASE, id"
            );
            let mut query = connection.prepare_cached(&sql)?;
            let folders = query.query_map([sight], |row| {
                Ok(ConversationFolder {
                    id: row.get(0)?,
                    project_id: row.get(1)?,
                    name: row.get(2)?,
                })
            })?;
            Ok(folders.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Creates the folder of `owner`, or renames it. It stays in its project.
    ///
    /// # Errors
    ///
    /// Fails when there is no such project.
    pub async fn put_folder(
        &self,
        folder: ConversationFolder,
        owner: PersonId,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO conversation_folders (id, project_id, name, owner)
                VALUES (?1, ?2, ?3, ?4)
                ON CONFLICT (id) DO UPDATE SET name = excluded.name";
            let owner = owner_of_new(connection, &owner)?;
            let values = params![folder.id, folder.project_id, folder.name, owner];
            connection.execute(sql, values)?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Its conversations stay, loose. Removing one that is already gone is harmless.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_folder(&self, id: FolderId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("DELETE FROM conversation_folders WHERE id = ?1", [&id])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Keeps a conversation in a folder of its project, or takes it out of any. Nothing happens
    /// when either is gone by now.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn move_conversation(
        &self,
        id: ConversationId,
        folder_id: Option<FolderId>,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            // Filed away is as quiet as a conversation gets: it is read for what it teaches at once.
            let sql = "UPDATE conversations SET folder_id = ?2,
                    shelved_at = iif(?2 IS NULL, NULL, updated_at)
                WHERE id = ?1 AND removed_at IS NULL AND (?2 IS NULL OR EXISTS
                    (SELECT 1 FROM conversation_folders f
                        WHERE f.id = ?2 AND f.project_id = conversations.project_id))";
            connection.execute(sql, params![id, folder_id])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}
