//! A drawing a camera reads, out of the blocks of a terminal: two rows of the drawing in each line.

use qrcodegen::{QrCode, QrCodeEcc};

/// The light around the drawing, which cameras look for.
const MARGIN: i32 = 2;

/// `None` for what is too long to be drawn.
pub(super) fn drawing(text: &str, colour: bool) -> Option<String> {
    let code = QrCode::encode_text(text, QrCodeEcc::Low).ok()?;
    let side = code.size() + MARGIN;
    let mut drawing = String::new();
    for y in (-MARGIN..side).step_by(2) {
        // Black on white where it can be said. Without colours, the blocks are the light of the
        // drawing, on the dark of a terminal.
        if colour {
            drawing.push_str("\x1b[30;107m");
        }
        for x in -MARGIN..side {
            let [top, bottom] = [y, y + 1].map(|y| code.get_module(x, y) == colour);
            drawing.push(match (top, bottom) {
                (true, true) => '█',
                (true, false) => '▀',
                (false, true) => '▄',
                (false, false) => ' ',
            });
        }
        if colour {
            drawing.push_str("\x1b[0m");
        }
        drawing.push('\n');
    }
    Some(drawing)
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;

    #[test]
    fn a_drawing_is_square_with_its_margin() -> Result<()> {
        let drawn = drawing("https://example.com/login", false).context("not drawn")?;

        // Version 2 of a drawing has 25 modules a side, and two lines hold two rows each.
        let lines: Vec<_> = drawn.lines().collect();
        assert_eq!(lines.len(), 15);
        assert!(lines.iter().all(|line| line.chars().count() == 29));
        // The margin is light, which without colours is the block.
        assert!(lines[0].chars().all(|block| block == '█'));
        assert!(drawing(&"x".repeat(5000), false).is_none());
        Ok(())
    }
}
