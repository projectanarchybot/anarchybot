//! Which browsers may talk to the server, known by the hash of the token each one holds.

use anarchy_store::{Browser, BrowserId};

use crate::{Core, CoreError, now};

/// A browser not seen for this long has to enter again.
pub(crate) const IDLE_END: i64 = 60 * 24 * 60 * 60 * 1000;
/// How often it is noted that a browser is in use.
const SEEN_EVERY: i64 = 60 * 60 * 1000;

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

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn add_browser(
        &self,
        token_hash: [u8; 32],
        name: String,
    ) -> Result<BrowserId, CoreError> {
        let id = BrowserId::random();
        let browser = Browser {
            id: id.clone(),
            name,
            seen_at: now(),
        };
        self.inner
            .store
            .add_browser(token_hash, browser, now() - IDLE_END)
            .await?;
        Ok(id)
    }

    /// The browser that holds the token with this hash, if it may still come in.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be used.
    pub async fn browser(&self, token_hash: [u8; 32]) -> Result<Option<BrowserId>, CoreError> {
        let found = self
            .inner
            .store
            .browser(token_hash, now() - IDLE_END)
            .await?;
        let Some(browser) = found else {
            return Ok(None);
        };
        // Looked at first, so that most requests write nothing.
        if browser.seen_at <= now() - SEEN_EVERY {
            self.see_browser(browser.id.clone()).await?;
        }
        Ok(Some(browser.id))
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

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_browser(&self, id: BrowserId) -> Result<(), CoreError> {
        Ok(self.inner.store.remove_browser(id).await?)
    }
}
