//! The folders each bot is kept to. The policy keeps it there, whatever its instructions say.

use anarchy_store::{AgentId, Engine};

use crate::{Core, CoreError, Event, existing_folder};

pub(crate) const NOT_WITH_THIS_MODEL: &str = "a bot on this model cannot be kept to folders";
const MOST_FOLDERS: usize = 10;

impl Core {
    /// Empty for a bot kept to none.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn seen_folders(&self, agent_id: AgentId) -> Result<Vec<String>, CoreError> {
        Ok(self.inner.store.seen_folders(agent_id).await?)
    }

    /// Keeps a bot to folders of the server, or to none with an empty list. Each is kept as where
    /// it really is, so that a link put in its place later leads nowhere.
    ///
    /// # Errors
    ///
    /// Fails when a folder cannot be used, there are too many, or the bot cannot be kept.
    pub async fn set_seen_folders(
        &self,
        agent_id: AgentId,
        folders: Vec<String>,
    ) -> Result<(), CoreError> {
        let store = &self.inner.store;
        if folders.len() > MOST_FOLDERS {
            return Err(CoreError::Invalid("there are too many folders"));
        }
        let agent = store.agent(agent_id.clone()).await?;
        if agent.profile.engine == Engine::Acp && !folders.is_empty() {
            return Err(CoreError::Invalid(NOT_WITH_THIS_MODEL));
        }
        let mut real = Vec::with_capacity(folders.len());
        for folder in &folders {
            real.push(existing_folder(folder).await?);
        }
        store.set_seen_folders(agent_id, real).await?;
        self.inner.tell(Event::Workspace);
        Ok(())
    }
}
