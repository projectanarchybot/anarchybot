//! The preparing of the server when it is first opened, and what its owner chooses in it.

use anarchy_store::{PersonId, make_folder};

use crate::{Core, CoreError, Event, existing_folder};

/// The last step: the five of the preparing, then the server ready, then the first bot.
const LAST_STEP: u8 = 6;

impl Core {
    /// The step the preparing of the server is at. Absent once it is over.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn preparing(&self) -> Result<Option<u8>, CoreError> {
        Ok(self.inner.store.preparing().await?)
    }

    /// Goes to a step of the preparing. One that is over stays over.
    ///
    /// # Errors
    ///
    /// Fails when there is no such step, or the database cannot be written.
    pub async fn prepare(&self, step: u8) -> Result<(), CoreError> {
        if step > LAST_STEP {
            return Err(CoreError::Invalid("there is no such step"));
        }
        self.inner.store.set_preparing(step).await?;
        self.inner.tell(Event::Workspace);
        Ok(())
    }

    /// The person makes their first bot later. Said by the owner, it also ends the preparing.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn bot_later(&self, person: PersonId, owner: bool) -> Result<(), CoreError> {
        self.inner.store.bot_later(person, owner).await?;
        self.inner.tell(Event::Workspace);
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn daily_backup(&self) -> Result<bool, CoreError> {
        Ok(self.inner.store.daily_backup().await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_daily_backup(&self, on: bool) -> Result<(), CoreError> {
        Ok(self.inner.store.set_daily_backup(on).await?)
    }

    /// The folder new bots work in: the one the owner chose, or the one of the server.
    ///
    /// # Errors
    ///
    /// Fails when the folder of the server cannot be made, or the database cannot be read.
    pub async fn bots_folder(&self) -> Result<String, CoreError> {
        if let Some(chosen) = self.inner.store.bots_folder().await? {
            return Ok(chosen);
        }
        let folder = &self.inner.assistant_folder;
        make_folder(folder)?;
        Ok(folder.to_str().ok_or(CoreError::Folder)?.to_owned())
    }

    /// Chooses where new bots work. The ones there are stay where they were.
    ///
    /// # Errors
    ///
    /// Fails when there is no such folder, or the database cannot be written.
    pub async fn set_bots_folder(&self, path: &str) -> Result<(), CoreError> {
        let path = existing_folder(path).await?;
        Ok(self.inner.store.set_bots_folder(path).await?)
    }
}
