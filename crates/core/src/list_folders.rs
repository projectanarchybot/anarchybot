//! The folders a person keeps their routines and automations in.

use anarchy_store::{FolderChange, ListFolder, Listing, PersonId};

use crate::{Core, CoreError, Event, named};

impl Core {
    /// The folders of a person, in their order.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn list_folders(
        &self,
        person: PersonId,
        list: Listing,
    ) -> Result<Vec<ListFolder>, CoreError> {
        Ok(self.inner.store.list_folders(person, list).await?)
    }

    /// Does one thing with the folders of a person, which changes nobody's access.
    ///
    /// # Errors
    ///
    /// Fails when a name cannot be used, or there are too many folders.
    pub async fn arrange_folders(
        &self,
        person: PersonId,
        list: Listing,
        change: FolderChange,
    ) -> Result<(), CoreError> {
        let change = match change {
            FolderChange::Save { id, name } => FolderChange::Save {
                id,
                name: named(&name)?,
            },
            other => other,
        };
        self.inner
            .store
            .arrange_folders(person, list, change)
            .await?;
        self.inner.tell(match list {
            Listing::Routines => Event::Routines,
            Listing::Automations => Event::Automations,
        });
        Ok(())
    }
}
