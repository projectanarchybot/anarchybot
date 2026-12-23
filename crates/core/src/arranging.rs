//! The order of the bots, the groups and the menu of each person.

use anarchy_store::{Arrangement, Move, PersonId};

use crate::{Core, CoreError, Event};

impl Core {
    /// Hands `told` the order of a person, such that no change of it is told in between.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn arrangement(
        &self,
        person: PersonId,
        told: impl FnOnce(&Arrangement),
    ) -> Result<(), CoreError> {
        let _arranging = self.inner.arranging.lock().await;
        told(&self.inner.store.arrangement(person).await?);
        Ok(())
    }

    /// Takes one thing of a person to another place. What is gone, or not for them to see,
    /// changes nothing and refuses nothing.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn arrange(&self, person: PersonId, moved: Move) -> Result<(), CoreError> {
        let _arranging = self.inner.arranging.lock().await;
        let changed = self.inner.store.arrange(person.clone(), moved).await?;
        self.tell_arranged(person, changed).await
    }

    /// Keeps the menu a browser already had, when the person has none yet.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn start_menu(&self, person: PersonId, keys: Vec<String>) -> Result<(), CoreError> {
        let _arranging = self.inner.arranging.lock().await;
        let changed = self.inner.store.start_menu(person.clone(), keys).await?;
        self.tell_arranged(person, changed).await
    }

    pub(crate) async fn tell_arranged(
        &self,
        person: PersonId,
        changed: bool,
    ) -> Result<(), CoreError> {
        if changed {
            let arrangement = self.inner.store.arrangement(person.clone()).await?;
            self.inner.tell(Event::Arranged {
                person,
                arrangement,
            });
        }
        Ok(())
    }
}
