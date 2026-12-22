//! Folders of conversations.

use anarchy_store::{ConversationFolder, ConversationId, FolderId, ProjectId};

use crate::{Core, CoreError, Event, named};

impl Core {
    /// The folders of every project.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn folders(&self) -> Result<Vec<ConversationFolder>, CoreError> {
        Ok(self.inner.store.folders().await?)
    }

    /// Creates a folder in a project, or renames it.
    ///
    /// # Errors
    ///
    /// Fails when the name cannot be used.
    pub async fn save_folder(
        &self,
        project_id: ProjectId,
        id: FolderId,
        name: &str,
    ) -> Result<(), CoreError> {
        let folder = ConversationFolder {
            id,
            project_id,
            name: named(name)?,
        };
        self.inner.store.put_folder(folder).await?;
        self.inner.tell(Event::Workspace);
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_folder(&self, id: FolderId) -> Result<(), CoreError> {
        self.inner.store.remove_folder(id).await?;
        self.inner.tell(Event::Workspace);
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn move_conversation(
        &self,
        id: ConversationId,
        folder_id: Option<FolderId>,
    ) -> Result<(), CoreError> {
        self.inner.store.move_conversation(id, folder_id).await?;
        self.inner.tell(Event::Workspace);
        Ok(())
    }
}
