//! PDF written by hand: A4 pages in the Helvetica every reader has, which shows the letters of
//! Western Europe with their accents. What it cannot show, such as emoji, is left out and
//! counted.

use std::{fmt::Write as _, mem::take};

use super::{Block, Cell};
use crate::{CoreError, pictures::plain_jpeg, shelf::Slide};

/// A4, in points.
const WIDTH: f32 = 595.0;
const HEIGHT: f32 = 842.0;
const MARGIN: f32 = 56.0;
const INSIDE: f32 = WIDTH - 2.0 * MARGIN;
/// More columns than this leave no room for a word.
const MOST_COLUMNS: usize = 12;
const TEXT: f32 = 11.0;
const HEADING: f32 = 15.0;
const CELL: f32 = 10.0;
const PADDING: f32 = 4.0;

/// The widths of Helvetica from the space to the tilde, in thousandths of the size.
const WIDTHS: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667,
    611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500,
    222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];
/// What Windows-1252 has where Latin-1 has nothing.
const MORE: [(char, u8); 17] = [
    ('€', 0x80),
    ('‚', 0x82),
    ('„', 0x84),
    ('…', 0x85),
    ('†', 0x86),
    ('‡', 0x87),
    ('‰', 0x89),
    ('Š', 0x8a),
    ('Œ', 0x8c),
    ('‘', 0x91),
    ('’', 0x92),
    ('“', 0x93),
    ('”', 0x94),
    ('•', 0x95),
    ('–', 0x96),
    ('—', 0x97),
    ('œ', 0x9c),
];

/// A letter as the byte the font knows it by.
fn byte_of(one: char) -> Option<u8> {
    match one {
        ' '..='~' | '\u{a0}'..='\u{ff}' => u8::try_from(one).ok(),
        '\t' | '\u{2000}'..='\u{200a}' | '\u{202f}' => Some(b' '),
        _ => MORE
            .iter()
            .find_map(|&(known, byte)| (known == one).then_some(byte)),
    }
}

/// What the font can show of a text, counting what it cannot.
fn kept(text: &str, left_out: &mut usize) -> String {
    let mut kept = String::with_capacity(text.len());
    for one in text.chars() {
        match one {
            '→' => kept.push_str("->"),
            '\n' => kept.push(one),
            // Says how the letter before is drawn, and is nothing by itself.
            '\u{200b}'..='\u{200f}' | '\u{fe00}'..='\u{fe0f}' => {}
            _ if byte_of(one).is_some() => kept.push(one),
            _ if one.is_control() => {}
            _ => *left_out += 1,
        }
    }
    kept
}

fn width_of(one: char, size: f32, bold: bool) -> f32 {
    let thousandths = match one {
        ' '..='~' => WIDTHS[usize::from(u8::try_from(one).unwrap_or(b' ') - b' ')],
        'ì'..='ï' => 278,
        'À'..='Þ' => 722,
        '—' | '…' | '‰' | 'Œ' => 1000,
        _ => 600,
    };
    // Bold is a little wider: taken as wider still, so that nothing crosses the margin.
    let wider = if bold { 1.12 } else { 1.0 };
    f32::from(thousandths) * size * wider / 1000.0
}

/// A text in lines that fit a width. A word longer than a line is cut across lines.
fn wrapped(text: &str, size: f32, bold: bool, width: f32) -> Vec<String> {
    let space = width_of(' ', size, bold);
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        let mut used = 0.0;
        for word in paragraph.split_whitespace() {
            let long: f32 = word.chars().map(|one| width_of(one, size, bold)).sum();
            if !line.is_empty() && used + space + long > width {
                lines.push(take(&mut line));
                used = 0.0;
            } else if !line.is_empty() {
                line.push(' ');
                used += space;
            }
            for one in word.chars() {
                let next = width_of(one, size, bold);
                if !line.is_empty() && used + next > width {
                    lines.push(take(&mut line));
                    used = 0.0;
                }
                line.push(one);
                used += next;
            }
        }
        lines.push(line);
    }
    lines
}

/// The pages being written, from the top down.
struct Pages {
    done: Vec<String>,
    page: String,
    /// The line the next thing is written on, from the bottom of the page.
    y: f32,
}

impl Pages {
    /// Goes down by `height`, to a new page when this one has no room for it.
    fn down(&mut self, height: f32) {
        if self.y - height < MARGIN {
            self.done.push(take(&mut self.page));
            self.y = HEIGHT - MARGIN;
        }
        self.y -= height;
    }

    /// Space before what follows, which a new page does not need.
    fn gap(&mut self, height: f32) {
        if self.y < HEIGHT - MARGIN {
            self.y -= height;
        }
    }

