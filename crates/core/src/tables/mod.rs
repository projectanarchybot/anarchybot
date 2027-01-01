//! The tables a bot keeps: what their columns and values may be, and how they are taken away as a
//! file of values.

pub(crate) mod tools;

use anarchy_store::{
    AgentId, BotRow, BotTable, BotTableId, Column, ColumnKind, Language, RowChange,
};
use jiff::civil::Date;
use serde_json::Value;

use crate::{
    Core, CoreError, Event,
    making::csv_line,
    now,
    number::{read_amount, read_number},
};

const LONGEST_TABLE_NAME: usize = 60;
const LONGEST_COLUMN_NAME: usize = 40;
const MOST_COLUMNS: usize = 20;
const LONGEST_TEXT: usize = 1_000;
/// Rows written or taken out at once.
const MOST_AT_ONCE: usize = 500;
/// Money beyond this many cents is not kept.
const MOST_CENTS: f64 = 1e15;

const BAD_VALUE: CoreError = CoreError::Invalid(
    "a value does not fit its column: numbers as numbers, money like 12.50, dates as \
     YYYY-MM-DD, yes or no",
);

impl Core {
    /// The tables of a bot, by name.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn tables(&self, agent_id: AgentId) -> Result<Vec<BotTable>, CoreError> {
        Ok(self.inner.store.bot_tables(agent_id).await?)
    }

    /// # Errors
    ///
    /// Fails when there is no such table.
    pub async fn table(&self, id: BotTableId) -> Result<(BotTable, Vec<BotRow>), CoreError> {
        Ok(self.inner.store.bot_table(id).await?)
    }

    /// Makes a table, or changes its name and columns.
    ///
    /// # Errors
    ///
    /// Fails when a name cannot be used, or the bot keeps as many as it may.
    pub async fn put_table(
        &self,
        agent_id: AgentId,
        id: BotTableId,
        name: &str,
        columns: Vec<Column>,
    ) -> Result<(), CoreError> {
        let name = named(name, LONGEST_TABLE_NAME)?;
        let columns = usable(columns)?;
        let store = &self.inner.store;
        store
            .put_bot_table(agent_id, id, name, columns, now())
            .await?;
        self.inner.tell(Event::Tables);
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_table(&self, id: BotTableId) -> Result<(), CoreError> {
        self.inner.store.remove_bot_table(id).await?;
        self.inner.tell(Event::Tables);
        Ok(())
    }

    /// Adds and changes rows, all or none.
    ///
    /// # Errors
    ///
    /// Fails when a value does not fit its column, or there is no such table or row.
    pub async fn put_rows(
        &self,
        table_id: BotTableId,
        mut changes: Vec<RowChange>,
    ) -> Result<(), CoreError> {
        if changes.len() > MOST_AT_ONCE {
            return Err(CoreError::Invalid("there are too many rows at once"));
        }
        let store = &self.inner.store;
        let (table, _) = store.bot_table(table_id.clone()).await?;
        let owner = store.maker_of(table.agent_id.clone()).await?;
        let language = self.inner.language_of(owner).await?;
        for change in &mut changes {
            for (place, value) in &mut change.cells {
                let column = table.columns.get(*place).ok_or(BAD_VALUE)?;
                *value = value_of(column.kind, value.take(), language)?;
            }
        }
        let changed: Vec<u32> = changes.iter().filter_map(|change| change.id).collect();
        store.put_bot_rows(table_id.clone(), changes, now()).await?;
        self.inner.tell(Event::Tables);
        for id in changed {
            let row = format!("{table_id}#{id}");
            self.inner.changed_for_waiting(row).await;
        }
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_rows(&self, table_id: BotTableId, ids: Vec<u32>) -> Result<(), CoreError> {
        if ids.len() > MOST_AT_ONCE {
            return Err(CoreError::Invalid("there are too many rows at once"));
        }
        let store = &self.inner.store;
        store.remove_bot_rows(table_id, ids, now()).await?;
        self.inner.tell(Event::Tables);
        Ok(())
    }

    /// The name of the file and what a sheet of numbers opens of it, in the language of who takes
    /// it. What would be read as a formula is kept from being one.
    ///
    /// # Errors
    ///
    /// Fails when there is no such table.
    pub async fn table_csv(
        &self,
        id: BotTableId,
        language: Language,
    ) -> Result<(String, String), CoreError> {
        let (table, rows) = self.inner.store.bot_table(id).await?;
        let name = format!("{}.csv", file_stem(&table.name));
        Ok((name, csv_of(&table.columns, &rows, language)))
    }
}

/// A name of one line, of which some letters are.
fn named(name: &str, longest: usize) -> Result<String, CoreError> {
    let name = name.trim();
    let fits = (1..=longest).contains(&name.chars().count()) && !name.contains(char::is_control);
    if fits {
        Ok(name.to_owned())
    } else {
        Err(CoreError::Invalid("a name is empty or too long"))
    }
}

/// The columns, with their names trimmed: at least one, none twice, money with its currency.
fn usable(mut columns: Vec<Column>) -> Result<Vec<Column>, CoreError> {
    if !(1..=MOST_COLUMNS).contains(&columns.len()) {
        return Err(CoreError::Invalid("a table has from 1 to 20 columns"));
    }
    for column in &mut columns {
        column.name = named(&column.name, LONGEST_COLUMN_NAME)?;
        let is_code =
            |code: &String| code.len() == 3 && code.bytes().all(|b| b.is_ascii_uppercase());
        match (column.kind, &column.currency) {
            (ColumnKind::Money, Some(code)) if is_code(code) => {}
            (ColumnKind::Money, _) => {
                return Err(CoreError::Invalid(
                    "money needs its currency, like BRL or USD",
                ));
            }
            _ => column.currency = None,
        }
    }
    let mut names: Vec<_> = columns.iter().map(|one| one.name.to_lowercase()).collect();
    names.sort_unstable();
    names.dedup();
    if names.len() < columns.len() {
        return Err(CoreError::Invalid("two columns have the same name"));
    }
    Ok(columns)
}

/// A value as it is kept, from what a person or a bot wrote. Nothing written is no value.
fn value_of(kind: ColumnKind, given: Value, language: Language) -> Result<Value, CoreError> {
    let written = match &given {
        Value::Null => return Ok(Value::Null),
        Value::String(text) if text.trim().is_empty() => return Ok(Value::Null),
        Value::String(text) => text.trim(),
        _ => "",
    };
    let number = || {
        let read = || match kind {
            ColumnKind::Money => read_amount(written),
            _ => read_number(written, language),
        };
        given.as_f64().or_else(read).ok_or(BAD_VALUE)
    };
    Ok(match kind {
        ColumnKind::Text => {
            let text = match &given {
                Value::String(text) => text.trim_end().to_owned(),
                Value::Number(number) => number.to_string(),
                _ => return Err(BAD_VALUE),
            };
            let odd = |c: char| c.is_control() && c != '\n' && c != '\t';
            if text.chars().count() > LONGEST_TEXT || text.contains(odd) {
                return Err(BAD_VALUE);
            }
            Value::String(text)
        }
        ColumnKind::Number => Value::from(number()?),
        ColumnKind::Money => {
            let cents = (number()? * 100.0).round();
            if cents.abs() > MOST_CENTS {
                return Err(BAD_VALUE);
            }
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a whole number within the limit above"
            )]
            let cents = cents as i64;
            Value::from(cents)
        }
        ColumnKind::Date => {
            let date: Date = written.parse().map_err(|_| BAD_VALUE)?;
            Value::String(date.to_string())
        }
        ColumnKind::YesNo => match (&given, written.to_lowercase().as_str()) {
            (Value::Bool(yes), _) => Value::Bool(*yes),
            (_, "yes" | "true" | "sim") => Value::Bool(true),
            (_, "no" | "false" | "não" | "nao") => Value::Bool(false),
            _ => return Err(BAD_VALUE),
        },
    })
}

