//! The tables a bot keeps: a name, columns of a closed list of kinds, and rows. What a value may
//! be is checked by the core before it gets here.

use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension, Row, params, types::Type};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{AgentId, BotTableId, Store, StoreError};

/// Tables one bot keeps, and rows one of them holds.
pub const MOST_TABLES: u32 = 20;
pub const MOST_ROWS: u32 = 5_000;

const COLUMNS: &str = "t.id, t.agent_id, t.name, t.columns, t.changed_at,
    (SELECT count(*) FROM bot_rows r WHERE r.table_id = t.id)";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ColumnKind {
    Text,
    Number,
    /// Whole cents of its currency.
    Money,
    /// `YYYY-MM-DD`.
    Date,
    #[serde(rename = "yesno")]
    YesNo,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Column {
    pub name: String,
    pub kind: ColumnKind,
    /// Of money alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BotTable {
    pub id: BotTableId,
    pub agent_id: AgentId,
    pub name: String,
    pub columns: Vec<Column>,
    pub changed_at: i64,
    pub rows: u32,
}

/// A row: one value for each column, `null` where there is none.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BotRow {
    pub id: u32,
    pub cells: Vec<Value>,
}

/// What changes in a row: the values of some columns, by their place. Without an id it is new.
#[derive(Debug, Clone, PartialEq)]
pub struct RowChange {
    pub id: Option<u32>,
    pub cells: BTreeMap<usize, Value>,
}

impl Store {
    /// The tables of a bot, by name.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn bot_tables(&self, agent_id: AgentId) -> Result<Vec<BotTable>, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "SELECT {COLUMNS} FROM bot_tables t WHERE t.agent_id = ?1 ORDER BY t.name_key"
            );
            let tables = connection
                .prepare_cached(&sql)?
                .query_map([agent_id], table_of)?
                .collect::<Result<_, _>>()?;
            Ok(tables)
        })
        .await
    }

    /// A table and all its rows, in the order they were added.
    ///
    /// # Errors
    ///
    /// Fails when there is no such table.
    pub async fn bot_table(&self, id: BotTableId) -> Result<(BotTable, Vec<BotRow>), StoreError> {
        self.read(move |connection| {
            let table = one(connection, &id)?;
            let sql = "SELECT id, cells FROM bot_rows WHERE table_id = ?1 ORDER BY id";
            let rows = connection
                .prepare_cached(sql)?
                .query_map([&id], |row| {
                    Ok(BotRow {
                        id: row.get(0)?,
                        cells: cells_of(row, 1)?,
                    })
                })?
                .collect::<Result<_, _>>()?;
            Ok((table, rows))
        })
        .await
    }

    /// Makes a table, or changes its name and columns. A column that keeps its name and kind keeps
    /// its values.
    ///
    /// # Errors
    ///
    /// Fails when the bot keeps as many as it may, or has another of this name.
    pub async fn put_bot_table(
        &self,
        agent_id: AgentId,
        id: BotTableId,
        name: String,
        columns: Vec<Column>,
        at: i64,
    ) -> Result<BotTable, StoreError> {
        let change = move |connection: &Connection| {
            let old = one(connection, &id)
                .map(Some)
                .or_else(|error| match error {
                    StoreError::NotFound(_) => Ok(None),
                    other => Err(other),
                })?;
            if old.as_ref().is_some_and(|old| old.agent_id != agent_id) {
                return Err(StoreError::NotFound("table"));
            }
            let key = name.to_lowercase();
            let sql = "SELECT EXISTS (SELECT 1 FROM bot_tables
                WHERE agent_id = ?1 AND name_key = ?2 AND id <> ?3)";
            let taken: bool = connection
                .prepare_cached(sql)?
                .query_row(params![agent_id, key, id], |row| row.get(0))?;
            if taken {
                return Err(StoreError::Taken);
            }
            let written = serde_json::to_string(&columns).map_err(unwritable)?;
            if let Some(old) = old {
                keep_values(connection, &id, &old.columns, &columns)?;
                let sql = "UPDATE bot_tables SET name = ?2, name_key = ?3, columns = ?4,
                    changed_at = ?5 WHERE id = ?1";
                connection
                    .prepare_cached(sql)?
                    .execute(params![id, name, key, written, at])?;
            } else {
                let sql = "SELECT count(*) FROM bot_tables WHERE agent_id = ?1";
                let held: u32 = connection
                    .prepare_cached(sql)?
                    .query_row([&agent_id], |row| row.get(0))?;
                if held >= MOST_TABLES {
                    return Err(StoreError::NoRoom("tables"));
                }
                let sql =
                    "INSERT INTO bot_tables (id, agent_id, name, name_key, columns, changed_at)
                    VALUES (?1, ?2, ?3, ?4, ?5, ?6)";
                connection
                    .prepare_cached(sql)?
                    .execute(params![id, agent_id, name, key, written, at])?;
            }
            one(connection, &id)
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_bot_table(&self, id: BotTableId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            connection.execute("DELETE FROM bot_tables WHERE id = ?1", [id])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Adds and changes rows, all or none, and gives the ids they have.
    ///
    /// # Errors
    ///
    /// Fails when there is no such table or row, or the table would hold too many.
    pub async fn put_bot_rows(
        &self,
        table_id: BotTableId,
        changes: Vec<RowChange>,
        at: i64,
    ) -> Result<Vec<u32>, StoreError> {
        let change = move |connection: &Connection| {
            let table = one(connection, &table_id)?;
            let new = changes.iter().filter(|change| change.id.is_none()).count();
            if u32::try_from(new).map_or(true, |new| new.saturating_add(table.rows) > MOST_ROWS) {
                return Err(StoreError::NoRoom("rows"));
            }
            let mut ids = Vec::with_capacity(changes.len());
            for RowChange { id, cells } in changes {
                let (id, mut kept) = match id {
                    Some(id) => (id, row_of(connection, &table_id, id)?),
                    None => (next_row(connection, &table_id)?, Vec::new()),
                };
                kept.resize(table.columns.len(), Value::Null);
                for (place, value) in cells {
                    *kept.get_mut(place).ok_or(StoreError::NotFound("column"))? = value;
                }
                let sql = "INSERT INTO bot_rows (table_id, id, cells) VALUES (?1, ?2, ?3)
                    ON CONFLICT (table_id, id) DO UPDATE SET cells = excluded.cells";
                let written = serde_json::to_string(&kept).map_err(unwritable)?;
                connection
                    .prepare_cached(sql)?
                    .execute(params![table_id, id, written])?;
                ids.push(id);
            }
            touch(connection, &table_id, at)?;
            Ok(ids)
        };
        self.writer.write(change).await
    }

    /// Takes rows out, and says how many there were.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_bot_rows(
        &self,
        table_id: BotTableId,
        ids: Vec<u32>,
        at: i64,
    ) -> Result<usize, StoreError> {
        let change = move |connection: &Connection| {
            // A table that is not there is said, not taken as done.
            one(connection, &table_id)?;
            let sql = "DELETE FROM bot_rows WHERE table_id = ?1 AND id = ?2";
            let mut query = connection.prepare_cached(sql)?;
            let mut taken = 0;
            for id in ids {
                taken += query.execute(params![table_id, id])?;
            }
            touch(connection, &table_id, at)?;
            Ok(taken)
        };
        self.writer.write(change).await
    }
}

