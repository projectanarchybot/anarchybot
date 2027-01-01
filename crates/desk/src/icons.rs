//! The pictures of the icon and of its menu: the logo with a dot that says how it is, and the
//! icons of the web in the two colours of the design.

use crate::menu::{Pick, State};

/// The icon by the clock, as a PNG.
pub(crate) fn of_state(state: State) -> &'static [u8] {
    match state {
        State::Stopped => include_bytes!("../icons/stopped.png"),
        State::On { waiting: 1.., .. } => include_bytes!("../icons/waiting.png"),
        State::On { .. } => include_bytes!("../icons/on.png"),
    }
}

/// The icon of a row of the menu, as a PNG.
pub(crate) fn of_pick(pick: Pick) -> &'static [u8] {
    match pick {
        Pick::Open => include_bytes!("../icons/open.png"),
        Pick::Phone => include_bytes!("../icons/phone.png"),
        Pick::Settings => include_bytes!("../icons/settings.png"),
        Pick::Stop => include_bytes!("../icons/stop.png"),
    }
}

/// The dots of a picture, as red, green, blue and how solid, with its width and height.
#[cfg(any(test, windows, target_os = "linux"))]
pub(crate) fn dots(picture: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(picture))
        .read_info()
        .ok()?;
    let mut dots = vec![0; reader.output_buffer_size()?];
    let read = reader.next_frame(&mut dots).ok()?;
    let four = read.color_type == png::ColorType::Rgba && read.bit_depth == png::BitDepth::Eight;
    dots.truncate(read.buffer_size());
    four.then_some((dots, read.width, read.height))
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result, ensure};

    use super::*;

    /// Catches a picture saved in a form the icon cannot show, which would leave it blank.
    #[test]
    fn every_picture_can_be_shown() -> Result<()> {
        let states = [
            State::Stopped,
            State::On {
                working: 0,
                waiting: 0,
            },
            State::On {
                working: 0,
                waiting: 1,
            },
        ];
        let pictures = states
            .map(of_state)
            .into_iter()
            .chain(Pick::ALL.map(of_pick));
        for picture in pictures {
            let (dots, width, height) = dots(picture).context("a picture")?;
            ensure!(width == height && dots.len() == (width * height * 4) as usize);
        }
        Ok(())
    }
}
