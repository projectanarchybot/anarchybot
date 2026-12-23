//! A tab of a sheet as it is held: its cells, what is shown of each, and what a person types
//! into one.

use jiff::{Span, civil::date};

use crate::{CoreError, making::check_formula};

/// The widest and narrowest a column is drawn, in pixels, and what each letter takes.
const NARROWEST: usize = 84;
const WIDEST: usize = 260;
const PER_LETTER: usize = 9;
/// What a cell holds, whatever the program that wrote it.
pub(super) const LONGEST_CELL: usize = 32_767;
/// The last row and column of a sheet.
pub(super) const MOST_ROWS: u32 = 200_000;
pub(super) const MOST_COLUMNS: u32 = 500;

#[derive(Debug, Clone, PartialEq, Default)]
pub(super) enum Value {
    #[default]
    Empty,
    Number(f64),
    Text(String),
    Bool(bool),
    /// What a formula could not be.
    Error(String),
}

/// What a cell holds: a value, or a formula with what was last counted of it.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct Cell {
    pub(super) value: Value,
    pub(super) formula: Option<String>,
    pub(super) style: u32,
}

/// How numbers of a style are written.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct Format {
    pub(super) date: bool,
    pub(super) percent: bool,
    pub(super) grouped: bool,
    pub(super) decimals: Option<usize>,
    pub(super) before: String,
    pub(super) after: String,
}

impl Format {
    /// Of one of the numbered formats every sheet has, or of the text of one of its own.
    pub(super) fn of(id: u32, code: Option<&str>) -> Self {
        let built = match id {
            1 => "0",
            2 => "0.00",
            3 => "#,##0",
            4 => "#,##0.00",
            9 => "0%",
            10 => "0.00%",
            14..=22 | 45..=47 => "yyyy-mm-dd",
            _ => "General",
        };
        Self::written(code.unwrap_or(built))
    }

    fn written(code: &str) -> Self {
        let mut format = Self::default();
        let section = code.split(';').next().unwrap_or_default();
        if section.eq_ignore_ascii_case("general") {
            return format;
        }
        let mut pattern = String::new();
        let mut letters = section.chars();
        while let Some(one) = letters.next() {
            let literal = match one {
                '"' => letters.by_ref().take_while(|next| *next != '"').collect(),
                '\\' => letters.next().map(String::from).unwrap_or_default(),
                // A colour or a condition. A currency is inside as `[$R$-416]`.
                '[' => {
                    let inside: String = letters.by_ref().take_while(|next| *next != ']').collect();
                    let symbol = inside.strip_prefix('$').unwrap_or_default();
                    symbol.split('-').next().unwrap_or_default().to_owned()
                }
                '_' | '*' => {
                    letters.next();
                    continue;
                }
                '#' | '0' | '?' | '.' | ',' => {
                    pattern.push(one);
                    continue;
                }
                '%' => {
                    format.percent = true;
                    continue;
                }
                'y' | 'm' | 'd' | 'h' | 's' | 'Y' | 'M' | 'D' | 'H' | 'S' => {
                    format.date = true;
                    continue;
                }
                _ => one.to_string(),
            };
            if pattern.is_empty() {
                format.before.push_str(&literal);
            } else {
                format.after.push_str(&literal);
            }
        }
        format.grouped = pattern.contains(',');
        if !pattern.is_empty() {
            let decimals = pattern.split_once('.').map_or("", |(_, after)| after);
            format.decimals = Some(decimals.chars().filter(|one| *one == '0').count());
        }
        format
    }
}

/// How the person writes numbers: with a comma for the decimals, as in Portuguese.
#[derive(Debug, Clone, Copy)]
pub(super) struct Written {
    pub(super) comma: bool,
}

impl Written {
    fn number(self, value: f64, format: &Format) -> String {
        let (value, percent) = if format.percent {
            (value * 100.0, "%")
        } else {
            (value, "")
        };
        let mut digits = match format.decimals {
            Some(decimals) => format!("{:.*}", decimals.min(10), value.abs()),
            None => {
                let all = format!("{:.10}", value.abs());
                all.trim_end_matches('0').trim_end_matches('.').to_owned()
            }
        };
        let negative = value < 0.0 && digits.bytes().any(|byte| matches!(byte, b'1'..=b'9'));
        let (whole, part) = digits.split_once('.').unwrap_or((&digits, ""));
        let mut grouped = String::new();
        for (at, digit) in whole.chars().enumerate() {
            if format.grouped && at > 0 && (whole.len() - at) % 3 == 0 {
                grouped.push(if self.comma { '.' } else { ',' });
            }
            grouped.push(digit);
        }
        if !part.is_empty() {
            grouped.push(if self.comma { ',' } else { '.' });
            grouped.push_str(part);
        }
        digits = grouped;
        let sign = if negative { "-" } else { "" };
        format!("{sign}{}{digits}{percent}{}", format.before, format.after)
    }

