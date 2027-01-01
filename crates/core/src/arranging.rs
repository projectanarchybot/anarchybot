//! The order of the bots, the groups and the menu of each person.

use anarchy_store::{Arrangement, Move, OwnWayChange, PersonId};

use crate::{Core, CoreError, Event, now};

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

    /// Changes what a person has their own way, tells their other devices and says until when
    /// they asked not to be disturbed, for what makes a sound.
    ///
    /// # Errors
    ///
    /// Fails when what is asked does not fit, or the database cannot be written.
    pub async fn change_way(
        &self,
        person: PersonId,
        change: Option<OwnWayChange>,
    ) -> Result<Option<i64>, CoreError> {
        if let Some(change) = change {
            let _arranging = self.inner.arranging.lock().await;
            let changed = self.inner.store.change_way(person.clone(), change).await?;
            self.tell_arranged(person.clone(), changed).await?;
        }
        self.inner.quiet_of_until(&person, now()).await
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
