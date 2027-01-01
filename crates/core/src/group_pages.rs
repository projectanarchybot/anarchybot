//! The page of a group: what its bots are told, who writes there, its picture and its stopped
//! bots. The tabs that show the group read it again after a change.

use anarchy_store::{AgentId, ConversationId, GroupFact, NoteId, PersonId};

use crate::{Core, CoreError, Event, faces::kept_face, now};

/// Characters of what the bots of a group are told.
const LONGEST_TOLD: usize = 2_000;
/// Characters of one thing a group knows.
const LONGEST_FACT: usize = 300;

impl Core {
    /// # Errors
    ///
    /// Fails when it is too long, or there is no such group.
    pub async fn tell_group(
        &self,
        conversation_id: ConversationId,
        told: &str,
    ) -> Result<(), CoreError> {
        let told = told.trim();
        if told.chars().count() > LONGEST_TOLD {
            return Err(CoreError::Invalid("this is too long"));
        }
        let store = &self.inner.store;
        store
            .tell_group(conversation_id.clone(), told.to_owned())
            .await?;
        // What an engine that waits was told is of before.
        self.inner.engines.forget_warm();
        self.group_changed(conversation_id);
        Ok(())
    }

    /// What the people of a group keep for its bots, told there and nowhere else.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn group_facts(
        &self,
        conversation_id: ConversationId,
    ) -> Result<Vec<GroupFact>, CoreError> {
        Ok(self.inner.store.group_facts(conversation_id).await?)
    }

    /// Keeps a sentence of a group, or changes one.
    ///
    /// # Errors
    ///
    /// Fails when it is empty or too long, or there is no such group or sentence.
    pub async fn put_group_fact(
        &self,
        conversation_id: ConversationId,
        person: PersonId,
        id: Option<NoteId>,
        text: &str,
    ) -> Result<(), CoreError> {
        let text = text.trim();
        if text.is_empty() || text.chars().count() > LONGEST_FACT {
            return Err(CoreError::Invalid("say it in one short sentence"));
        }
        let store = &self.inner.store;
        store
            .put_group_fact(conversation_id.clone(), person, id, text.to_owned(), now())
            .await?;
        self.group_fact_changed(conversation_id);
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_group_fact(
        &self,
        conversation_id: ConversationId,
        person: PersonId,
        id: NoteId,
    ) -> Result<(), CoreError> {
        let store = &self.inner.store;
        store
            .remove_group_fact(conversation_id.clone(), person, id)
            .await?;
        self.group_fact_changed(conversation_id);
        Ok(())
    }

    /// What a group knows changed, or a change of it began or ended waiting.
    pub(crate) fn group_fact_changed(&self, conversation_id: ConversationId) {
        self.inner.engines.forget_warm();
        self.group_changed(conversation_id);
        self.inner.tell(Event::Memory);
    }

    /// Keeps the group to some people, or lets everybody write again.
    ///
    /// # Errors
    ///
    /// Fails when nobody would be left to write, or there is no such group or person.
    pub async fn set_writers(
        &self,
        conversation_id: ConversationId,
        writers: Option<Vec<PersonId>>,
    ) -> Result<(), CoreError> {
        let store = &self.inner.store;
        store.set_writers(conversation_id.clone(), writers).await?;
        self.group_changed(conversation_id);
        Ok(())
    }

    /// Keeps the picture of a group, or takes it away.
    ///
    /// # Errors
    ///
    /// Fails when it is not a photo the screen made, or there is no such group.
    pub async fn set_group_photo(
        &self,
        conversation_id: ConversationId,
        photo: Option<Vec<u8>>,
    ) -> Result<(), CoreError> {
        let photo = photo.map(kept_face).transpose()?;
        let store = &self.inner.store;
        store
            .set_group_photo(conversation_id.clone(), photo, now())
            .await?;
        self.group_changed(conversation_id);
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn group_photo(
        &self,
        conversation_id: ConversationId,
    ) -> Result<Option<Vec<u8>>, CoreError> {
        Ok(self.inner.store.group_photo(conversation_id).await?)
    }

    /// Stops a bot in one group only, ending what it does there, or lets it work there again.
    ///
    /// # Errors
    ///
    /// Fails when the bot is not in this group.
    pub async fn stop_in_group(
        &self,
        conversation_id: ConversationId,
        agent_id: AgentId,
        stopped: bool,
    ) -> Result<(), CoreError> {
        let store = &self.inner.store;
        store
            .stop_here(conversation_id.clone(), agent_id.clone(), stopped)
            .await?;
        if stopped {
            self.inner
                .stop_agent(conversation_id.clone(), agent_id)
                .await?;
        }
        self.group_changed(conversation_id);
        Ok(())
    }

    fn group_changed(&self, conversation_id: ConversationId) {
        self.inner.tell(Event::Rewritten { conversation_id });
        self.inner.tell(Event::Workspace);
    }
}
