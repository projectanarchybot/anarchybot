//! Puts an entry of the bin back: what was deleted is written again, then what was changed is
//! undone where nothing changed it since. What it pointed to and is gone is said.

use std::collections::BTreeSet;

use rusqlite::{Connection, ErrorCode, OptionalExtension, params};

use super::{BinMissing, BroughtBack, Found, find, id_of};
use crate::{
    BinId, BinKind, ConversationId, PersonId, RoutineId, StoreError,
    briefing::{self, Told, Whose},
    conversations::is_removed,
    sharing::free,
};

/// One row of a removal.
struct Row {
    table: String,
    deleted: bool,
    key: String,
    old: String,
    new: Option<String>,
}

type Missing = BTreeSet<BinMissing>;

pub(super) fn restore(
    connection: &Connection,
    person: &PersonId,
    found: Found,
) -> Result<BroughtBack, StoreError> {
    let mut missing = Missing::new();
    // Put back some other way since: there is nothing to do but to let the entry go.
    if there(connection, &found)? {
        connection
            .prepare_cached("DELETE FROM bin WHERE id = ?1")?
            .execute([&found.id])?;
        return Ok(BroughtBack {
            kind: found.kind,
            subject: found.subject,
            missing: Vec::new(),
            conversation_id: None,
            routines: Vec::new(),
        });
    }
    let conversation = match found.kind {
        BinKind::File => Some(with_its_conversation(
            connection,
            person,
            &found,
            &mut missing,
        )?),
        BinKind::Conversation => Some(id_of(&found.subject)?),
        _ => None,
    };
    let rows = rows(connection, &found.id)?;
    write_again(connection, &rows, &mut missing)?;
    for row in rows.iter().rev() {
        if let Some(new) = &row.new {
            undo(connection, row, new, &mut missing)?;
        }
    }
    let routines = settle(connection, &found, &rows, &mut missing)?;
    if !there(connection, &found)? {
        return Err(StoreError::Taken);
    }
    if found.keyed {
        missing.insert(BinMissing::Link);
    }
    connection
        .prepare_cached("DELETE FROM bin WHERE id = ?1")?
        .execute([&found.id])?;
    Ok(BroughtBack {
        kind: found.kind,
        subject: found.subject,
        missing: missing.into_iter().collect(),
        conversation_id: conversation,
        routines,
    })
}

/// The conversation of a removed file, brought back first when it is in the bin too.
fn with_its_conversation(
    connection: &Connection,
    person: &PersonId,
    found: &Found,
    missing: &mut Missing,
) -> Result<ConversationId, StoreError> {
    let sql = "SELECT conversation_id FROM bin_files WHERE entry = ?1";
    let conversation: ConversationId = connection
        .prepare_cached(sql)?
        .query_row([&found.id], |row| row.get(0))?;
    if is_removed(connection, &conversation)? {
        let entry = find(connection, person, conversation.as_str())?;
        let entry = entry.ok_or_else(|| {
            StoreError::Refused("the conversation of this file is gone".to_owned())
        })?;
        missing.extend(restore(connection, person, entry)?.missing);
    }
    Ok(conversation)
}

fn rows(connection: &Connection, entry: &BinId) -> rusqlite::Result<Vec<Row>> {
    let sql = "SELECT tbl, op = 'deleted', key, old, new FROM bin_rows
        WHERE entry = ?1 ORDER BY seq";
    connection
        .prepare_cached(sql)?
        .query_map([entry], |row| {
            Ok(Row {
                table: row.get(0)?,
                deleted: row.get(1)?,
                key: row.get(2)?,
                old: row.get(3)?,
                new: row.get(4)?,
            })
        })?
        .collect()
}

/// Writes the deleted rows again. A row that another one of them has to come before waits for
/// the next pass, and one that still cannot come points nowhere where it may.
fn write_again(
    connection: &Connection,
    rows: &[Row],
    missing: &mut Missing,
) -> Result<(), StoreError> {
    let mut waiting: Vec<(&str, String)> = rows
        .iter()
        .filter(|row| row.deleted)
        .map(|row| (row.table.as_str(), row.old.clone()))
        .collect();
    waiting = passes(connection, waiting)?;
    for (table, row) in &mut waiting {
        *row = without_the_gone(connection, table, row, missing)?;
    }
    passes(connection, waiting)?;
    Ok(())
}

