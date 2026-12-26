//! The files a bot makes: a letter, a résumé, a sheet. The bot gives the content in one shape,
//! the same for every format, and the file is written here, so that none carries a macro, a link
//! that loads by itself or a formula nobody asked for.

mod formula;
mod office;
mod pdf;
mod sheet;
mod text;
pub(crate) mod tools;

use serde::Deserialize;

use crate::CoreError;

pub(crate) use formula::check as check_formula;
pub(crate) use office::escaped;
pub(crate) use pdf::slides as slides_pdf;
pub(crate) use sheet::csv_line;
pub(crate) use text::table_preview;

/// The longest name of a file, without its ending.
const LONGEST_NAME: usize = 100;
const MOST_BLOCKS: usize = 2_000;
/// Rows of all the tables and lists together.
const MOST_ROWS: usize = 60_000;
const MOST_COLUMNS: usize = 50;
const LONGEST_CELL: usize = 2_000;
const LONGEST_TEXT: usize = 20_000;
/// All the words of a file together.
const MOST_CHARACTERS: usize = 4_000_000;
/// What Windows takes as a device, with any ending.
const DEVICES: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Format {
    Txt,
    Md,
    Csv,
    Xlsx,
    Docx,
    Pdf,
    /// Our plain text of slides.
    Slides,
    /// A whiteboard, a note for each part.
    Board,
}

impl Format {
    pub(crate) fn extension(self) -> &'static str {
        match self {
            Self::Txt => "txt",
            Self::Md => "md",
            Self::Csv => "csv",
            Self::Xlsx => "xlsx",
            Self::Docx => "docx",
            Self::Pdf => "pdf",
            Self::Slides => "slides",
            Self::Board => "board",
        }
    }
}

/// One cell of a table. A text is always a text, whatever it begins with.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub(crate) enum Cell {
    Number(serde_json::Number),
    /// Asked for on purpose, without the `=`.
    Formula {
        formula: String,
    },
    Text(String),
}

impl Cell {
    /// As a person reads it where nothing is calculated.
    pub(crate) fn shown(&self) -> String {
        match self {
            Self::Number(number) => number.to_string(),
            Self::Formula { formula } => format!("={formula}"),
            Self::Text(text) => text.clone(),
        }
    }
}

/// A part of the content, as the bot gives it: one of the four.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Part {
    heading: Option<String>,
    text: Option<String>,
    list: Option<Vec<String>>,
    #[serde(default)]
    numbered: bool,
    table: Option<Vec<Vec<Cell>>>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Block {
    Heading(String),
    Text(String),
    List {
        items: Vec<String>,
        numbered: bool,
    },
    /// The first row names the columns.
    Table(Vec<Vec<Cell>>),
}

impl Block {
    /// The rows of a sheet this block stands for.
    pub(crate) fn rows(&self) -> Vec<Vec<Cell>> {
        let text = |one: &String| vec![Cell::Text(one.clone())];
        match self {
            Self::Heading(one) | Self::Text(one) => vec![text(one)],
            Self::List { items, .. } => items.iter().map(text).collect(),
            Self::Table(rows) => rows.clone(),
        }
    }
}

/// A file as it is written: its bytes, what is read of it on the screen when its bytes are not
/// words, and what was left out of it.
#[derive(Debug)]
pub(crate) struct Written {
    pub(crate) content: Vec<u8>,
    pub(crate) preview: Option<String>,
    /// Characters the format cannot show.
    pub(crate) left_out: usize,
}

fn wrong<T>(why: &'static str) -> Result<T, CoreError> {
    Err(CoreError::Invalid(why))
}

/// The parts the bot gave, checked against what a file may hold.
pub(crate) fn blocks(parts: Vec<Part>) -> Result<Vec<Block>, CoreError> {
    if parts.is_empty() {
        return wrong("there is nothing in it");
    }
    if parts.len() > MOST_BLOCKS {
        return wrong("it has too many parts: keep what matters");
    }
    let (mut rows, mut characters) = (0, 0);
    let mut count = |text: &str, most: usize| {
        let long = text.chars().count();
        characters += long;
        if long > most || characters > MOST_CHARACTERS {
            return wrong("it is too long: keep what matters");
        }
        Ok(())
    };
    let mut blocks = Vec::with_capacity(parts.len());
    for part in parts {
        let block = match (part.heading, part.text, part.list, part.table) {
            (Some(heading), None, None, None) => {
                count(&heading, LONGEST_CELL)?;
                Block::Heading(heading)
            }
            (None, Some(text), None, None) => {
                count(&text, LONGEST_TEXT)?;
                Block::Text(text)
            }
            (None, None, Some(items), None) => {
                rows += items.len();
                for item in &items {
                    count(item, LONGEST_CELL)?;
                }
                Block::List {
                    items,
                    numbered: part.numbered,
                }
            }
            (None, None, None, Some(table)) => {
                rows += table.len();
                for row in &table {
                    if row.len() > MOST_COLUMNS {
                        return wrong("a table has too many columns");
                    }
                    for cell in row {
                        if let Cell::Formula { formula } = cell {
                            formula::check(formula)?;
                        }
                        count(&cell.shown(), LONGEST_CELL)?;
                    }
                }
                Block::Table(table)
            }
            _ => return wrong("each part is one of heading, text, list or table"),
        };
        if rows > MOST_ROWS {
            return wrong("it has too many rows");
        }
        blocks.push(block);
    }
    Ok(blocks)
}

