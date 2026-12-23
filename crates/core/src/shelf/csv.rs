//! A CSV file as a tab: one field is written again and the rest of the text stays as it was.

use std::ops::Range;

use super::{
    grid::{Cell, Grid, MOST_COLUMNS, MOST_ROWS, Value, Written},
    unreadable,
};
use crate::CoreError;

/// Where each field of each line is in the text, quotes included.
type Fields = Vec<Vec<Range<usize>>>;

#[derive(Debug)]
pub(super) struct Table {
    text: String,
    delimiter: char,
    fields: Fields,
    /// It was not written in UTF-8: saving it over would change its letters.
    pub(super) foreign: bool,
}

/// The mark most lines are divided by, outside quotes, in the first of them.
fn delimiter_of(text: &str) -> char {
    let mut quoted = false;
    let mut counts = [(';', 0), (',', 0), ('\t', 0)];
    for one in text.chars() {
        if one == '"' {
            quoted = !quoted;
        } else if !quoted {
            if one == '\n' {
                break;
            }
            for (mark, count) in &mut counts {
                *count += usize::from(one == *mark);
            }
        }
    }
    let found = counts.iter().rev().max_by_key(|(_, count)| *count);
    found
        .filter(|(_, count)| *count > 0)
        .map_or(',', |(mark, _)| *mark)
}

fn fields(text: &str, delimiter: char) -> Result<Fields, CoreError> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let (mut start, mut quoted) = (0, false);
    for (at, one) in text.char_indices() {
        if one == '"' {
            // A quote opens a field only at its beginning; two inside stand for one.
            quoted = if quoted {
                false
            } else {
                at == start || text[..at].ends_with('"')
            };
        } else if !quoted && (one == delimiter || one == '\n') {
            let end = if one == '\n' && text[start..at].ends_with('\r') {
                at - 1
            } else {
                at
            };
            row.push(start..end);
            start = at + 1;
            if one == '\n' {
                rows.push(std::mem::take(&mut row));
            }
            if rows.len() > MOST_ROWS as usize || row.len() > MOST_COLUMNS as usize {
                return Err(CoreError::TooBig);
            }
        }
    }
    if start < text.len() || !row.is_empty() {
        row.push(start..text.len());
        rows.push(row);
    }
    Ok(rows)
}

fn unquoted(field: &str) -> String {
    match field
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
    {
        Some(inside) => inside.replace("\"\"", "\""),
        None => field.to_owned(),
    }
}

impl Table {
    pub(super) fn open(bytes: Vec<u8>) -> Result<Self, CoreError> {
        let (text, foreign) = match String::from_utf8(bytes) {
            Ok(text) => (text, false),
            // Sheets of Windows in Portuguese are written one byte to a letter.
            Err(error) => {
                let latin = error.as_bytes().iter().map(|byte| char::from(*byte));
                (latin.collect(), true)
            }
        };
        if text.contains('\0') {
            return Err(unreadable());
        }
        let delimiter = delimiter_of(&text);
        let fields = fields(&text, delimiter)?;
        Ok(Self {
            text,
            delimiter,
            fields,
            foreign,
        })
    }

    pub(super) fn grid(&self, written: Written) -> Grid {
        let mut grid = Grid::default();
        for (row, fields) in (0..).zip(&self.fields) {
            grid.rows.push(Vec::with_capacity(fields.len()));
            for (column, field) in (0..).zip(fields) {
                let text = self.text[field.clone()].trim_start_matches('\u{feff}');
                let text = unquoted(text);
                // A formula is counted; anything else is shown as it is written.
                let cell = match text.strip_prefix('=') {
                    Some(formula) => Cell {
                        formula: Some(formula.to_owned()),
                        ..Cell::default()
                    },
                    None => Cell {
                        value: match written.typed(&text, 0) {
                            Ok(Cell {
                                value: Value::Number(number),
                                ..
                            }) => Value::Number(number),
                            _ if text.is_empty() => Value::Empty,
                            _ => Value::Text(text),
                        },
                        ..Cell::default()
                    },
                };
                grid.set(row, column, cell);
            }
        }
        grid
    }

    /// The text of the field, as it is in the file.
    pub(super) fn raw(&self, (row, column): (u32, u32)) -> &str {
        let field = self
            .fields
            .get(row as usize)
            .and_then(|fields| fields.get(column as usize));
        field.map_or("", |field| &self.text[field.clone()])
    }

    /// A field as it is written to hold `value`.
    pub(super) fn field(&self, value: &str) -> String {
        let bare = !value.contains([self.delimiter, '"', '\n', '\r']);
        if bare {
            value.to_owned()
        } else {
            format!("\"{}\"", value.replace('"', "\"\""))
        }
    }

    /// The file with the field written as `raw`, adding the lines and fields missing before it.
    pub(super) fn patched(&self, (row, column): (u32, u32), raw: &str) -> Vec<u8> {
        let (row, column) = (row as usize, column as usize);
        let mut text = self.text.clone();
        let delimiter = self.delimiter.to_string();
        match self.fields.get(row) {
            Some(fields) => match fields.get(column) {
                Some(field) => text.replace_range(field.clone(), raw),
                None => {
                    let end = fields.last().map_or(0, |field| field.end);
                    let gap = delimiter.repeat(column + 1 - fields.len());
                    text.insert_str(end, &format!("{gap}{raw}"));
                }
            },
            None => {
                let line = if text.contains("\r\n") { "\r\n" } else { "\n" };
                if !text.is_empty() && !text.ends_with('\n') {
                    text.push_str(line);
                }
                text.push_str(&line.repeat(row - self.fields.len()));
                text.push_str(&delimiter.repeat(column));
                text.push_str(raw);
                text.push_str(line);
            }
        }
        text.into_bytes()
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Result;

    use super::*;

    #[test]
    fn one_field_changes_and_the_rest_stays() -> Result<()> {
        let text = "Pousada;Preço\r\n\"Casa; do Mar\";1.120\r\n";
        let table = Table::open(text.into())?;
        assert_eq!(table.raw((1, 0)), "\"Casa; do Mar\"");

        let patched = table.patched((1, 1), &table.field("980"));
        assert_eq!(
            String::from_utf8(patched)?,
            "Pousada;Preço\r\n\"Casa; do Mar\";980\r\n"
        );
        let added = table.patched((3, 1), &table.field("a;b"));
        assert_eq!(String::from_utf8(added)?, format!("{text}\r\n;\"a;b\"\r\n"));
        Ok(())
    }

    #[test]
    fn a_file_of_another_encoding_is_read_and_marked() -> Result<()> {
        let table = Table::open(b"Pre\xe7o,1\n".to_vec())?;
        assert!(table.foreign);
        assert_eq!(table.raw((0, 0)), "Preço");
        Ok(())
    }
}
