//! What a bot changed of the program for a person, with what to give back when it is undone.

use rusqlite::{
    Connection, OptionalExtension, params, params_from_iter,
    types::{Value as Column, ValueRef},
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{BrowserId, ConversationId, MessageId, PersonId, Store, StoreError, TurnId};

/// How long what was changed can be looked at and undone, as the changes of the things.
const KEPT_FOR: i64 = 90 * 24 * 60 * 60 * 1000;

/// A row under an answer: a change that can be undone, a place to open or examples to touch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Adjustment {
    pub id: String,
    pub setting: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub undone: bool,
}

/// All that is kept of one, which only undoing reads.
#[derive(Debug, Clone, PartialEq)]
pub struct Adjusted {
    pub shown: Adjustment,
    pub person: PersonId,
    pub conversation_id: ConversationId,
    pub message_id: MessageId,
    pub target: Option<String>,
    pub kept: Option<Value>,
    pub browser: Option<BrowserId>,
    pub at: i64,
}

/// Which answer a change is shown under.
#[derive(Debug, Clone)]
pub enum Under {
    Turn(TurnId),
    /// An answer that needed no turn.
    Message(MessageId),
}

/// A change to keep, under an answer.
#[derive(Debug, Clone)]
pub struct Adjusting {
    pub under: Under,
    pub person: PersonId,
    pub shown: Adjustment,
    pub target: Option<String>,
    pub kept: Option<Value>,
    pub browser: Option<BrowserId>,
    pub at: i64,
}

/// What a removal takes away, which is put back as it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Removable {
    Routine,
    Automation,
    Flow,
}

impl Removable {
    /// The tables that hold one, with the column that names it: its own row first.
    fn tables(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Routine => &[
                ("routines", "id"),
                ("routine_runs", "routine_id"),
                ("routine_deliveries", "routine_id"),
                ("quiet_runs", "routine_id"),
                ("routine_recipes", "routine_id"),
                ("routine_bots", "routine_id"),
            ],
            Self::Automation => &[("automations", "id"), ("automation_runs", "automation")],
            Self::Flow => &[
                ("flows", "id"),
                ("flow_steps", "flow_id"),
                ("flow_versions", "flow_id"),
            ],
        }
    }
}

/// Notices held during the quiet hours of a person, told as one when they end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    pub person: PersonId,
    pub way: String,
    pub count: u32,
}