pub(crate) fn written(format: Format, blocks: &[Block]) -> Result<Written, CoreError> {
    let preview = || Some(text::preview(blocks));
    let whole = |content: Vec<u8>, preview: Option<String>| Written {
        content,
        preview,
        left_out: 0,
    };
    Ok(match format {
        Format::Txt => whole(text::plain(blocks).into_bytes(), None),
        Format::Md => whole(text::markdown(blocks).into_bytes(), None),
        Format::Slides => whole(text::slides(blocks).into_bytes(), None),
        Format::Board => whole(
            crate::shelf::board_of_notes(&text::words(blocks))?.into_bytes(),
            None,
        ),
        Format::Csv => whole(sheet::csv(blocks).into_bytes(), None),
        Format::Xlsx => whole(sheet::xlsx(blocks)?, preview()),
        Format::Docx => whole(office::docx(blocks)?, preview()),
        Format::Pdf => {
            let (content, left_out) = pdf::pdf(blocks)?;
            Written {
                content,
                preview: preview(),
                left_out,
            }
        }
    })
}

/// A title as the name of a file that Linux, macOS and Windows all take.
pub(crate) fn file_name(title: &str, extension: &str) -> String {
    let kept: String = title
        .chars()
        .filter(|one| {
            !one.is_control()
                && !matches!(one, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
        })
        .take(LONGEST_NAME)
        .collect();
    let ending = format!(".{extension}");
    let kept = kept.strip_suffix(&ending).unwrap_or(&kept);
    let name = kept.trim_matches(|one: char| one == '.' || one.is_whitespace());
    let stem = name.split('.').next().unwrap_or_default().trim_end();
    let device = DEVICES.iter().any(|one| stem.eq_ignore_ascii_case(one));
    match name {
        "" => format!("file{ending}"),
        _ if device => format!("_{name}{ending}"),
        _ => format!("{name}{ending}"),
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Result;
    use serde_json::json;

    use super::*;

    fn parts(input: serde_json::Value) -> Result<Vec<Part>, serde_json::Error> {
        serde_json::from_value(input)
    }

    #[test]
    fn a_name_is_taken_by_the_three_systems() {
        for (title, name) in [
            ("Carta à escola", "Carta à escola.pdf"),
            ("a/b\\c:d*e?f\"g<h>i|j", "abcdefghij.pdf"),
            ("../../etc/passwd", "etcpasswd.pdf"),
            ("  fim.  ", "fim.pdf"),
            ("Con", "_Con.pdf"),
            ("LPT1.old", "_LPT1.old.pdf"),
            ("nul .x", "_nul .x.pdf"),
            ("Contas", "Contas.pdf"),
            ("recibo.pdf", "recibo.pdf"),
            ("\u{0}\n..", "file.pdf"),
        ] {
            assert_eq!(file_name(title, "pdf"), name, "{title:?}");
        }
        let long = file_name(&"é".repeat(400), "docx");
        assert_eq!(long.chars().count(), LONGEST_NAME + ".docx".len());
    }

    #[test]
    fn a_part_is_one_thing_and_there_is_a_limit_to_all() -> Result<()> {
        for refused in [
            json!([]),
            json!([{}]),
            json!([{"heading": "a", "text": "b"}]),
            json!([{"table": [vec!["x"; MOST_COLUMNS + 1]]}]),
            json!([{"table": [[{"formula": "WEBSERVICE(\"http://a\")"}]]}]),
            json!([{"text": "x".repeat(LONGEST_TEXT + 1)}]),
            json!([{"table": vec![["x"]; MOST_ROWS + 1]}]),
        ] {
            assert!(blocks(parts(refused)?).is_err());
        }
        let taken = blocks(parts(json!([
            {"heading": "Contas"},
            {"list": ["luz"], "numbered": true},
            {"table": [["Item", "Valor"], ["luz", 12.5], ["soma", {"formula": "SUM(B2:B2)"}]]},
        ]))?)?;
        assert_eq!(taken.len(), 3);
        Ok(())
    }
}
