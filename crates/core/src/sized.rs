//! A photo made smaller for the screen it is shown on. It is read and written again only when a
//! smaller one is asked, and kept beside the files, where no backup takes it.

use std::{
    io,
    path::{Path, PathBuf},
};

use image::{DynamicImage, ImageDecoder, ImageReader, ImageResult, Limits, codecs::jpeg};
use tokio::sync::Semaphore;

use crate::{Core, log};

/// The folder of the smaller copies, inside that of the files. A start empties it.
pub(crate) const SIZED: &str = ".sized";
/// The longest sides a copy is made of: what is asked takes the next one up.
const SIDES: [u32; 4] = [256, 1024, 2048, 4096];
/// A photo longer than this, or that takes more than this to read, is given as it is.
const LONGEST_SIDE: u32 = 16_000;
const MOST_MEMORY: u64 = 256 * 1024 * 1024;
const QUALITY: u8 = 82;

/// Photos read at the same moment: a screen full of them must not take the machine.
static READING: Semaphore = Semaphore::const_new(2);

/// The photo at `path` with its longest side at `side`, turned as it was taken. `None` when it is
/// no longer than that already.
fn smaller(path: &Path, side: u32) -> ImageResult<Option<Vec<u8>>> {
    let mut reader = ImageReader::open(path)?.with_guessed_format()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(LONGEST_SIDE);
    limits.max_image_height = Some(LONGEST_SIDE);
    limits.max_alloc = Some(MOST_MEMORY);
    reader.limits(limits);
    let mut decoder = reader.into_decoder()?;
    let (width, height) = decoder.dimensions();
    if width.max(height) <= side {
        return Ok(None);
    }
    let turned = decoder.orientation()?;
    let mut photo = DynamicImage::from_decoder(decoder)?.thumbnail(side, side);
    photo.apply_orientation(turned);
    let mut written = Vec::new();
    let encoder = jpeg::JpegEncoder::new_with_quality(&mut written, QUALITY);
    DynamicImage::ImageRgb8(photo.into_rgb8()).write_with_encoder(encoder)?;
    Ok(Some(written))
}

/// Where the copy of `side` of the file `id` is made, when the photo is bigger than that.
async fn made(path: PathBuf, copy: &Path, side: u32) -> io::Result<bool> {
    let Ok(_turn) = READING.acquire().await else {
        return Ok(false);
    };
    let read = tokio::task::spawn_blocking(move || smaller(&path, side)).await?;
    let Some(bytes) = read.map_err(io::Error::other)? else {
        return Ok(false);
    };
    if let Some(folder) = copy.parent() {
        tokio::fs::create_dir_all(folder).await?;
    }
    // Written aside first, so that who asks meanwhile never reads half of it.
    let aside = copy.with_extension("new");
    tokio::fs::write(&aside, bytes).await?;
    tokio::fs::rename(&aside, copy).await?;
    Ok(true)
}

impl Core {
    /// A smaller copy of the photo `id`, kept at `path`, for a screen whose longest side is
    /// `side`. `None` when the file itself is what should be given.
    pub async fn sized_photo(
        &self,
        id: &str,
        path: &Path,
        extension: &str,
        side: u32,
    ) -> Option<PathBuf> {
        if !matches!(extension, "jpg" | "jpeg") {
            return None;
        }
        let side = SIDES.into_iter().find(|one| *one >= side)?;
        let copy = self.inner.files.sized(id).join(format!("{side}.jpg"));
        if tokio::fs::try_exists(&copy).await.unwrap_or(false) {
            return Some(copy);
        }
        match made(path.to_owned(), &copy, side).await {
            Ok(made) => made.then_some(copy),
            Err(error) => {
                log("could not make a photo smaller", &error);
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};
    use image::{GenericImageView, RgbImage};

    use super::*;

    /// A photo given whole to a phone takes seconds to show; one made bigger is a waste.
    #[test]
    fn a_photo_is_made_smaller_only_when_it_is_bigger() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let path = folder.path().join("foto.jpg");
        DynamicImage::ImageRgb8(RgbImage::new(800, 400)).save(&path)?;

        let small = smaller(&path, 256)?.context("not made smaller")?;

        assert_eq!(image::load_from_memory(&small)?.dimensions(), (256, 128));
        assert!(smaller(&path, 1024)?.is_none());
        Ok(())
    }
}