    /// A day counted as a sheet counts it, in the system of the file.
    fn day(self, serial: f64, from_1904: bool) -> Option<String> {
        // A sheet of 1900 counts a 29th of February that never was.
        let first = match (from_1904, serial < 61.0) {
            (true, _) => date(1904, 1, 1),
            (false, true) => date(1899, 12, 31),
            (false, false) => date(1899, 12, 30),
        };
        if !(0.0..3_000_000.0).contains(&serial) {
            return None;
        }
        #[expect(clippy::cast_possible_truncation, reason = "within the range checked")]
        let (days, minutes) = (serial as i64, (serial.fract() * 1440.0).round() as i64);
        let day = first.checked_add(Span::new().try_days(days).ok()?).ok()?;
        let (year, month, of) = (day.year(), day.month(), day.day());
        let written = if self.comma {
            format!("{of:02}/{month:02}/{year}")
        } else {
            format!("{year}-{month:02}-{of:02}")
        };
        Some(match minutes {
            0 => written,
            _ => format!("{written} {:02}:{:02}", minutes / 60 % 24, minutes % 60),
        })
    }

    pub(super) fn shown(self, value: &Value, format: &Format, from_1904: bool) -> String {
        match value {
            Value::Empty => String::new(),
            Value::Number(number) => format
                .date
                .then(|| self.day(*number, from_1904))
                .flatten()
                .unwrap_or_else(|| self.number(*number, format)),
            Value::Text(text) | Value::Error(text) => text.clone(),
            Value::Bool(truth) => if *truth { "TRUE" } else { "FALSE" }.to_owned(),
        }
    }

    /// What is in the box above the sheet: the formula, or the value as it would be typed.
    pub(super) fn typed_back(self, cell: &Cell, format: &Format, from_1904: bool) -> String {
        match (&cell.formula, &cell.value) {
            (Some(formula), _) => format!("={formula}"),
            (None, Value::Number(number)) if !format.date => {
                let plain = number.to_string();
                if self.comma {
                    plain.replace('.', ",")
                } else {
                    plain
                }
            }
            (None, value) => self.shown(value, format, from_1904),
        }
    }

    /// The number a person wrote, with the marks of their language.
    fn read_number(self, text: &str) -> Option<f64> {
        let (decimal, thousands) = if self.comma { (',', '.') } else { ('.', ',') };
        let (sign, digits) = match text.strip_prefix('-') {
            Some(rest) => (-1.0, rest),
            None => (1.0, text),
        };
        // What begins with zero is a code, not a count.
        if digits.len() > 1 && digits.starts_with('0') && !digits[1..].starts_with(decimal) {
            return None;
        }
        let (whole, part) = match digits.split_once(decimal) {
            Some((whole, part)) => (whole, Some(part)),
            None => (digits, None),
        };
        let all = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
        let mut groups = whole.split(thousands);
        let first = groups.next().filter(|first| all(first))?;
        let mut plain = first.to_owned();
        for group in groups {
            if first.len() > 3 || group.len() != 3 || !all(group) {
                return None;
            }
            plain.push_str(group);
        }
        if let Some(part) = part {
            if !all(part) {
                return None;
            }
            plain.push('.');
            plain.push_str(part);
        }
        plain.parse::<f64>().ok().map(|number| sign * number)
    }

    /// The content of a cell from what was typed. A formula is only one that calculates.
    pub(super) fn typed(self, text: &str, style: u32) -> Result<Cell, CoreError> {
        if text.chars().count() > LONGEST_CELL {
            return Err(CoreError::Invalid("it is too long for one cell"));
        }
        let trimmed = text.trim();
        let mut cell = Cell {
            style,
            ..Cell::default()
        };
        if let Some(formula) = trimmed.strip_prefix('=') {
            check_formula(formula)?;
            cell.formula = Some(formula.to_owned());
        } else if let Some(number) = self.read_number(trimmed) {
            cell.value = Value::Number(number);
        } else if !text.is_empty() {
            cell.value = Value::Text(text.to_owned());
        }
        Ok(cell)
    }
}

/// The letters of a column, from 0.
pub(crate) fn column_name(mut at: u32) -> String {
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

/// The row and column, from 0, of an address like `B3`.
pub(super) fn address(text: &str) -> Option<(u32, u32)> {
    let text = text.replace('$', "");
    let digits = text.find(|one: char| one.is_ascii_digit())?;
    let (letters, row) = text.split_at(digits);
    if letters.is_empty() || letters.len() > 3 {
        return None;
    }
    let mut column: u32 = 0;
    for one in letters.chars() {
        if !one.is_ascii_alphabetic() {
            return None;
        }
        column = column * 26 + (u32::from(one.to_ascii_uppercase()) - u32::from('A') + 1);
    }
    let row: u32 = row.parse().ok()?;
    ((1..=MOST_ROWS).contains(&row) && column <= MOST_COLUMNS).then(|| (row - 1, column - 1))
}

pub(super) fn name_of(row: u32, column: u32) -> String {
    format!("{}{}", column_name(column), row + 1)
}

/// Cells joined into one, by their corners.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Merge {
    pub row: u32,
    pub column: u32,
    pub rows: u32,
    pub columns: u32,
}

