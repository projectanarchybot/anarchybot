//! The content as words: plain, as Markdown, and what the screen reads of a file whose bytes
//! are not words.

use std::fmt::Write as _;

use super::{Block, Cell};

/// Rows of tables and lists the screen is given of a long file.
const PREVIEW_ROWS: usize = 500;

fn row_of(row: &[Cell], between: &str, clean: impl Fn(String) -> String) -> String {
    let cells: Vec<_> = row.iter().map(|cell| clean(cell.shown())).collect();
    cells.join(between)
}

pub(super) fn plain(blocks: &[Block]) -> String {
    let parts: Vec<String> = blocks
        .iter()
        .map(|block| match block {
            Block::Heading(text) | Block::Text(text) => text.clone(),
            Block::List { items, numbered } => (1..)
                .zip(items)
                .map(|(number, item)| match numbered {
                    true => format!("{number}. {item}"),
                    false => format!("- {item}"),
                })
                .collect::<Vec<_>>()
                .join("\n"),
            Block::Table(rows) => rows
                .iter()
                .map(|row| row_of(row, "\t", |cell| cell.replace(['\t', '\n'], " ")))
                .collect::<Vec<_>>()
                .join("\n"),
        })
        .collect();
    parts.join("\n\n") + "\n"
}

/// The text of slides: a heading begins one, and what follows is said on it as it is written.
pub(super) fn slides(blocks: &[Block]) -> String {
    let parts: Vec<String> = blocks
        .iter()
        .map(|block| match block {
            Block::Heading(heading) => format!("# {}", heading.replace('\n', " ")),
            _ => plain(std::slice::from_ref(block)).trim_end().to_owned(),
        })
        .collect();
    parts.join("\n") + "\n"
}

/// Each thing said, one by one.
pub(super) fn words(blocks: &[Block]) -> Vec<String> {
    blocks
        .iter()
        .flat_map(|block| match block {
            Block::Heading(text) | Block::Text(text) => vec![text.clone()],
            Block::List { items, .. } => items.clone(),
            Block::Table(rows) => rows
                .iter()
                .map(|row| row_of(row, ", ", |cell| cell))
                .collect(),
        })
        .collect()
}

/// Markdown with no more than `rows` of each list and table.
fn marked(blocks: &[Block], mut rows: usize) -> String {
    let mut text = String::new();
    for block in blocks {
        // Writing to a string never fails.
        match block {
            Block::Heading(heading) => {
                let _ = writeln!(text, "## {}\n", heading.replace('\n', " "));
            }
            Block::Text(paragraph) => {
                let _ = writeln!(text, "{paragraph}\n");
            }
            Block::List { items, numbered } => {
                for (number, item) in (1..).zip(items.iter().take(rows)) {
                    let marker = match numbered {
                        true => format!("{number}."),
                        false => "-".to_owned(),
                    };
                    let _ = writeln!(text, "{marker} {}", item.replace('\n', " "));
                }
                if items.len() > rows {
                    text.push_str("\n…\n");
                }
                rows = rows.saturating_sub(items.len());
                text.push('\n');
            }
            Block::Table(table) => {
                let columns = table.iter().map(Vec::len).max().unwrap_or_default();
                let clean = |cell: String| cell.replace('|', "\\|").replace('\n', " ");
                for (at, row) in table.iter().take(rows + 1).enumerate() {
                    let _ = writeln!(text, "| {} |", row_of(row, " | ", clean));
                    if at == 0 {
                        let _ = writeln!(text, "|{}", " --- |".repeat(columns));
                    }
                }
                if table.len() > rows + 1 {
                    text.push_str("\n…\n");
                }
                rows = rows.saturating_sub(table.len());
                text.push('\n');
            }
        }
    }
    text
}

pub(super) fn markdown(blocks: &[Block]) -> String {
    marked(blocks, usize::MAX - 1)
}

/// A table of texts as the screen reads it.
pub(crate) fn table_preview(rows: Vec<Vec<String>>) -> String {
    let rows = rows
        .into_iter()
        .map(|row| row.into_iter().map(Cell::Text).collect())
        .collect();
    preview(&[Block::Table(rows)])
}

pub(super) fn preview(blocks: &[Block]) -> String {
    marked(blocks, PREVIEW_ROWS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_table_is_cut_on_the_screen_and_whole_in_the_file() {
        let rows = (0..PREVIEW_ROWS * 2)
            .map(|row| vec![Cell::Text(format!("a|{row}"))])
            .collect();
        let blocks = [Block::Table(rows)];

        assert!(preview(&blocks).contains("…"));
        assert!(preview(&blocks).lines().count() < PREVIEW_ROWS + 10);
        assert!(markdown(&blocks).contains(&format!("a\\|{}", PREVIEW_ROWS * 2 - 1)));
    }
}