/// A value as it is read: money with its cents, yes or no in words.
pub(crate) fn shown(column: &Column, value: &Value, language: Language) -> String {
    match (column.kind, value) {
        (_, Value::Null) => String::new(),
        (_, Value::String(text)) => text.clone(),
        (ColumnKind::Money, value) => value.as_i64().map_or_else(String::new, |cents| {
            let sign = if cents < 0 { "-" } else { "" };
            let cents = cents.unsigned_abs();
            format!("{sign}{}.{:02}", cents / 100, cents % 100)
        }),
        (ColumnKind::YesNo, Value::Bool(yes)) => match (language, yes) {
            (Language::Pt, true) => "sim".to_owned(),
            (Language::Pt, false) => "não".to_owned(),
            (Language::Es, true) => "sí".to_owned(),
            (_, true) => "yes".to_owned(),
            (_, false) => "no".to_owned(),
        },
        (_, value) => value.to_string(),
    }
}

/// The name of a column as the head of the file says it.
fn headed(column: &Column) -> String {
    match &column.currency {
        Some(currency) => format!("{} ({currency})", column.name),
        None => column.name.clone(),
    }
}

fn csv_of(columns: &[Column], rows: &[BotRow], language: Language) -> String {
    let head: Vec<_> = columns.iter().map(headed).collect();
    let head: Vec<_> = head.iter().map(String::as_str).collect();
    // The mark by which a sheet of numbers reads the letters as they are.
    let mut file = String::from('\u{feff}');
    file.push_str(&csv_line(&head));
    for row in rows {
        let cells: Vec<_> = columns
            .iter()
            .zip(&row.cells)
            .map(|(column, value)| shown(column, value, language))
            .collect();
        let cells: Vec<_> = cells.iter().map(String::as_str).collect();
        file.push_str(&csv_line(&cells));
    }
    file
}

