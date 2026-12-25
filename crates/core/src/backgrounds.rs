//! The background of the menu of each person, and their photo for it.

use anarchy_store::{Background, BackgroundChoice, PersonId};

use crate::{Core, CoreError, Event, now, pictures::is_plain_webp};

/// The most a photo may weigh, once the browser made it small.
pub const MOST_PHOTO: usize = 600_000;

impl Core {
    /// Hands `told` the background of a person, such that no change of it is told in between.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn background(
        &self,
        person: PersonId,
        told: impl FnOnce(&Background),
    ) -> Result<(), CoreError> {
        // The lock of what each person arranges of their screen, which this is part of.
        let _arranging = self.inner.arranging.lock().await;
        told(&self.inner.store.background(person).await?);
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_background(
        &self,
        person: PersonId,
        choice: BackgroundChoice,
    ) -> Result<(), CoreError> {
        let _arranging = self.inner.arranging.lock().await;
        let changed = self
            .inner
            .store
            .set_background(person.clone(), choice)
            .await?;
        self.tell_background(person, changed).await
    }

    /// Keeps the photo a person gave, with the colour of the menu under it.
    ///
    /// # Errors
    ///
    /// Fails when it is not a picture as the screen makes one, or when the database cannot be
    /// written.
    pub async fn keep_background_photo(
        &self,
        person: PersonId,
        photo: Vec<u8>,
        color: String,
    ) -> Result<(), CoreError> {
        if photo.len() > MOST_PHOTO {
            return Err(CoreError::TooBig);
        }
        if !is_plain_webp(&photo) || !is_color(&color) {
            return Err(CoreError::Invalid("this is not a photo the screen made"));
        }
        let _arranging = self.inner.arranging.lock().await;
        let kept = self
            .inner
            .store
            .keep_background_photo(person.clone(), photo, color, now());
        kept.await?;
        self.tell_background(person, true).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_background_photo(&self, person: PersonId) -> Result<(), CoreError> {
        let _arranging = self.inner.arranging.lock().await;
        let changed = self
            .inner
            .store
            .remove_background_photo(person.clone())
            .await?;
        self.tell_background(person, changed).await
    }

    /// The bytes of the photo of a person, for them alone.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn background_photo(&self, person: PersonId) -> Result<Option<Vec<u8>>, CoreError> {
        Ok(self.inner.store.background_photo(person).await?)
    }

    async fn tell_background(&self, person: PersonId, changed: bool) -> Result<(), CoreError> {
        if changed {
            let background = self.inner.store.background(person.clone()).await?;
            self.inner.tell(Event::Background { person, background });
        }
        Ok(())
    }
}

/// `#rrggbb`.
fn is_color(color: &str) -> bool {
    color.strip_prefix('#').is_some_and(|digits| {
        digits.len() == 6 && digits.bytes().all(|digit| digit.is_ascii_hexdigit())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_color_is_six_digits() {
        assert!(is_color("#1e2a3a"));
        for wrong in ["1e2a3a", "#1e2a3", "#1e2a3az", "#gggggg", "red"] {
            assert!(!is_color(wrong), "{wrong}");
        }
    }
}