    fn write(&mut self, x: f32, text: &str, size: f32, bold: bool) {
        if text.is_empty() {
            return;
        }
        let font = if bold { 2 } else { 1 };
        let y = self.y;
        // Writing to a string never fails.
        let _ = write!(self.page, "BT /F{font} {size} Tf {x:.1} {y:.1} Td <");
        for byte in text.chars().filter_map(byte_of) {
            let _ = write!(self.page, "{byte:02X}");
        }
        self.page.push_str("> Tj ET\n");
    }

    fn rule(&mut self) {
        let (y, to) = (self.y - PADDING, MARGIN + INSIDE);
        let _ = writeln!(
            self.page,
            "0.7 G 0.5 w {MARGIN} {y:.1} m {to} {y:.1} l S 0 G"
        );
    }

    /// Lines one under the other, with `marker` before the first.
    fn lines(&mut self, lines: &[String], size: f32, bold: bool, marker: Option<&str>) {
        let indent = if marker.is_some() { 18.0 } else { 0.0 };
        for (at, line) in lines.iter().enumerate() {
            self.down(size * 1.4);
            if let Some(marker) = marker.filter(|_| at == 0) {
                self.write(MARGIN + 2.0, marker, size, bold);
            }
            self.write(MARGIN + indent, line, size, bold);
        }
    }

    fn table(&mut self, rows: &[Vec<Cell>], left_out: &mut usize) -> Result<(), CoreError> {
        let columns = rows.iter().map(Vec::len).max().unwrap_or_default();
        if columns > MOST_COLUMNS {
            return Err(CoreError::Invalid(
                "a table this wide does not fit a page: make a sheet (xlsx) instead",
            ));
        }
        let wide = INSIDE / f32::from(u8::try_from(columns.max(1)).unwrap_or(1));
        self.gap(6.0);
        for (at, row) in rows.iter().enumerate() {
            let bold = at == 0;
            let cells: Vec<_> = row
                .iter()
                .map(|cell| {
                    let text = kept(&cell.shown(), left_out);
                    wrapped(&text, CELL, bold, wide - 2.0 * PADDING)
                })
                .collect();
            let tallest = cells.iter().map(Vec::len).max().unwrap_or(1);
            // One line of the row at a time, so that a tall one goes on in the next page.
            for line in 0..tallest {
                self.down(CELL * 1.4);
                let mut x = MARGIN + PADDING;
                for cell in &cells {
                    if let Some(text) = cell.get(line) {
                        self.write(x, text, CELL, bold);
                    }
                    x += wide;
                }
            }
            self.rule();
            self.y -= PADDING * 2.0;
        }
        self.gap(6.0);
        Ok(())
    }
}

/// A JPEG drawn on a page, with its measures and the colours of each dot.
struct Picture {
    bytes: Vec<u8>,
    size: (u32, u32),
    colors: u8,
}

/// One page as it is written: what is drawn, and the picture it draws.
struct Page {
    content: String,
    picture: Option<Picture>,
}

/// The objects of the file, and the table that says where each begins.
fn file(pages: &[Page], (width, height): (f32, f32)) -> Vec<u8> {
    let font = |name: &str| {
        format!("<</Type/Font/Subtype/Type1/BaseFont/{name}/Encoding/WinAnsiEncoding>>")
    };
    // The catalogue, the tree of pages and the two fonts come first.
    let mut objects: Vec<Vec<u8>> = vec![Vec::new(), Vec::new()];
    objects.push(font("Helvetica").into_bytes());
    objects.push(font("Helvetica-Bold").into_bytes());
    let mut kids = String::new();
    for page in pages {
        let own = objects.len() + 1;
        let content = own + 1;
        let _ = write!(kids, "{own} 0 R ");
        let picture = match page.picture {
            Some(_) => format!("/XObject<</Im {} 0 R>>", content + 1),
            None => String::new(),
        };
        objects.push(
            format!(
                "<</Type/Page/Parent 2 0 R/MediaBox[0 0 {width} {height}]\
                 /Resources<</Font<</F1 3 0 R/F2 4 0 R>>{picture}>>/Contents {content} 0 R>>"
            )
            .into_bytes(),
        );
        let drawn = &page.content;
        objects.push(format!("<</Length {}>>\nstream\n{drawn}endstream", drawn.len()).into_bytes());
        if let Some(Picture {
            bytes,
            size: (across, down),
            colors,
        }) = &page.picture
        {
            let space = match colors {
                1 => "DeviceGray",
                4 => "DeviceCMYK",
                _ => "DeviceRGB",
            };
            let mut object = format!(
                "<</Type/XObject/Subtype/Image/Width {across}/Height {down}/ColorSpace/{space}\
                 /BitsPerComponent 8/Filter/DCTDecode/Length {}>>\nstream\n",
                bytes.len()
            )
            .into_bytes();
            object.extend_from_slice(bytes);
            object.extend_from_slice(b"\nendstream");
            objects.push(object);
        }
    }
    objects[0] = b"<</Type/Catalog/Pages 2 0 R>>".to_vec();
    objects[1] = format!("<</Type/Pages/Kids[{kids}]/Count {}>>", pages.len()).into_bytes();

    let mut written = b"%PDF-1.7\n".to_vec();
    let mut starts = Vec::with_capacity(objects.len());
    for (number, object) in (1..).zip(&objects) {
        starts.push(written.len());
        written.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        written.extend_from_slice(object);
        written.extend_from_slice(b"\nendobj\n");
    }
    let table = written.len();
    let count = objects.len() + 1;
    let mut end = format!("xref\n0 {count}\n0000000000 65535 f \n");
    for start in starts {
        // Writing to a string never fails.
        let _ = writeln!(end, "{start:010} 00000 n ");
    }
    let _ = write!(
        end,
        "trailer\n<</Size {count}/Root 1 0 R>>\nstartxref\n{table}\n%%EOF\n"
    );
    written.extend_from_slice(end.as_bytes());
    written
}

