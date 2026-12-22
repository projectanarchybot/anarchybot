//! Saved groups of agents.

use anarchy_store::{AgentId, Group, GroupId, ProjectId};

use crate::{Core, CoreError, Event, named};

impl Core {
    /// The groups of every project.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn groups(&self) -> Result<Vec<Group>, CoreError> {
        Ok(self.inner.store.groups().await?)
    }

    /// Creates a group in a project, or changes its name and agents.
    ///
    /// # Errors
    ///
    /// Fails when the name cannot be used, or no agent of the team is chosen.
    pub async fn save_group(
        &self,
        project_id: ProjectId,
        id: GroupId,
        name: &str,
        mut agent_ids: Vec<AgentId>,
    ) -> Result<(), CoreError> {
        let name = named(name)?;
        let agents = self.inner.store.agents().await?;
        agent_ids.retain(|id| agents.iter().any(|agent| agent.id == *id && !agent.removed));
        if agent_ids.is_empty() {
            return Err(CoreError::Invalid("choose at least one agent"));
        }
        let group = Group {
            id,
            project_id,
            name,
            agent_ids,
        };
        self.inner.store.put_group(group).await?;
        self.inner.tell(Event::Workspace);
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_group(&self, id: GroupId) -> Result<(), CoreError> {
        self.inner.store.remove_group(id).await?;
        self.inner.tell(Event::Workspace);
        Ok(())
    }
}