impl Store {
    /// Keeps a change under an answer, and says which one that is.
    ///
    /// # Errors
    ///
    /// Fails when there is no such turn or answer.
    pub async fn keep_adjustment(
        &self,
        new: Adjusting,
    ) -> Result<(ConversationId, MessageId), StoreError> {
        let change = move |connection: &Connection| {
            let read = |row: &rusqlite::Row<'_>| Ok((row.get(0)?, row.get(1)?, row.get(2)?));
            let (seq, message, conversation): (i64, MessageId, ConversationId) = match &new.under {
                Under::Turn(turn) => {
                    let sql = "SELECT m.seq, m.id, m.conversation_id FROM turns t
                        JOIN messages m ON m.seq = t.answer WHERE t.id = ?1";
                    connection.query_row(sql, [turn.0], read)?
                }
                Under::Message(id) => {
                    let sql = "SELECT seq, id, conversation_id FROM messages WHERE id = ?1";
                    connection.query_row(sql, [id], read)?
                }
            };
            let sql = "DELETE FROM adjustments WHERE at < ?1 AND setting <> 'page'";
            connection.execute(sql, [new.at - KEPT_FOR])?;
            let sql = "INSERT INTO adjustments (id, person, conversation_id, message, setting,
                    target, name, before, after, kept, browser, at)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)";
            let shown = &new.shown;
            connection.execute(
                sql,
                params![
                    shown.id,
                    new.person,
                    conversation,
                    seq,
                    shown.setting,
                    new.target,
                    shown.name,
                    shown.before,
                    shown.after,
                    new.kept.map(|kept| kept.to_string()),
                    new.browser,
                    new.at
                ],
            )?;
            Ok((conversation, message))
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when there is no such change.
    pub async fn adjustment(&self, id: String) -> Result<Adjusted, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT a.setting, a.name, a.before, a.after, a.undone_at IS NOT NULL,
                    a.person, a.conversation_id, m.id, a.target, a.kept, a.browser, a.at
                FROM adjustments a JOIN messages m ON m.seq = a.message WHERE a.id = ?1";
            connection
                .query_row(sql, [&id], |row| {
                    let kept: Option<String> = row.get(9)?;
                    Ok(Adjusted {
                        shown: Adjustment {
                            id: id.clone(),
                            setting: row.get(0)?,
                            name: row.get(1)?,
                            before: row.get(2)?,
                            after: row.get(3)?,
                            undone: row.get(4)?,
                        },
                        person: row.get(5)?,
                        conversation_id: row.get(6)?,
                        message_id: row.get(7)?,
                        target: row.get(8)?,
                        kept: kept.and_then(|kept| serde_json::from_str(&kept).ok()),
                        browser: row.get(10)?,
                        at: row.get(11)?,
                    })
                })
                .optional()?
                .ok_or(StoreError::NotFound("change"))
        })
        .await
    }

    /// Takes a card that waits for its touch: of two at once, one gets it. A card whose deed
    /// failed may be touched again.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn claim_card(&self, id: String) -> Result<bool, StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE adjustments SET after = 'going'
                WHERE id = ?1 AND (after IS NULL OR after = 'failed')";
            Ok(connection.execute(sql, [id])? == 1)
        };
        self.writer.write(change).await
    }

    /// Says how a card ended.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn settle_card(&self, id: String, state: &'static str) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE adjustments SET after = ?2 WHERE id = ?1";
            connection.execute(sql, params![id, state])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn undone_adjustment(&self, id: String, at: i64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE adjustments SET undone_at = ?2 WHERE id = ?1";
            connection.execute(sql, params![id, at])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Everything a removal of this one would take away. `None` when there is no such one.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn snapshot(&self, of: Removable, id: String) -> Result<Option<Value>, StoreError> {
        self.read(move |connection| {
            let mut kept = Map::new();
            for &(table, column) in of.tables() {
                let rows = rows_of(connection, table, column, &id)?;
                if rows.is_empty() && table == of.tables()[0].0 {
                    return Ok(None);
                }
                kept.insert(table.to_owned(), rows.into());
            }
            // A flow that goes turns off the routines that ran it.
            if of == Removable::Flow {
                let rows = rows_of(connection, "routines", "flow_id", &id)?;
                kept.insert("ran".to_owned(), rows.into());
            }
            Ok(Some(kept.into()))
        })
        .await
    }

    /// Puts back what [`Store::snapshot`] kept.
    ///
    /// # Errors
    ///
    /// Fails when something it needs, such as its bot, is gone.
    pub async fn put_back(&self, of: Removable, kept: Value) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            for &(table, _) in of.tables() {
                for row in kept[table].as_array().into_iter().flatten() {
                    insert_row(connection, table, row)?;
                }
            }
            for row in kept["ran"].as_array().into_iter().flatten() {
                let sql = "UPDATE routines SET enabled = ?2, off_reason = ?3, next_at = ?4
                    WHERE id = ?1";
                let [id, enabled, reason, next] =
                    ["id", "enabled", "off_reason", "next_at"].map(|name| column_of(&row[name]));
                connection.execute(sql, params![id, enabled, reason, next])?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Notes a notice that was not sent because of the quiet hours of a person.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn hold_notice(
        &self,
        person: PersonId,
        way: &'static str,
        until: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "INSERT INTO held_notices (person, way, count, until) VALUES (?1, ?2, 1, ?3)
                ON CONFLICT (person, way) DO UPDATE SET count = count + 1, until = ?3";
            connection.execute(sql, params![person, way, until])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Has what is held for a person looked at again at this time: their quiet hours changed.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn release_held(&self, person: PersonId, at: i64) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "UPDATE held_notices SET until = ?2
                WHERE person = ?1 AND way NOT LIKE 'wait %'";
            connection.execute(sql, params![person, at])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// When the next quiet hours that hold something end.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn next_held(&self) -> Result<Option<i64>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT min(until) FROM held_notices WHERE way NOT LIKE 'wait %'";
            Ok(connection.query_row(sql, [], |row| row.get(0))?)
        })
        .await
    }

    /// What is held and whose time came.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn held_due(&self, at: i64) -> Result<Vec<Held>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT person, way, count FROM held_notices
                WHERE until <= ?1 AND way NOT LIKE 'wait %' ORDER BY person, way";
            let mut query = connection.prepare_cached(sql)?;
            let held = query.query_map([at], |row| {
                Ok(Held {
                    person: row.get(0)?,
                    way: row.get(1)?,
                    count: row.get(2)?,
                })
            })?;
            Ok(held.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// The held notices of one way of a person were told.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn told_held(&self, held: Held) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM held_notices WHERE person = ?1 AND way = ?2";
            connection.execute(sql, params![held.person, held.way])?;
            Ok(())
        };
        self.writer.write(change).await
    }
}

