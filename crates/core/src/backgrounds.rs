//! The background of the menu of each person, and their photo for it.

use anarchy_store::{Background, BackgroundChoice, PersonId};

use crate::{Core, CoreError, Event, now};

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

/// A webp with the picture alone: what a camera writes in a photo, such as where and when it
/// was taken, comes in chunks of its own, which are refused.
fn is_plain_webp(bytes: &[u8]) -> bool {
    let Some((head, mut rest)) = bytes.split_at_checked(12) else {
        return false;
    };
    if !head.starts_with(b"RIFF") || !head.ends_with(b"WEBP") || rest.is_empty() {
        return false;
    }
    while !rest.is_empty() {
        let Some((chunk, after)) = rest.split_first_chunk::<8>() else {
            return false;
        };
        let [a, b, c, d, size @ ..] = *chunk;
        if matches!(&[a, b, c, d], b"EXIF" | b"XMP ") {
            return false;
        }
        // A chunk of an odd size is followed by a byte of nothing.
        let size = usize::try_from(u32::from_le_bytes(size)).unwrap_or(usize::MAX);
        let Some(after) = after.get(size.saturating_add(size % 2)..) else {
            return false;
        };
        rest = after;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn webp(chunks: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
        let mut inside = b"WEBP".to_vec();
        for (name, data) in chunks {
            inside.extend_from_slice(*name);
            inside.extend_from_slice(&u32::try_from(data.len()).unwrap_or_default().to_le_bytes());
            inside.extend_from_slice(data);
            if data.len() % 2 == 1 {
                inside.push(0);
            }
        }
        let mut file = b"RIFF".to_vec();
        file.extend_from_slice(
            &u32::try_from(inside.len())
                .unwrap_or_default()
                .to_le_bytes(),
        );
        file.append(&mut inside);
        file
    }

    #[test]
    fn only_a_picture_with_nothing_of_the_camera_is_kept() {
        assert!(is_plain_webp(&webp(&[(b"VP8 ", b"abc")])));
        assert!(is_plain_webp(&webp(&[
            (b"VP8X", b"0000000000"),
            (b"VP8 ", b"ab")
        ])));
        for camera in [b"EXIF", b"XMP "] {
            assert!(!is_plain_webp(&webp(&[
                (b"VP8 ", b"ab"),
                (camera, b"place")
            ])));
        }
        assert!(!is_plain_webp(&webp(&[])));
        assert!(!is_plain_webp(b"RIFF\x08\0\0\0WEBPVP8 \xff\0\0\0"));
        assert!(!is_plain_webp(b"\x89PNG\r\n\x1a\n0000"));
    }

    #[test]
    fn a_color_is_six_digits() {
        assert!(is_color("#1e2a3a"));
        for wrong in ["1e2a3a", "#1e2a3", "#1e2a3az", "#gggggg", "red"] {
            assert!(!is_color(wrong), "{wrong}");
        }
    }
}
