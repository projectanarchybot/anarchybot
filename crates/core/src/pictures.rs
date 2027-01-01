//! What a picture made by the screen looks like from its bytes: the kind, the measures, and that
//! nothing the camera wrote came with it.

/// A webp with the picture alone: what a camera writes in a photo, such as where and when it
/// was taken, comes in chunks of its own, which are refused.
pub(crate) fn is_plain_webp(bytes: &[u8]) -> bool {
    webp_chunks(bytes).is_some_and(|chunks| {
        chunks
            .iter()
            .all(|(name, _)| !matches!(name, b"EXIF" | b"XMP "))
    })
}

/// The chunks of a webp. Nothing when it is not one, or is cut.
fn webp_chunks(bytes: &[u8]) -> Option<Vec<([u8; 4], &[u8])>> {
    let (head, mut rest) = bytes.split_at_checked(12)?;
    if !head.starts_with(b"RIFF") || !head.ends_with(b"WEBP") || rest.is_empty() {
        return None;
    }
    let mut chunks = Vec::new();
    while !rest.is_empty() {
        let (chunk, after) = rest.split_first_chunk::<8>()?;
        let [a, b, c, d, size @ ..] = *chunk;
        let size = usize::try_from(u32::from_le_bytes(size)).ok()?;
        let data = after.get(..size)?;
        // A chunk of an odd size is followed by a byte of nothing.
        rest = after.get(size.saturating_add(size % 2)..)?;
        chunks.push(([a, b, c, d], data));
    }
    Some(chunks)
}

/// The width and height of a whole webp.
fn webp_measures(bytes: &[u8]) -> Option<(u32, u32)> {
    let said = bytes.get(4..8)?.try_into().ok()?;
    if usize::try_from(u32::from_le_bytes(said)).ok()? != bytes.len() - 8 {
        return None;
    }
    let chunks = webp_chunks(bytes)?;
    // The picture itself: without it, what the head says of the measures is of nothing.
    let picture = chunks.iter().find_map(|(name, data)| match name {
        b"VP8 " => {
            let head: [u8; 7] = data.get(3..10)?.try_into().ok()?;
            let [0x9d, 0x01, 0x2a, a, b, c, d] = head else {
                return None;
            };
            let side = |low, high| u32::from(u16::from_le_bytes([low, high]) & 0x3fff);
            Some((side(a, b), side(c, d)))
        }
        b"VP8L" => {
            let head: [u8; 5] = data.get(..5)?.try_into().ok()?;
            let [0x2f, size @ ..] = head else {
                return None;
            };
            let size = u32::from_le_bytes(size);
            Some(((size & 0x3fff) + 1, ((size >> 14) & 0x3fff) + 1))
        }
        _ => None,
    })?;
    let canvas = chunks.iter().find_map(|(name, data)| {
        let [_, _, _, _, a, b, c, d, e, f] = *data.first_chunk::<10>()?;
        let side = |low, middle, high| u32::from_le_bytes([low, middle, high, 0]) + 1;
        (name == b"VP8X").then(|| (side(a, b, c), side(d, e, f)))
    });
    Some(canvas.unwrap_or(picture))
}

/// A whole jpeg without the segments a camera writes in, its width and height, and how many
/// colours each dot has.
pub(crate) fn plain_jpeg(bytes: &[u8]) -> Option<(Vec<u8>, (u32, u32), u8)> {
    let mut rest = bytes.strip_prefix(&[0xff, 0xd8])?;
    if !rest.ends_with(&[0xff, 0xd9]) {
        return None;
    }
    let mut plain = vec![0xff, 0xd8];
    let mut measures: Option<((u32, u32), u8)> = None;
    loop {
        let &[0xff, marker, high, low, ..] = rest else {
            return None;
        };
        // What follows the start of a scan is the picture itself, to the end.
        if marker == 0xda {
            plain.extend_from_slice(rest);
            return measures.map(|(measures, colors)| (plain, measures, colors));
        }
        let length = usize::from(u16::from_be_bytes([high, low]));
        if length < 2 {
            return None;
        }
        let (segment, after) = rest.split_at_checked(length + 2)?;
        rest = after;
        // The frames of every way of writing one. The others of this range are tables.
        if matches!(marker, 0xc0..=0xcf) && !matches!(marker, 0xc4 | 0xc8 | 0xcc) {
            let [_, _, _, _, _, a, b, c, d, colors] = *segment.first_chunk::<10>()?;
            let side = |high, low| u32::from(u16::from_be_bytes([high, low]));
            measures = Some(((side(c, d), side(a, b)), colors));
        }
        // Where and when, the notes of the maker and of whoever edited, and comments.
        if !matches!(marker, 0xe1 | 0xed | 0xfe) {
            plain.extend_from_slice(segment);
        }
    }
}

