//! How each person is drawn, and what they write about themselves.

use std::sync::{Arc, PoisonError};

use anarchy_store::{Face, Me, PersonId, PhotoChange};

use crate::{
    Core, CoreError, assistant::checked_calls_me, now, people::person_name, pictures::plain_square,
};

/// The most the photo of a person may weigh, once their browser made it small.
pub const MOST_FACE: usize = 64 * 1024;
/// Its widest side.
const FACE_SIDE: u32 = 256;

impl Core {
    /// Everyone who is in, as the screens draw them: kept in memory, so that showing them costs
    /// no read.
    #[must_use]
    pub fn faces(&self) -> Arc<[Face]> {
        let faces = self.inner.faces.read();
        Arc::clone(&faces.unwrap_or_else(PoisonError::into_inner))
    }

    /// Writes the name, what the bots call them, the colour and the photo of a person, all at
    /// once.
    ///
    /// # Errors
    ///
    /// Fails, writing nothing, when a name cannot be used or the photo is not one the screen
    /// makes.
    pub async fn set_me(&self, person: PersonId, me: Me) -> Result<(), CoreError> {
        // Who has a name keeps one; the owner may have none yet, and give only a photo.
        let named = self
            .faces()
            .iter()
            .any(|one| one.id == person && !one.name.is_empty());
        let name = match me.name.trim() {
            "" if !named => String::new(),
            name => person_name(name)?,
        };
        let calls_me = checked_calls_me(&me.calls_me)?;
        let photo = match me.photo {
            PhotoChange::New(photo) => PhotoChange::New(kept_face(photo)?),
            kept => kept,
        };
        let me = Me {
            name,
            calls_me,
            photo,
            ..me
        };
        self.inner.store.set_me(person, me, now()).await?;
        // What an engine that waits was told names them as before.
        self.inner.engines.forget_warm();
        self.inner.read_people().await
    }

    /// The photo of a person kept at `taken`, for who is of the house.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn face_photo(
        &self,
        person: PersonId,
        taken: i64,
    ) -> Result<Option<Vec<u8>>, CoreError> {
        Ok(self.inner.store.person_photo(person, taken).await?)
    }
}

/// A photo of a person or of a group as it is kept: small, square and with nothing of where or
/// with what it was taken.
pub(crate) fn kept_face(photo: Vec<u8>) -> Result<Vec<u8>, CoreError> {
    if photo.len() > MOST_FACE {
        return Err(CoreError::TooBig);
    }
    plain_square(photo, FACE_SIDE).ok_or(CoreError::Invalid("this is not a photo the screen made"))
}
