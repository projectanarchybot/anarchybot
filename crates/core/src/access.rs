//! What a person may see and do, asked of the one rule of the store.

use anarchy_store::{
    Agent, AgentId, BotLimits, BotList, ConversationId, May, Named, PersonId, Sight, StoreError,
};

use crate::{Core, CoreError, Inner};

impl Inner {
    /// The team as `person` may use it: a bot they do not use is as one taken out, so it is
    /// neither called, chosen nor listed.
    pub(crate) async fn team_of(&self, person: Sight) -> Result<Vec<Agent>, StoreError> {
        let (mut agents, limits) =
            tokio::try_join!(self.store.agents(), self.store.bot_limits(person))?;
        for agent in &mut agents {
            agent.removed |= limits.unused.contains(&agent.id);
        }
        Ok(agents)
    }

    /// Fails as for a bot that is not there when one of these is not a bot `person` uses.
    pub(crate) async fn check_bots(
        &self,
        person: &PersonId,
        bots: &[AgentId],
    ) -> Result<(), StoreError> {
        let team = self.team_of(Some(person.clone())).await?;
        let theirs = |bot: &AgentId| team.iter().any(|one| one.id == *bot && !one.removed);
        if !bots.iter().all(theirs) {
            return Err(StoreError::NotFound("agent"));
        }
        Ok(())
    }

    /// The bot that stands where none is named: the assistant of the person, or the first they
    /// use.
    pub(crate) async fn own_bot(&self, person: &PersonId) -> Result<Option<AgentId>, StoreError> {
        let (modes, agents) =
            tokio::try_join!(self.store.modes(), self.team_of(Some(person.clone())))?;
        let theirs = modes.into_iter().find(|mode| mode.person_id == *person);
        let assistant = theirs.and_then(|mode| mode.assistant_id);
        let there = |id: &AgentId| agents.iter().any(|agent| agent.id == *id && !agent.removed);
        Ok(assistant.filter(there).or_else(|| {
            let first = agents.iter().find(|agent| !agent.removed);
            first.map(|agent| agent.id.clone())
        }))
    }
}

impl Core {
    /// What `person` may do with each thing named, in their order.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn may(&self, person: &PersonId, things: Vec<Named>) -> Result<Vec<May>, CoreError> {
        Ok(self.inner.store.may(person.clone(), things).await?)
    }

    /// The bots of a kept list that `person` does not see.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn bots_out_of_sight(
        &self,
        list: BotList,
        person: PersonId,
    ) -> Result<Vec<AgentId>, CoreError> {
        Ok(self.inner.store.bots_out_of_sight(list, person).await?)
    }

    /// The bots `person` does not use, and those they may not change.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn bot_limits(&self, person: &PersonId) -> Result<BotLimits, CoreError> {
        Ok(self.inner.store.bot_limits(Some(person.clone())).await?)
    }

    /// Holds a person to the conversations they may see: to anybody else one does not exist.
    ///
    /// # Errors
    ///
    /// Fails when it is another's.
    pub async fn reach(&self, person: &PersonId, id: &ConversationId) -> Result<(), CoreError> {
        let things = vec![Named::Conversation(id.clone())];
        match self.may(person, things).await?.first() {
            Some(May::Nothing) => Err(StoreError::NotFound("conversation").into()),
            _ => Ok(()),
        }
    }
}
