//! Sheets: CSV, and XLSX with one tab where each part follows the one before.

use std::fmt::Write as _;

use super::{
    Block, Cell,
    office::{escaped, zipped},
};
use crate::CoreError;

/// The widest a column is made, in characters.
const WIDEST: usize = 60;

/// One cell of a CSV file. What a spreadsheet would take for a formula is written as text.
fn csv_cell(written: &str) -> String {
    let mut letters = written.chars();
    let formula = match letters.next() {
        Some('=' | '+' | '@' | '\t' | '\r') => true,
        Some('-') => !letters.next().is_some_and(|next| next.is_ascii_digit()),
        _ => false,
    };
    quoted(if formula { "'" } else { "" }, written)
}

fn quoted(before: &str, written: &str) -> String {
    let kept = written.replace(['\n', '\r'], " ");
    format!("\"{before}{}\"", kept.replace('"', "\"\""))
}

/// A line of texts.
pub(crate) fn csv_line(cells: &[&str]) -> String {
    let cells: Vec<_> = cells.iter().map(|one| csv_cell(one)).collect();
    cells.join(",") + "\n"
}

pub(super) fn csv(blocks: &[Block]) -> String {
    let mut text = String::new();
    for row in blocks.iter().flat_map(Block::rows) {
        let cells: Vec<_> = row
            .iter()
            .map(|cell| match cell {
                Cell::Text(written) => csv_cell(written),
                Cell::Number(number) => number.to_string(),
                Cell::Formula { .. } => quoted("", &cell.shown()),
            })
            .collect();
        text.push_str(&cells.join(","));
        text.push('\n');
    }
    text
}

/// The letters of a column, from 0.
fn column(mut at: usize) -> String {
    let mut letters = Vec::new();
    loop {
        // Under 26, so it is a letter.
        letters.push(char::from(b'A' + u8::try_from(at % 26).unwrap_or_default()));
        match (at / 26).checked_sub(1) {
            Some(next) => at = next,
            None => break,
        }
    }
    letters.iter().rev().collect()
}

pub(super) fn xlsx(blocks: &[Block]) -> Result<Vec<u8>, CoreError> {
    let mut rows = String::new();
    let mut widths: Vec<usize> = Vec::new();
    let mut at = 0;
    for block in blocks {
        let table = matches!(block, Block::Table(_));
        for (row, cells) in block.rows().iter().enumerate() {
            at += 1;
            // Writing to a string never fails.
            let _ = write!(rows, "<row r=\"{at}\">");
            let bold = matches!(block, Block::Heading(_)) || table && row == 0;
            let style = if bold { " s=\"1\"" } else { "" };
            for (number, cell) in cells.iter().enumerate() {
                let place = format!("{}{at}", column(number));
                match cell {
                    Cell::Number(value) => {
                        let _ = write!(rows, "<c r=\"{place}\"{style}><v>{value}</v></c>");
                    }
                    Cell::Formula { formula } => {
                        let formula = escaped(formula);
                        let _ = write!(rows, "<c r=\"{place}\"{style}><f>{formula}</f></c>");
                    }
                    Cell::Text(written) => {
                        let written = escaped(written);
                        let _ = write!(
                            rows,
                            "<c r=\"{place}\"{style} t=\"inlineStr\"><is><t xml:space=\"preserve\">\
                             {written}</t></is></c>"
                        );
                    }
                }
                // A sentence alone on its row may spill over, and widens nothing.
                if table {
                    widths.resize(widths.len().max(number + 1), 0);
                    widths[number] = widths[number].max(cell.shown().chars().count());
                }
            }
            rows.push_str("</row>");
        }
    }
    let columns: String = (1..)
        .zip(&widths)
        .map(|(number, width)| {
            let width = (width + 2).min(WIDEST);
            format!("<col min=\"{number}\" max=\"{number}\" width=\"{width}\" customWidth=\"1\"/>")
        })
        .collect();
    let columns = match columns.is_empty() {
        true => columns,
        false => format!("<cols>{columns}</cols>"),
    };
    let sheet = format!(
        "<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">\
         {columns}<sheetData>{rows}</sheetData></worksheet>"
    );
    zipped(
        "xl/workbook.xml",
        "spreadsheetml.sheet.main",
        &[
            (
                "xl/workbook.xml",
                None,
                "<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" \
                 xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">\
                 <sheets><sheet name=\"1\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>",
            ),
            (
                "xl/_rels/workbook.xml.rels",
                None,
                "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
                 <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet1.xml\"/>\
                 <Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>\
                 </Relationships>",
            ),
            (
                "xl/styles.xml",
                Some("spreadsheetml.styles"),
                "<styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">\
                 <fonts count=\"2\"><font><sz val=\"11\"/><name val=\"Calibri\"/></font>\
                 <font><b/><sz val=\"11\"/><name val=\"Calibri\"/></font></fonts>\
                 <fills count=\"2\"><fill><patternFill patternType=\"none\"/></fill>\
                 <fill><patternFill patternType=\"gray125\"/></fill></fills>\
                 <borders count=\"1\"><border/></borders>\
                 <cellStyleXfs count=\"1\"><xf/></cellStyleXfs>\
                 <cellXfs count=\"2\"><xf xfId=\"0\"/><xf xfId=\"0\" fontId=\"1\" applyFont=\"1\"/></cellXfs>\
                 </styleSheet>",
            ),
            (
                "xl/worksheets/sheet1.xml",
                Some("spreadsheetml.worksheet"),
                &sheet,
            ),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_are_named_as_a_sheet_names_them() {
        assert_eq!(
            [0, 25, 26, 51, 52, 701, 702].map(column),
            ["A", "Z", "AA", "AZ", "BA", "ZZ", "AAA"]
        );
    }

    #[test]
    fn a_text_is_never_a_formula_and_a_formula_asked_for_is() {
        let rows = vec![vec![
            Cell::Text("=1+1".to_owned()),
            Cell::Text("@a".to_owned()),
            Cell::Text("-5".to_owned()),
            Cell::Formula {
                formula: "SUM(A1:B1)".to_owned(),
            },
        ]];

        assert_eq!(
            csv(&[Block::Table(rows)]),
            "\"'=1+1\",\"'@a\",\"-5\",\"=SUM(A1:B1)\"\n"
        );
    }

    #[test]
    fn a_sheet_of_fifty_thousand_rows_is_written_whole() -> Result<(), CoreError> {
        let row = |at: u32| {
            vec![
                Cell::Number(at.into()),
                Cell::Text("Pousada São João 🌴".into()),
            ]
        };
        let blocks = [Block::Table((1..=50_000).map(row).collect())];

        assert_eq!(csv(&blocks).lines().count(), 50_000);
        assert!(xlsx(&blocks)?.len() > 100_000);
        Ok(())
    }
}
