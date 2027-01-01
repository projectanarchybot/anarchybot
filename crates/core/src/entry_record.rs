//! The record of who entered and what was refused, as it is kept and read.

use anarchy_store::{BrowserId, Entry, NewEntry, PersonId, Role};

use crate::{Core, CoreError, log, now};

impl Core {
    /// Keeps a line of the record. One that cannot be kept is said in the log, and what was
    /// being done goes on: nobody is left outside for it.
    pub async fn note_entry(&self, entry: NewEntry) {
        if let Err(error) = self.inner.store.note_entry(entry, now()).await {
            log("could not keep a line of who entered", &error);
        }
    }

    /// The newest lines: the whole house's for who takes care of it, and one's own for anybody.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn entries(&self, person: PersonId) -> Result<Vec<Entry>, CoreError> {
        // Nothing for a visit, which is nobody of the house and reads only its own.
        let manages = self.inner.store.role_of(person.clone()).await? >= Some(Role::Admin);
        Ok(self.inner.store.entries(person, manages, now()).await?)
    }

    /// Ends the browser that a line let in, said not to be who it claims. Returns whose it was
    /// and which, or nothing when the line is not one this person may act on, or it is already
    /// out.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read or written.
    pub async fn disown_entry(
        &self,
        id: i64,
        person: PersonId,
    ) -> Result<Option<(PersonId, BrowserId)>, CoreError> {
        let Some((of, browser)) = self.inner.store.entry_browser(id, person).await? else {
            return Ok(None);
        };
        self.remove_browser(browser.clone(), Some(of.clone()))
            .await?;
        Ok(Some((of, browser)))
    }
}