impl Merge {
    /// Whether a cell is under it, other than its first.
    pub(super) fn covers(&self, row: u32, column: u32) -> bool {
        (self.row..self.row + self.rows).contains(&row)
            && (self.column..self.column + self.columns).contains(&column)
            && (row, column) != (self.row, self.column)
    }
}

/// One tab.
#[derive(Debug, Clone, Default)]
pub(super) struct Grid {
    pub(super) rows: Vec<Vec<Cell>>,
    /// In the letters the file says, or nothing.
    pub(super) widths: Vec<Option<f64>>,
    pub(super) merges: Vec<Merge>,
}

impl Grid {
    pub(super) fn cell(&self, row: u32, column: u32) -> Option<&Cell> {
        self.rows.get(row as usize)?.get(column as usize)
    }

    pub(super) fn set(&mut self, row: u32, column: u32, cell: Cell) {
        let (row, column) = (row as usize, column as usize);
        if self.rows.len() <= row {
            self.rows.resize_with(row + 1, Vec::new);
        }
        let cells = &mut self.rows[row];
        if cells.len() <= column {
            cells.resize_with(column + 1, Cell::default);
        }
        cells[column] = cell;
    }

    pub(super) fn columns(&self) -> u32 {
        let longest = self.rows.iter().map(Vec::len).max().unwrap_or_default();
        u32::try_from(longest.max(1)).unwrap_or(MOST_COLUMNS)
    }

    /// How wide each column is drawn, by what the file says or by its first rows.
    pub(super) fn pixels(&self) -> Vec<usize> {
        (0..self.columns() as usize)
            .map(|column| {
                if let Some(Some(letters)) = self.widths.get(column) {
                    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let pixels = (letters.clamp(0.0, 100.0) * PER_LETTER as f64) as usize;
                    return pixels.clamp(NARROWEST, WIDEST);
                }
                let longest = self.rows.iter().take(200).filter_map(|row| row.get(column));
                let longest = longest
                    .map(|cell| match &cell.value {
                        Value::Text(text) => text.chars().count(),
                        _ => 8,
                    })
                    .max()
                    .unwrap_or_default();
                (longest * PER_LETTER + 20).clamp(NARROWEST, WIDEST)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Result;

    use super::*;

    const COMMA: Written = Written { comma: true };

    #[test]
    fn numbers_are_read_and_written_as_the_person_writes_them() -> Result<()> {
        for (typed, number) in [("1.120", 1120.0), ("9,1", 9.1), ("-3", -3.0), ("0,5", 0.5)] {
            assert_eq!(
                COMMA.typed(typed, 0)?.value,
                Value::Number(number),
                "{typed}"
            );
        }
        for text in ["007", "1.5", "200 m", "1,2,3"] {
            assert_eq!(
                COMMA.typed(text, 0)?.value,
                Value::Text(text.into()),
                "{text}"
            );
        }
        let thousands = Format::of(3, None);
        assert_eq!(
            COMMA.shown(&Value::Number(1120.0), &thousands, false),
            "1.120"
        );
        let one = Format::of(0, Some("0.0"));
        assert_eq!(COMMA.shown(&Value::Number(8.0), &one, false), "8,0");
        let metres = Format::of(200, Some("0\" m\""));
        assert_eq!(COMMA.shown(&Value::Number(50.0), &metres, false), "50 m");
        Ok(())
    }

    #[test]
    fn a_day_is_told_in_the_system_of_its_file() {
        let day = Format::of(14, None);
        let shown = |serial, from_1904| COMMA.shown(&Value::Number(serial), &day, from_1904);
        assert_eq!(shown(46_380.0, false), "24/12/2026");
        assert_eq!(shown(44_918.0, true), "24/12/2026");
        assert_eq!(shown(1.0, false), "01/01/1900");
        assert_eq!(shown(46_380.5, false), "24/12/2026 12:00");
    }

    #[test]
    fn an_address_is_read_both_ways() {
        for (text, at) in [("A1", (0, 0)), ("$B$3", (2, 1)), ("AA10", (9, 26))] {
            assert_eq!(address(text), Some(at), "{text}");
        }
        assert_eq!(address("A0"), None);
        assert_eq!(address("1A"), None);
        assert_eq!(name_of(9, 26), "AA10");
    }
}