fn one(connection: &Connection, id: &BotTableId) -> Result<BotTable, StoreError> {
    let sql = format!("SELECT {COLUMNS} FROM bot_tables t WHERE t.id = ?1");
    connection
        .prepare_cached(&sql)?
        .query_row([id], table_of)
        .optional()?
        .ok_or(StoreError::NotFound("table"))
}

fn table_of(row: &Row<'_>) -> rusqlite::Result<BotTable> {
    let columns: String = row.get(3)?;
    Ok(BotTable {
        id: row.get(0)?,
        agent_id: row.get(1)?,
        name: row.get(2)?,
        columns: serde_json::from_str(&columns).map_err(|error| unreadable(3, error))?,
        changed_at: row.get(4)?,
        rows: row.get(5)?,
    })
}

fn cells_of(row: &Row<'_>, column: usize) -> rusqlite::Result<Vec<Value>> {
    let cells: String = row.get(column)?;
    serde_json::from_str(&cells).map_err(|error| unreadable(column, error))
}

fn unreadable(column: usize, error: serde_json::Error) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(column, Type::Text, error.into())
}

fn unwritable(error: serde_json::Error) -> rusqlite::Error {
    rusqlite::Error::ToSqlConversionFailure(error.into())
}

fn row_of(
    connection: &Connection,
    table_id: &BotTableId,
    id: u32,
) -> Result<Vec<Value>, StoreError> {
    let sql = "SELECT cells FROM bot_rows WHERE table_id = ?1 AND id = ?2";
    connection
        .prepare_cached(sql)?
        .query_row(params![table_id, id], |row| cells_of(row, 0))
        .optional()?
        .ok_or(StoreError::NotFound("row"))
}

fn next_row(connection: &Connection, table_id: &BotTableId) -> rusqlite::Result<u32> {
    let sql = "UPDATE bot_tables SET next_row = next_row + 1 WHERE id = ?1
        RETURNING next_row - 1";
    connection
        .prepare_cached(sql)?
        .query_row([table_id], |row| row.get(0))
}

fn touch(connection: &Connection, table_id: &BotTableId, at: i64) -> rusqlite::Result<()> {
    let sql = "UPDATE bot_tables SET changed_at = ?2 WHERE id = ?1";
    connection
        .prepare_cached(sql)?
        .execute(params![table_id, at])?;
    Ok(())
}

/// Puts the values of every row where the new columns are.
fn keep_values(
    connection: &Connection,
    table_id: &BotTableId,
    old: &[Column],
    new: &[Column],
) -> Result<(), StoreError> {
    if old == new {
        return Ok(());
    }
    let from: Vec<Option<usize>> = new
        .iter()
        .map(|column| {
            old.iter()
                .position(|before| before.name == column.name && before.kind == column.kind)
        })
        .collect();
    let sql = "SELECT id, cells FROM bot_rows WHERE table_id = ?1";
    let rows = connection
        .prepare_cached(sql)?
        .query_map([table_id], |row| {
            Ok((row.get::<_, u32>(0)?, cells_of(row, 1)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let sql = "UPDATE bot_rows SET cells = ?3 WHERE table_id = ?1 AND id = ?2";
    let mut query = connection.prepare_cached(sql)?;
    for (id, cells) in rows {
        let kept: Vec<Value> = from
            .iter()
            .map(|place| {
                place
                    .and_then(|place| cells.get(place).cloned())
                    .unwrap_or_default()
            })
            .collect();
        let written = serde_json::to_string(&kept).map_err(unwritable)?;
        query.execute(params![table_id, id, written])?;
    }
    Ok(())
}
