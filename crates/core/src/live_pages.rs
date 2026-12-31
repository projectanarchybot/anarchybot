//! The pages as the person reaches them, and the tools by which the bots write them.

mod links;
pub(crate) mod tools;

use anarchy_store::{AgentId, LivePage, LivePageChange, LivePageId, LivePageLine, Made, PersonId};

pub use links::Visit;
pub(crate) use links::{DAY_MS, LASTS};

use crate::{Core, CoreError, Event, now};

impl Core {
    /// The pages of a person and those shared with whoever uses the server.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn live_pages(&self, person: PersonId) -> Result<Vec<LivePageLine>, CoreError> {
        Ok(self.inner.store.live_pages(Some(person)).await?)
    }

    /// # Errors
    ///
    /// Fails when there is no such page for them.
    pub async fn live_page(&self, person: PersonId, id: LivePageId) -> Result<LivePage, CoreError> {
        Ok(self.inner.store.live_page(Some(person), id).await?)
    }

    /// Ticks a line of a checklist: an answer, never an approval of anything.
    ///
    /// # Errors
    ///
    /// Fails when there is no such line for them to tick.
    pub async fn tick_page(
        &self,
        person: PersonId,
        id: LivePageId,
        (block, item, done): (u32, usize, bool),
    ) -> Result<(), CoreError> {
        let change = LivePageChange::Tick { block, item, done };
        self.change_page(person, id, change).await
    }

    /// Goes back to what a page was before its last change.
    ///
    /// # Errors
    ///
    /// Fails when the page is not theirs or has no version before.
    pub async fn restore_page(&self, person: PersonId, id: LivePageId) -> Result<(), CoreError> {
        self.change_page(person, id, LivePageChange::Before).await
    }

    async fn change_page(
        &self,
        person: PersonId,
        id: LivePageId,
        change: LivePageChange,
    ) -> Result<(), CoreError> {
        let store = &self.inner.store;
        store.change_live_page(person, id, change, now()).await?;
        self.inner.tell(Event::Pages);
        Ok(())
    }

    /// Keeps among the pages what a bot showed in a conversation.
    ///
    /// # Errors
    ///
    /// Fails when there is nothing of that id.
    pub async fn keep_page(&self, person: PersonId, id: LivePageId) -> Result<(), CoreError> {
        self.inner.store.keep_live_page(person, id, now()).await?;
        self.inner.tell(Event::Pages);
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the page is not theirs.
    pub async fn share_page(
        &self,
        person: PersonId,
        id: LivePageId,
        everybody: bool,
    ) -> Result<(), CoreError> {
        let store = &self.inner.store;
        store.share_live_page(person, id, everybody).await?;
        self.inner.tell(Event::Pages);
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the page is not theirs.
    pub async fn remove_page(&self, person: PersonId, id: LivePageId) -> Result<(), CoreError> {
        self.inner.store.remove_live_page(person, id).await?;
        self.inner.tell(Event::Pages);
        Ok(())
    }

    /// The pages a bot keeps and the files it created.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn made_by(&self, person: PersonId, agent: AgentId) -> Result<Vec<Made>, CoreError> {
        Ok(self.inner.store.made_by(Some(person), agent).await?)
    }
}