/// A slide, 16 by 9, in points.
const SLIDE: (f32, f32) = (960.0, 540.0);
const SLIDE_MARGIN: f32 = 56.0;
/// Where the picture of a slide goes, from its left edge; the words keep left of it.
const PICTURE_LEFT: f32 = 540.0;
/// The soft violet behind a slide and the ink written on it, as the screen has them.
const SLIDE_PAPER: &str = "0.925 0.91 0.996 rg";
const SLIDE_INK: &str = "0.329 0.22 0.784 rg";

/// Where a picture fits inside a room, keeping its shape: its place and size.
fn fitted((across, down): (u32, u32), (x, y, wide, tall): (f32, f32, f32, f32)) -> [f32; 4] {
    // Measures of a JPEG fit in 16 bits.
    let side = |one: u32| f32::from(u16::try_from(one.max(1)).unwrap_or(u16::MAX));
    let scale = (wide / side(across)).min(tall / side(down));
    let (width, height) = (side(across) * scale, side(down) * scale);
    [
        x + (wide - width) / 2.0,
        y + (tall - height) / 2.0,
        width,
        height,
    ]
}

/// The slides as pages: the title, what is said and the picture. What does not fit a page is left
/// out, and what is for the presenter is not written. A picture that is no JPEG is named.
pub(crate) fn slides(slides: &[(Slide, Option<Vec<u8>>)]) -> Vec<u8> {
    let pages: Vec<Page> = slides
        .iter()
        .map(|(slide, bytes)| {
            let picture = bytes
                .as_deref()
                .and_then(plain_jpeg)
                .map(|(bytes, size, colors)| Picture {
                    bytes,
                    size,
                    colors,
                });
            let named = slide.picture.as_ref().filter(|_| picture.is_none());
            let mut left_out = 0;
            let wide = match picture {
                Some(_) => PICTURE_LEFT - SLIDE_MARGIN - 24.0,
                None => SLIDE.0 - 2.0 * SLIDE_MARGIN,
            };
            let mut pages = Pages {
                done: Vec::new(),
                page: String::new(),
                y: SLIDE.1 - SLIDE_MARGIN,
            };
            let _ = write!(
                pages.page,
                "{SLIDE_PAPER} 0 0 {} {} re f\n{SLIDE_INK}\n",
                SLIDE.0, SLIDE.1
            );
            let mut write = |pages: &mut Pages, text: &str, size: f32, bold: bool, marker: bool| {
                let indent = if marker { 22.0 } else { 0.0 };
                let lines = wrapped(&kept(text, &mut left_out), size, bold, wide - indent);
                for (at, line) in lines.iter().enumerate() {
                    pages.y -= size * 1.4;
                    if pages.y < SLIDE_MARGIN {
                        return;
                    }
                    if marker && at == 0 {
                        pages.write(SLIDE_MARGIN + 2.0, "•", size, bold);
                    }
                    pages.write(SLIDE_MARGIN + indent, line, size, bold);
                }
                pages.y -= size * 0.5;
            };
            write(&mut pages, &slide.title, 34.0, true, false);
            for line in &slide.lines {
                write(&mut pages, &line.text, 19.0, false, line.item);
            }
            if let Some(named) = named {
                write(&mut pages, &format!("[{}]", named.name), 13.0, false, false);
            }
            if let Some(picture) = &picture {
                let room = (
                    PICTURE_LEFT,
                    SLIDE_MARGIN,
                    SLIDE.0 - PICTURE_LEFT - SLIDE_MARGIN,
                    SLIDE.1 - 2.0 * SLIDE_MARGIN,
                );
                let [x, y, width, height] = fitted(picture.size, room);
                let _ = writeln!(
                    pages.page,
                    "q {width:.1} 0 0 {height:.1} {x:.1} {y:.1} cm /Im Do Q"
                );
            }
            Page {
                content: pages.page,
                picture,
            }
        })
        .collect();
    file(&pages, SLIDE)
}