/// The rows of one table that name `id`, each as an object of its columns.
fn rows_of(
    connection: &Connection,
    table: &str,
    column: &str,
    id: &str,
) -> rusqlite::Result<Vec<Value>> {
    // Both names are ours, from the list above.
    let mut query = connection.prepare(&format!("SELECT * FROM {table} WHERE {column} = ?1"))?;
    let names: Vec<String> = query.column_names().map(str::to_owned).collect();
    let rows = query.query_map([id], |row| {
        let mut kept = Map::new();
        for (index, name) in names.iter().enumerate() {
            let value = match row.get_ref(index)? {
                ValueRef::Null => Value::Null,
                ValueRef::Integer(number) => number.into(),
                ValueRef::Real(number) => number.into(),
                ValueRef::Text(text) => String::from_utf8_lossy(text).into_owned().into(),
                ValueRef::Blob(bytes) => bytes.to_vec().into(),
            };
            kept.insert(name.clone(), value);
        }
        Ok(Value::Object(kept))
    })?;
    rows.collect()
}

fn column_of(value: &Value) -> Column {
    match value {
        Value::Null | Value::Object(_) => Column::Null,
        Value::Bool(flag) => Column::Integer(i64::from(*flag)),
        Value::Number(number) => match number.as_i64() {
            Some(whole) => Column::Integer(whole),
            None => number.as_f64().map_or(Column::Null, Column::Real),
        },
        Value::String(text) => Column::Text(text.clone()),
        Value::Array(bytes) => Column::Blob(
            bytes
                .iter()
                .filter_map(|byte| byte.as_u64().and_then(|byte| u8::try_from(byte).ok()))
                .collect(),
        ),
    }
}

fn insert_row(connection: &Connection, table: &str, row: &Value) -> Result<(), StoreError> {
    let Some(row) = row.as_object() else {
        return Ok(());
    };
    let names: Vec<_> = row.keys().map(String::as_str).collect();
    let places = vec!["?"; names.len()].join(", ");
    // A conversation it wrote in may have been deleted since.
    let gone = |name: &str, value: &Value| -> rusqlite::Result<bool> {
        let sql = "SELECT NOT EXISTS (SELECT 1 FROM conversations WHERE id = ?1)";
        match value.as_str() {
            Some(id) if name == "conversation_id" && table != "quiet_runs" => {
                connection.query_row(sql, [id], |row| row.get(0))
            }
            _ => Ok(false),
        }
    };
    let mut values = Vec::with_capacity(names.len());
    for (name, value) in row {
        values.push(if gone(name, value)? {
            Column::Null
        } else {
            column_of(value)
        });
    }
    let sql = format!(
        "INSERT INTO {table} ({}) VALUES ({places})",
        names.join(", ")
    );
    connection.execute(&sql, params_from_iter(values))?;
    Ok(())
}
