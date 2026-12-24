//! What an automation may be set off by that is the person's own: the places they mark by name,
//! what their phone says of where it is, and what they watch.

use anarchy_store::{MarkedPlace, NEAR_METRES, PersonId, PlaceId, Watched};

use crate::{Core, CoreError, named, now};

impl Core {
    /// The pages and prices a person watches, for an automation to choose from.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn watched(&self, person: PersonId) -> Result<Vec<Watched>, CoreError> {
        Ok(self.inner.store.watched(person).await?)
    }

    /// The places of a person, by name.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn places(&self, person: PersonId) -> Result<Vec<MarkedPlace>, CoreError> {
        Ok(self.inner.store.places(person).await?)
    }

    /// Marks where a person says a place of theirs is.
    ///
    /// # Errors
    ///
    /// Fails when the name or the point cannot be used, or too many are marked.
    pub async fn mark_place(
        &self,
        by: PersonId,
        name: &str,
        latitude: f64,
        longitude: f64,
    ) -> Result<(), CoreError> {
        let name = named(name)?;
        check(latitude, longitude)?;
        let store = &self.inner.store;
        store.mark_place(by, name, latitude, longitude).await?;
        self.inner.automations_changed();
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_place(&self, by: PersonId, id: PlaceId) -> Result<(), CoreError> {
        self.inner.store.remove_place(by, id).await?;
        self.inner.automations_changed();
        Ok(())
    }

    /// Takes where the phone of a person says it is, within `accuracy` metres. One less sure than
    /// a place is wide says nothing.
    ///
    /// # Errors
    ///
    /// Fails when the point cannot be used.
    pub async fn report_position(
        &self,
        by: PersonId,
        latitude: f64,
        longitude: f64,
        accuracy: f64,
    ) -> Result<(), CoreError> {
        check(latitude, longitude)?;
        if (0.0..=NEAR_METRES).contains(&accuracy) {
            let store = &self.inner.store;
            store
                .report_position(by, latitude, longitude, now())
                .await?;
            self.inner.rescheduled.notify_one();
        }
        Ok(())
    }
}

fn check(latitude: f64, longitude: f64) -> Result<(), CoreError> {
    let on_earth = (-90.0..=90.0).contains(&latitude) && (-180.0..=180.0).contains(&longitude);
    on_earth
        .then_some(())
        .ok_or(CoreError::Invalid("this is no place on earth"))
}