/// Returns what could not be written.
fn passes<'a>(
    connection: &Connection,
    mut waiting: Vec<(&'a str, String)>,
) -> Result<Vec<(&'a str, String)>, StoreError> {
    loop {
        let before = waiting.len();
        let mut left = Vec::new();
        for (table, row) in waiting {
            if !insert(connection, table, &row)? {
                left.push((table, row));
            }
        }
        waiting = left;
        if waiting.is_empty() || waiting.len() == before {
            return Ok(waiting);
        }
    }
}

/// Writes one row, with the columns the table still has. Says whether it could.
fn insert(connection: &Connection, table: &str, row: &str) -> Result<bool, StoreError> {
    let columns = columns(connection, table)?;
    if columns.is_empty() {
        return Ok(true);
    }
    if tried(connection, table, &columns, row)? {
        return Ok(true);
    }
    // Its number in the order may have been taken since: it gets a new one.
    let Some(number) = number(connection, table)? else {
        return Ok(false);
    };
    let sql = format!(
        "SELECT EXISTS (SELECT 1 FROM \"{table}\" WHERE \"{number}\" = json_extract(?1, '$.{number}'))"
    );
    if !connection.query_row(&sql, [row], |row| row.get::<_, bool>(0))? {
        return Ok(false);
    }
    let rest: Vec<String> = columns.into_iter().filter(|one| *one != number).collect();
    tried(connection, table, &rest, row)
}

fn tried(
    connection: &Connection,
    table: &str,
    columns: &[String],
    row: &str,
) -> Result<bool, StoreError> {
    // A column kept out of the bin is left to the table.
    let sql = "SELECT key FROM json_each(?1)";
    let kept = connection
        .prepare_cached(sql)?
        .query_map([row], |row| row.get(0))?
        .collect::<rusqlite::Result<BTreeSet<String>>>()?;
    let columns: Vec<&String> = columns.iter().filter(|one| kept.contains(*one)).collect();
    let names: Vec<String> = columns.iter().map(|one| format!("\"{one}\"")).collect();
    let values: Vec<String> = columns
        .iter()
        .map(|one| format!("json_extract(?1, '$.{one}')"))
        .collect();
    let sql = format!(
        "INSERT INTO \"{table}\" ({}) SELECT {}",
        names.join(", "),
        values.join(", ")
    );
    allowed(connection.prepare_cached(&sql)?.execute([row]))
}

/// Says whether a write was taken, or refused by a rule of the database.
fn allowed(written: rusqlite::Result<usize>) -> Result<bool, StoreError> {
    match written {
        Ok(_) => Ok(true),
        Err(error) if error.sqlite_error_code() == Some(ErrorCode::ConstraintViolation) => {
            Ok(false)
        }
        Err(error) => Err(error.into()),
    }
}

fn columns(connection: &Connection, table: &str) -> rusqlite::Result<Vec<String>> {
    connection
        .prepare_cached("SELECT name FROM pragma_table_info(?1)")?
        .query_map([table], |row| row.get(0))?
        .collect()
}

/// The column that numbers the rows of a table, when there is one.
fn number(connection: &Connection, table: &str) -> rusqlite::Result<Option<String>> {
    let sql = "SELECT max(name) FROM pragma_table_info(?1) WHERE pk > 0
        HAVING count(*) = 1 AND max(upper(type)) = 'INTEGER'";
    connection
        .prepare_cached(sql)?
        .query_row([table], |row| row.get(0))
        .optional()
}

