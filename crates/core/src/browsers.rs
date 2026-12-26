//! Which browsers may talk to the server, known by the hash of the token each one holds.

use anarchy_store::{Browser, BrowserId, PersonId, Role, Sight};

use crate::{Core, CoreError, now};

/// A browser not seen for this long has to enter again.
pub(crate) const IDLE_END: i64 = 60 * 24 * 60 * 60 * 1000;
/// How often it is noted that a browser is in use.
const SEEN_EVERY: i64 = 60 * 60 * 1000;

/// What a new token was given to.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Device {
    Screen,
    /// A screen that came in through the account.
    ByAccount,
    Extension,
}

/// The browser asking, whose it is and what they may do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Who {
    pub browser: BrowserId,
    pub person: PersonId,
    pub role: Role,
    /// Whether they say yes or no to what a bot asks.
    pub answers: bool,
}

impl Who {
    /// The person, when it is not the owner, who is not written anywhere.
    #[must_use]
    pub fn other_than_owner(&self) -> Option<PersonId> {
        (!self.person.is_owner()).then(|| self.person.clone())
    }

    /// What they see of what is a person's own: whoever only reads has nothing of their own.
    #[must_use]
    pub fn sight(&self) -> Sight {
        (self.role > Role::Viewer).then(|| self.person.clone())
    }

    /// Whose spending they are shown: all of it, without one, for who takes care of the
    /// installation.
    #[must_use]
    pub fn spends(&self) -> Sight {
        (self.role < Role::Admin).then(|| self.person.clone())
    }
}

impl Core {
    /// What tells this server from any other, the same every time it starts over the same data.
    #[must_use]
    pub fn server_id(&self) -> &str {
        &self.inner.server_id
    }

    /// What the person chose about the terminal in the browser.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn terminal_choice(&self) -> Result<Option<bool>, CoreError> {
        Ok(self.inner.store.terminal_choice().await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_terminal_choice(&self, on: Option<bool>) -> Result<(), CoreError> {
        Ok(self.inner.store.set_terminal_choice(on).await?)
    }

    /// A browser of the owner.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn add_browser(
        &self,
        token_hash: [u8; 32],
        name: String,
    ) -> Result<BrowserId, CoreError> {
        self.add_device(token_hash, name, PersonId::owner(), Device::Screen)
            .await
    }

    /// The same, of one that came in through the account.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn add_browser_by_account(
        &self,
        token_hash: [u8; 32],
        name: String,
    ) -> Result<BrowserId, CoreError> {
        self.add_device(token_hash, name, PersonId::owner(), Device::ByAccount)
            .await
    }

    /// The extension of a browser of `person`, with a key that opens only its own door.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn add_extension(
        &self,
        token_hash: [u8; 32],
        name: String,
        person: PersonId,
    ) -> Result<BrowserId, CoreError> {
        self.add_device(token_hash, name, person, Device::Extension)
            .await
    }

    async fn add_device(
        &self,
        token_hash: [u8; 32],
        name: String,
        person_id: PersonId,
        device: Device,
    ) -> Result<BrowserId, CoreError> {
        let id = BrowserId::random();
        let browser = Browser {
            id: id.clone(),
            name,
            seen_at: now(),
            person_id,
            extension: device == Device::Extension,
            anywhere: device == Device::ByAccount,
        };
        self.inner
            .store
            .add_browser(token_hash, browser, now() - IDLE_END)
            .await?;
        Ok(id)
    }

    /// Who holds the token with this hash, if they may still come in.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be used.
    pub async fn browser(&self, token_hash: [u8; 32]) -> Result<Option<Who>, CoreError> {
        self.known_device(token_hash, false).await
    }

    /// As [`Core::browser`], of the key of an extension.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be used.
    pub async fn extension(&self, token_hash: [u8; 32]) -> Result<Option<Who>, CoreError> {
        self.known_device(token_hash, true).await
    }

    async fn known_device(
        &self,
        token_hash: [u8; 32],
        extension: bool,
    ) -> Result<Option<Who>, CoreError> {
        let found = self
            .inner
            .store
            .browser(token_hash, now() - IDLE_END, extension)
            .await?;
        let Some((browser, role, answers)) = found else {
            return Ok(None);
        };
        // Looked at first, so that most requests write nothing.
        if browser.seen_at <= now() - SEEN_EVERY {
            self.see_browser(browser.id.clone()).await?;
        }
        Ok(Some(Who {
            browser: browser.id,
            person: browser.person_id,
            role,
            answers,
        }))
    }

    /// Notes that a browser is still in use.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn see_browser(&self, id: BrowserId) -> Result<(), CoreError> {
        let at = now();
        Ok(self
            .inner
            .store
            .see_browser(id, at, at - SEEN_EVERY)
            .await?)
    }

    /// Every browser that may come in, the latest seen first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn browsers(&self) -> Result<Vec<Browser>, CoreError> {
        Ok(self.inner.store.browsers(now() - IDLE_END).await?)
    }

    /// Ends a browser. With `of`, only one of that person: `false` when it is of another.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_browser(
        &self,
        id: BrowserId,
        of: Option<PersonId>,
    ) -> Result<bool, CoreError> {
        Ok(self.inner.store.remove_browser(id, of).await?)
    }
}