/// The file, and how many characters were left out of it.
pub(super) fn pdf(blocks: &[Block]) -> Result<(Vec<u8>, usize), CoreError> {
    let mut left_out = 0;
    let mut pages = Pages {
        done: Vec::new(),
        page: String::new(),
        y: HEIGHT - MARGIN,
    };
    for block in blocks {
        match block {
            Block::Heading(text) => {
                pages.gap(10.0);
                let lines = wrapped(&kept(text, &mut left_out), HEADING, true, INSIDE);
                pages.lines(&lines, HEADING, true, None);
                pages.gap(4.0);
            }
            Block::Text(text) => {
                let lines = wrapped(&kept(text, &mut left_out), TEXT, false, INSIDE);
                pages.lines(&lines, TEXT, false, None);
                pages.gap(6.0);
            }
            Block::List { items, numbered } => {
                for (number, item) in (1..).zip(items) {
                    let marker = match numbered {
                        true => format!("{number}."),
                        false => "•".to_owned(),
                    };
                    let item = kept(item, &mut left_out);
                    let lines = wrapped(&item, TEXT, false, INSIDE - 18.0);
                    pages.lines(&lines, TEXT, false, Some(&marker));
                }
                pages.gap(6.0);
            }
            Block::Table(rows) => pages.table(rows, &mut left_out)?,
        }
    }
    pages.done.push(take(&mut pages.page));
    let pages: Vec<Page> = pages
        .done
        .into_iter()
        .map(|content| Page {
            content,
            picture: None,
        })
        .collect();
    Ok((file(&pages, (WIDTH, HEIGHT)), left_out))
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;

    #[test]
    fn accents_stay_emoji_are_counted_and_a_long_word_keeps_the_margin() -> Result<()> {
        let word = "inconstitucionalissimamente".repeat(20);
        let (file, left_out) = pdf(&[
            Block::Heading("Currículo".to_owned()),
            Block::Text(format!("ação 🎓❤️ {word}")),
        ])?;

        let file = String::from_utf8(file).context("not text")?;
        assert!(file.starts_with("%PDF-1.7") && file.ends_with("%%EOF\n"));
        // "ação" in Windows-1252.
        assert!(file.contains("61E7E36F"), "{file}");
        assert_eq!(left_out, 2);
        for line in wrapped(&word, TEXT, false, INSIDE) {
            let width: f32 = line.chars().map(|one| width_of(one, TEXT, false)).sum();
            assert!(width <= INSIDE, "{width}");
        }
        Ok(())
    }

    /// A slide per page, its title written, and a JPEG drawn where it fits.
    #[test]
    fn each_slide_is_a_page_and_its_picture_is_drawn() -> Result<()> {
        let slide = |title: &str| Slide {
            title: title.to_owned(),
            ..Slide::default()
        };
        let mut jpeg = vec![0xff, 0xd8, 0xff, 0xc0, 0, 11, 8, 0, 4, 0, 8, 1, 1, 0x11, 0];
        jpeg.extend_from_slice(&[0xff, 0xda, 0, 2, 7, 0xff, 0xd9]);
        let file = slides(&[(slide("Um"), Some(jpeg)), (slide("Dois"), None)]);

        let file = String::from_utf8_lossy(&file);
        assert_eq!(file.matches("/Type/Page/").count(), 2);
        assert!(
            file.contains("/Width 8/Height 4/ColorSpace/DeviceGray"),
            "{file}"
        );
        assert!(file.contains("/Im Do"));
        Ok(())
    }

    #[test]
    fn a_long_table_runs_over_many_pages_and_a_wide_one_is_refused() -> Result<()> {
        let rows = vec![vec![Cell::Text("linha".to_owned()); 3]; 2_000];
        let (file, _) = pdf(&[Block::Table(rows)])?;
        let file = String::from_utf8(file).context("not text")?;

        assert!(file.matches("/Type/Page/").count() > 20);
        let wide = vec![vec![Cell::Text("x".to_owned()); MOST_COLUMNS + 1]];
        assert!(pdf(&[Block::Table(wide)]).is_err());
        Ok(())
    }
}
