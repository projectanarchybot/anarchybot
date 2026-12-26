//! The first steps of a person, the numbers of their month and the models they keep out of
//! their lists.

use anarchy_store::{FirstSteps, OwnMonth, PersonId};

use crate::{Core, CoreError, now};

impl Core {
    pub(crate) async fn first_steps(
        &self,
        person: PersonId,
    ) -> Result<Option<FirstSteps>, CoreError> {
        Ok(self.inner.store.first_steps(person, now()).await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn close_first_steps(&self, person: PersonId) -> Result<(), CoreError> {
        Ok(self.inner.store.close_first_steps(person).await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn month(&self, person: PersonId, from: i64, to: i64) -> Result<OwnMonth, CoreError> {
        Ok(self.inner.store.month(person, from, to).await?)
    }

    /// Keeps a model out of the lists of a person, or puts it back.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn hide_model(
        &self,
        person: PersonId,
        model: String,
        hidden: bool,
    ) -> Result<(), CoreError> {
        let _arranging = self.inner.arranging.lock().await;
        let changed = self
            .inner
            .store
            .hide_model(person.clone(), model, hidden)
            .await?;
        self.tell_arranged(person, changed).await
    }
}