/// The row pointing nowhere where it pointed to something that is gone and may point nowhere.
fn without_the_gone(
    connection: &Connection,
    table: &str,
    row: &str,
    missing: &mut Missing,
) -> Result<String, StoreError> {
    let sql = "SELECT f.\"from\", f.\"table\", ifnull(f.\"to\", 'id')
        FROM pragma_foreign_key_list(?1) f
        JOIN pragma_table_info(?1) c ON c.name = f.\"from\" AND NOT c.\"notnull\"";
    let links = connection
        .prepare_cached(sql)?
        .query_map([table], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut row = row.to_owned();
    for (from, parent, to) in links {
        let sql = format!(
            "SELECT json_extract(?1, '$.{from}') IS NOT NULL AND NOT EXISTS
                (SELECT 1 FROM \"{parent}\" WHERE \"{to}\" = json_extract(?1, '$.{from}'))"
        );
        if !connection.query_row(&sql, [&row], |row| row.get::<_, bool>(0))? {
            continue;
        }
        missing.extend(of_table(&parent));
        let sql = format!("SELECT json_set(?1, '$.{from}', NULL)");
        row = connection.query_row(&sql, [&row], |row| row.get(0))?;
    }
    Ok(row)
}

fn of_table(table: &str) -> Option<BinMissing> {
    match table {
        "agents" => Some(BinMissing::Bot),
        "flows" => Some(BinMissing::Flow),
        "conversations" => Some(BinMissing::Conversation),
        "shelf_folders" => Some(BinMissing::Folder),
        _ => None,
    }
}

/// Whether what a removal changed is put back. A removal mostly lets go of what pointed to the
/// removed, by pointing nowhere: that is put back. The work it stopped stays stopped.
fn put_back(table: &str, column: &str, was_something: bool, is_nothing: bool) -> bool {
    match (table, column) {
        ("conversations", "removed_at" | "title")
        | ("agents", "removed_at")
        | ("routines", "enabled" | "off_reason")
        | ("turns", "answer") => true,
        ("turns", _) | ("routines", "next_at") => false,
        _ => was_something && is_nothing,
    }
}

/// Puts back the columns of one changed row that nothing changed since.
fn undo(
    connection: &Connection,
    row: &Row,
    new: &str,
    missing: &mut Missing,
) -> Result<(), StoreError> {
    let sql = "SELECT o.key, o.type <> 'null', n.type = 'null' FROM json_each(?1) o
        JOIN json_each(?2) n ON n.key = o.key WHERE o.value IS NOT n.value";
    let changed = connection
        .prepare_cached(sql)?
        .query_map([&row.old, new], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, bool>(1)?,
                row.get::<_, bool>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let table = &row.table;
    let there = columns(connection, table)?;
    let sql = "SELECT key FROM json_each(?1)";
    let keys = connection
        .prepare_cached(sql)?
        .query_map([&row.key], |row| row.get(0))?
        .collect::<rusqlite::Result<Vec<String>>>()?;
    let found: Vec<String> = keys
        .iter()
        .map(|key| format!("\"{key}\" IS json_extract(?3, '$.{key}')"))
        .collect();
    let found = found.join(" AND ");
    for (column, was_something, is_nothing) in changed {
        if !there.contains(&column) || !put_back(table, &column, was_something, is_nothing) {
            continue;
        }
        if (table.as_str(), column.as_str()) == ("agents", "removed_at") {
            free_the_name(connection, &row.key)?;
        }
        let sql = format!(
            "UPDATE \"{table}\" SET \"{column}\" = json_extract(?1, '$.{column}')
            WHERE {found} AND \"{column}\" IS json_extract(?2, '$.{column}')"
        );
        let written = connection
            .prepare_cached(&sql)?
            .execute(params![row.old, new, row.key]);
        if !allowed(written)? && column.ends_with("_id") {
            missing.insert(BinMissing::Conversation);
        }
    }
    Ok(())
}

/// A bot made since may have the name: the one that comes back gets a number after it.
fn free_the_name(connection: &Connection, key: &str) -> Result<(), StoreError> {
    let sql = "SELECT id, name, ifnull(owner, '') FROM agents
        WHERE id = json_extract(?1, '$.id') AND removed_at IS NOT NULL";
    let bot = connection
        .query_row(sql, [key], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })
        .optional()?;
    let Some((id, name, owner)) = bot else {
        return Ok(());
    };
    let name = free(&name, |name| {
        let sql = "SELECT EXISTS (SELECT 1 FROM agents
            WHERE removed_at IS NULL AND name = ?1 AND ifnull(owner, '') = ?2)";
        Ok(connection.query_row(sql, [name, &owner], |row| row.get(0))?)
    })?;
    connection.execute("UPDATE agents SET name = ?2 WHERE id = ?1", [id, name])?;
    Ok(())
}

/// What is done once the rows are back, for what has to be as things are now. Returns the
/// routines that have to be given their next time.
fn settle(
    connection: &Connection,
    found: &Found,
    rows: &[Row],
    missing: &mut Missing,
) -> Result<Vec<RoutineId>, StoreError> {
    let subject = &found.subject;
    // What came with each message was counted again as it was written, without its files.
    let sql = "UPDATE messages SET carries = json_extract(?1, '$.carries')
        WHERE id = json_extract(?1, '$.id')";
    for row in rows
        .iter()
        .filter(|row| row.deleted && row.table == "messages")
    {
        connection.prepare_cached(sql)?.execute([&row.old])?;
    }
    match found.kind {
        BinKind::Conversation => {
            let sql = "DELETE FROM participants WHERE conversation_id = ?1
                AND agent_id IN (SELECT id FROM agents WHERE removed_at IS NOT NULL)";
            if connection.execute(sql, [subject])? > 0 {
                missing.insert(BinMissing::Bot);
            }
        }
        BinKind::Flow => {
            let sql = "UPDATE flow_forms SET receiving = 0 WHERE flow_id = ?1 AND token IS NULL";
            connection.execute(sql, [subject])?;
        }
        // What was due while it was gone is not told.
        BinKind::Automation => {
            let sql = "UPDATE automations SET since = CAST(unixepoch('subsec') * 1000 AS INTEGER)
                WHERE id = ?1";
            connection.execute(sql, [subject])?;
        }
        BinKind::Note => {
            let sql = "SELECT count(*) FROM temp.sqlite_schema WHERE name = 'forgotten'";
            if connection.query_row(sql, [], |row| row.get(0))? {
                connection.execute("DELETE FROM temp.forgotten WHERE id = ?1", [subject])?;
            }
            let sql = "SELECT agent_id, owner, everyone OR pinned FROM memory_notes WHERE id = ?1";
            let told = connection
                .query_row(sql, [subject], |row| Told::read(row, 0))
                .optional()?;
            if let Some(told) = told {
                told.forget(connection)?;
            }
        }
        BinKind::Page => {
            let sql = "SELECT project_id FROM memory_pages WHERE id = ?1";
            let project: Option<String> = connection
                .query_row(sql, [subject], |row| row.get(0))
                .optional()?;
            if let Some(project) = project {
                briefing::forget(connection, Whose::Project(&project))?;
            }
        }
        _ => {}
    }
    routines(connection, rows, missing)
}

fn routines(
    connection: &Connection,
    rows: &[Row],
    missing: &mut Missing,
) -> Result<Vec<RoutineId>, StoreError> {
    let mut on = Vec::new();
    for row in rows.iter().filter(|row| row.table == "routines") {
        let sql = "SELECT json_extract(?1, '$.id')";
        let id: RoutineId = connection.query_row(sql, [&row.key], |row| row.get(0))?;
        for (sql, what) in [
            (
                "UPDATE routines SET enabled = 0, off_reason = 'agent', next_at = NULL
                WHERE id = ?1 AND enabled AND agent_id IN
                    (SELECT id FROM agents WHERE removed_at IS NOT NULL)",
                BinMissing::Bot,
            ),
            (
                "UPDATE routines SET enabled = 0, off_reason = 'flow', next_at = NULL
                WHERE id = ?1 AND enabled AND flow_id IS NOT NULL
                    AND flow_id NOT IN (SELECT id FROM flows)",
                BinMissing::Flow,
            ),
        ] {
            if connection.execute(sql, [&id])? > 0 {
                missing.insert(what);
            }
        }
        let sql = "SELECT EXISTS
            (SELECT 1 FROM routines WHERE id = ?1 AND enabled AND next_at IS NULL)";
        if connection.query_row(sql, [&id], |row| row.get(0))? {
            on.push(id);
        }
    }
    Ok(on)
}

/// Whether what the entry is of came back. The name of a page may have been taken since.
fn there(connection: &Connection, found: &Found) -> rusqlite::Result<bool> {
    let table = match found.kind {
        BinKind::Conversation => "conversations WHERE removed_at IS NULL AND",
        BinKind::Bot => "agents WHERE removed_at IS NULL AND",
        BinKind::Routine => "routines WHERE",
        BinKind::Automation => "automations WHERE",
        BinKind::Flow => "flows WHERE",
        BinKind::Note => "memory_notes WHERE",
        BinKind::Page => "memory_pages WHERE",
        BinKind::LivePage => "pages WHERE",
        BinKind::Folder => "shelf_folders WHERE",
        BinKind::File => "attachments WHERE",
        BinKind::Thing => "items WHERE",
    };
    let sql = format!("SELECT EXISTS (SELECT 1 FROM {table} id = ?1)");
    connection.query_row(&sql, [&found.subject], |row| row.get(0))
}