/// The kind of a square picture no wider than `longest`, and its bytes with nothing of a camera.
pub(crate) fn plain_square(bytes: Vec<u8>, longest: u32) -> Option<Vec<u8>> {
    let (bytes, (width, height)) = if bytes.starts_with(b"RIFF") {
        let measures = webp_measures(&bytes).filter(|_| is_plain_webp(&bytes))?;
        (bytes, measures)
    } else {
        let (bytes, measures, _) = plain_jpeg(&bytes)?;
        (bytes, measures)
    };
    (width == height && (1..=longest).contains(&width)).then_some(bytes)
}

/// The type a kept square is served as.
#[must_use]
pub fn picture_type(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(b"RIFF") {
        "image/webp"
    } else {
        "image/jpeg"
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Context as _, Result};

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

    /// The first bytes of a lossless picture of these measures.
    fn lossless(width: u32, height: u32) -> [u8; 5] {
        let [a, b, c, d] = ((width - 1) | ((height - 1) << 14)).to_le_bytes();
        [0x2f, a, b, c, d]
    }

    /// A jpeg of these measures, with the segments asked before the frame.
    fn jpeg(width: u16, height: u16, before: &[(u8, &[u8])]) -> Vec<u8> {
        let mut file = vec![0xff, 0xd8];
        let [h1, h2] = height.to_be_bytes();
        let [w1, w2] = width.to_be_bytes();
        let frame = [8, h1, h2, w1, w2, 1, 1, 0x11, 0];
        for (marker, data) in before.iter().copied().chain([(0xc0, &frame[..])]) {
            file.extend_from_slice(&[0xff, marker]);
            let length = u16::try_from(data.len() + 2).unwrap_or_default();
            file.extend_from_slice(&length.to_be_bytes());
            file.extend_from_slice(data);
        }
        file.extend_from_slice(&[0xff, 0xda, 0, 2, 7, 0xff, 0xd9]);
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
    fn a_square_is_taken_and_loses_where_and_when_it_was_taken() -> Result<()> {
        let small = webp(&[(b"VP8L", &lossless(256, 256))]);
        assert_eq!(plain_square(small.clone(), 256), Some(small));
        let camera = jpeg(256, 256, &[(0xe1, b"Exif\0\0place"), (0xfe, b"note")]);
        let plain = plain_square(camera, 256).context("a square jpeg is taken")?;
        assert_eq!(plain, jpeg(256, 256, &[]));
        Ok(())
    }

    #[test]
    fn what_is_not_a_small_whole_square_is_refused() {
        let wide = webp(&[(b"VP8L", &lossless(256, 100))]);
        let big = webp(&[(b"VP8L", &lossless(512, 512))]);
        let mut cut = webp(&[(b"VP8L", &lossless(64, 64))]);
        cut.pop();
        let mut short = jpeg(64, 64, &[]);
        short.truncate(short.len() - 2);
        for bytes in [
            wide,
            big,
            cut,
            short,
            jpeg(300, 300, &[]),
            jpeg(0, 0, &[]),
            b"\x89PNG\r\n\x1a\n0000".to_vec(),
            b"not a picture".to_vec(),
            Vec::new(),
        ] {
            assert_eq!(plain_square(bytes, 256), None);
        }
    }
}
