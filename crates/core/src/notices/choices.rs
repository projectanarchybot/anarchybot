//! What each person chose to be told of each bot. A request for permission is told whatever they
//! chose.

use anarchy_store::{About, AgentId, PersonId};

use super::{Kind, Notice};
use crate::{Core, CoreError, Inner};

impl Core {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn notice_choice(
        &self,
        person: PersonId,
        agent_id: AgentId,
    ) -> Result<About, CoreError> {
        Ok(self.inner.store.notice_choice(person, agent_id).await?)
    }

    /// # Errors
    ///
    /// Fails when there is no such bot.
    pub async fn set_notice_choice(
        &self,
        person: PersonId,
        agent_id: AgentId,
        about: About,
    ) -> Result<(), CoreError> {
        Ok(self
            .inner
            .store
            .set_notice_choice(person, agent_id, about)
            .await?)
    }
}

impl Inner {
    /// Whether this person chose not to be told this of the bot it is of.
    pub(super) async fn silenced(
        &self,
        notice: &Notice,
        person: &PersonId,
    ) -> Result<bool, CoreError> {
        let Some(agent_id) = notice.agent_id.clone() else {
            return Ok(false);
        };
        if notice.kind == Kind::Request {
            return Ok(false);
        }
        Ok(
            match self.store.notice_choice(person.clone(), agent_id).await? {
                About::All => false,
                // What did not work waits for the person to see it.
                About::Waiting => notice.kind == Kind::Answered,
                About::Nothing => true,
            },
        )
    }
}