/// A name a file can have on every system.
fn file_stem(name: &str) -> String {
    let stem: String = name
        .chars()
        .map(|c| if "\\/:*?\"<>|".contains(c) { ' ' } else { c })
        .collect();
    let stem = stem.trim().trim_matches('.').trim();
    if stem.is_empty() {
        "table".to_owned()
    } else {
        stem.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Result;
    use serde_json::json;

    use super::*;

    fn column(name: &str, kind: ColumnKind, currency: Option<&str>) -> Column {
        Column {
            name: name.to_owned(),
            kind,
            currency: currency.map(str::to_owned),
        }
    }

    #[test]
    fn values_are_kept_by_their_kind_or_refused() -> Result<()> {
        assert_eq!(
            value_of(ColumnKind::Money, json!("12,5"), Language::Pt)?,
            json!(1_250)
        );
        assert_eq!(
            value_of(ColumnKind::Money, json!(-0.07), Language::Pt)?,
            json!(-7)
        );
        assert_eq!(
            value_of(ColumnKind::Number, json!(" 3.5 "), Language::Pt)?,
            json!(3.5)
        );
        assert_eq!(
            value_of(ColumnKind::Date, json!("2026-12-23"), Language::Pt)?,
            json!("2026-12-23")
        );
        assert_eq!(
            value_of(ColumnKind::YesNo, json!("Não"), Language::Pt)?,
            json!(false)
        );
        assert_eq!(
            value_of(ColumnKind::Text, json!(""), Language::Pt)?,
            Value::Null
        );

        for (kind, wrong) in [
            (ColumnKind::Number, json!("twelve")),
            (ColumnKind::Money, json!(1e20)),
            (ColumnKind::Date, json!("2026-02-30")),
            (ColumnKind::YesNo, json!("maybe")),
            (ColumnKind::Text, json!(["a"])),
        ] {
            assert!(
                value_of(kind, wrong.clone(), Language::Pt).is_err(),
                "{wrong}"
            );
        }
        Ok(())
    }

    #[test]
    fn a_file_of_values_holds_no_formula_and_reads_any_letters() {
        let columns = [
            column("=Nome", ColumnKind::Text, None),
            column("Valor", ColumnKind::Money, Some("BRL")),
            column("Pago", ColumnKind::YesNo, None),
        ];
        let rows = [BotRow {
            id: 1,
            cells: vec![
                json!("=HYPERLINK(\"x\")\nção 漢字 🌱"),
                json!(-1_205),
                json!(true),
            ],
        }];

        let file = csv_of(&columns, &rows, Language::Pt);

        assert_eq!(
            file,
            "\u{feff}\"'=Nome\",\"Valor (BRL)\",\"Pago\"\n\
             \"'=HYPERLINK(\"\"x\"\") ção 漢字 🌱\",\"-12.05\",\"sim\"\n"
        );
    }

    #[test]
    fn columns_are_named_once_and_money_says_its_currency() {
        let twice = vec![
            column("Item", ColumnKind::Text, None),
            column(" item", ColumnKind::Number, None),
        ];
        assert!(usable(twice).is_err());
        assert!(usable(vec![column("Valor", ColumnKind::Money, None)]).is_err());
        assert!(usable(Vec::new()).is_err());
    }
}
