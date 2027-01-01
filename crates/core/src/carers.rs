//! Who takes care of a bot, and so hears of it too.

use anarchy_store::{AgentId, PersonId};

use crate::{Core, CoreError};

impl Core {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn carer(&self, agent_id: AgentId) -> Result<Option<PersonId>, CoreError> {
        Ok(self.inner.store.carer(agent_id).await?)
    }

    /// # Errors
    ///
    /// Fails when there is no such bot or person.
    pub async fn set_carer(
        &self,
        agent_id: AgentId,
        person: Option<PersonId>,
    ) -> Result<(), CoreError> {
        Ok(self.inner.store.set_carer(agent_id, person).await?)
    }
}
