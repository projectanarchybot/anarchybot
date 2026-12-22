//! The folders the team works in.

use std::{collections::HashMap, path::Path};

use anarchy_store::{AgentId, Project, ProjectId, ProjectUse};

use crate::{Core, CoreError, existing_folder, now};

impl Core {
    /// The project of a folder, added when not known yet, and marked as the one in use.
    ///
    /// # Errors
    ///
    /// Fails when it is not a folder.
    pub async fn open_project(&self, folder: &str) -> Result<ProjectId, CoreError> {
        let path = existing_folder(folder).await?;
        let known = self.projects().await?;
        let id = match known.into_iter().find(|project| project.path == path) {
            Some(project) => project.id,
            None => self.add_project(&path).await?.id,
        };
        self.use_project(id.clone()).await?;
        Ok(id)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn use_project(&self, id: ProjectId) -> Result<(), CoreError> {
        Ok(self.inner.store.use_project(id, now()).await?)
    }

    /// Every project with how it has been used, by name.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn project_uses(&self) -> Result<Vec<ProjectUse>, CoreError> {
        Ok(self.inner.store.project_uses().await?)
    }

    /// When the latest turn of each agent ended.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn last_turn_ends(&self) -> Result<HashMap<AgentId, i64>, CoreError> {
        Ok(self
            .inner
            .store
            .last_turn_ends()
            .await?
            .into_iter()
            .collect())
    }

    /// Writes a copy of everything into `folder`. Call one at a time.
    ///
    /// # Errors
    ///
    /// Fails when the copy cannot be made whole.
    pub async fn back_up(&self, folder: &Path) -> Result<(), CoreError> {
        Ok(self.inner.store.back_up(folder.to_owned(), now()).await?)
    }
}
