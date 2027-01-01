//! What the server asks of the team about itself: its database, what it keeps of its own
//! settings and what it tells the owner.

use std::time::Duration;

use anarchy_store::AgentId;

use crate::{
    Core, CoreError,
    notices::{Happened, Most, WhyOut},
};

impl Core {
    /// # Errors
    ///
    /// Fails when the database cannot be asked.
    pub async fn database_is_whole(&self) -> Result<bool, CoreError> {
        Ok(self.inner.store.is_whole().await?)
    }

    /// Every conversation there is, by the name of its folder of attached files.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn conversation_ids(&self) -> Result<Vec<String>, CoreError> {
        Ok(self.inner.store.conversation_ids().await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn database_has_slack(&self) -> Result<bool, CoreError> {
        Ok(self.inner.store.has_slack().await?)
    }

    /// Tidies the database, which has to wait until no bot is at work: giving room back holds
    /// every other change until it ends.
    ///
    /// # Errors
    ///
    /// Fails when a bot is at work, or the database cannot be written.
    pub async fn tidy_database(&self) -> Result<(), CoreError> {
        if self.turns_now().await?.0 > 0 {
            return Err(CoreError::Busy);
        }
        Ok(self.inner.store.tidy().await?)
    }

    /// How many turns run, and how many wait in line.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn turns_now(&self) -> Result<(u32, u32), CoreError> {
        Ok(self.inner.store.turns_now().await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn said_by_bot(&self) -> Result<Vec<(String, AgentId, u64)>, CoreError> {
        Ok(self.inner.store.said_by_bot().await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn away_address(&self) -> Result<Option<String>, CoreError> {
        Ok(self.inner.store.away_address().await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_away_address(&self, address: Option<String>) -> Result<(), CoreError> {
        Ok(self.inner.store.set_away_address(address).await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn figures_key(&self) -> Result<Option<Vec<u8>>, CoreError> {
        Ok(self.inner.store.figures_key().await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_figures_key(&self, hash: Option<Vec<u8>>) -> Result<(), CoreError> {
        Ok(self.inner.store.set_figures_key(hash).await?)
    }

    /// Tells the owner that the server was away from `from` to `to` without being asked to stop.
    pub fn came_back(&self, from: i64, to: i64, why: WhyOut) {
        self.inner
            .notices
            .happened(Happened::CameBack { from, to, why });
    }

    /// Tells the owner that the memory of the machine is nearly full.
    pub fn memory_is_filling(&self, most: Most) {
        self.inner.notices.happened(Happened::MemoryFilling(most));
    }

    /// Tells the owner that the name of this computer has a certificate it did not ask for.
    pub fn another_may_pretend(&self) {
        self.inner.notices.happened(Happened::AnotherMayPretend);
    }

    /// Tells the owner's phone that someone waits at the door for `waits`.
    pub fn someone_waits(&self, waits: Duration) {
        self.inner.notices.happened(Happened::AtTheDoor(waits));
    }

    /// Tells the owner's phone that the computer `label` asks for the backup kept here.
    pub fn backup_is_asked(&self, label: String, waits: Duration) {
        self.inner
            .notices
            .happened(Happened::CopyAsked { label, waits });
    }

    /// Tells the owner that `device` got into this computer by the name of the account.
    pub fn someone_got_in(&self, device: String) {
        self.inner.notices.happened(Happened::GotIn(device));
    }

    /// Where services of the internet reach the server from now on, when they do.
    pub fn set_address(&self, address: Option<String>) {
        if self.inner.notices.set_address(address) {
            self.inner.set_up_number();
        }
    }
}
