//! Sees what a removal takes away. Triggers of this connection, made for one removal and dropped
//! after it, so that no other write pays for them: every row deleted and every row changed, of
//! every table, so that a table added later is caught without anyone remembering it.

use rusqlite::{Connection, params};

use super::Entry;

/// Tables of work being done and of links: none of it comes back with what was removed.
const LET_GO: &[&str] = &[
    "turns",
    "sessions",
    "waits",
    "scheduled",
    "approvals",
    "handoffs",
    "flow_runs",
    "flow_run_steps",
    "flow_batches",
    "flow_batch_items",
    "changes",
    "changed_files",
    "page_links",
    "shelf_links",
    "transcripts",
    "held_notices",
    "event_log",
    "chat_waiting",
    "unread_notices",
    "routine_waiting",
    "chat_codes",
    // A window at a site, another system and a folder of this machine are ties, not things.
    "site_desks",
    "site_days",
    "site_visits",
    "site_says",
    "telegram_groups",
    "tells",
    "tell_calls",
    "note_folders",
    "note_files",
    "note_links",
    "read_marks",
    "missed_summaries",
    "stand_ins",
    "visits",
    "join_requests",
];

/// Columns that are keys, which are deleted at once and never kept.
const NEVER_KEPT: &[(&str, &str)] = &[
    ("flow_forms", "token"),
    ("flow_forms", "token_nonce"),
    ("flow_forms", "token_sealed"),
    ("chat_codes", "code"),
];

/// What one object of SQLite takes at most in one call.
const PIECE: usize = 50;

/// The triggers of one removal, until it is kept.
pub(super) struct Catching {
    drop: String,
}

pub(super) fn begin(connection: &Connection) -> rusqlite::Result<Catching> {
    let sql = "SELECT name FROM pragma_table_list
        WHERE schema = 'main' AND type = 'table'
            AND name NOT LIKE 'sqlite\\_%' ESCAPE '\\' AND name NOT LIKE 'bin%'";
    let tables = connection
        .prepare_cached(sql)?
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut make = String::from(
        "CREATE TEMP TABLE IF NOT EXISTS caught (tbl TEXT, op TEXT, key TEXT, old TEXT, new TEXT);",
    );
    let mut drop = String::new();
    for table in &tables {
        let (columns, key) = columns(connection, table)?;
        let kept: Vec<&str> = columns
            .iter()
            .map(String::as_str)
            .filter(|column| !NEVER_KEPT.contains(&(table.as_str(), column)))
            .collect();
        if !LET_GO.contains(&table.as_str()) {
            let trigger = format!("\"bin_d_{table}\"");
            make.push_str(&format!(
                "CREATE TEMP TRIGGER {trigger} AFTER DELETE ON main.\"{table}\" BEGIN
                    INSERT INTO caught VALUES ('{table}', 'deleted', {}, {}, NULL);
                END;",
                object(&key, |column| format!("OLD.{column}")),
                object(&kept, |column| value("OLD", column)),
            ));
            drop.push_str(&format!("DROP TRIGGER temp.{trigger};"));
        }
        // Only what changed: the rest stays where it is, and would be a copy of it.
        let changed = |from: &'static str| {
            move |column: &str| {
                format!(
                    "CASE WHEN OLD.{column} IS NOT NEW.{column} THEN {} END",
                    value(from, column)
                )
            }
        };
        let trigger = format!("\"bin_u_{table}\"");
        make.push_str(&format!(
            "CREATE TEMP TRIGGER {trigger} AFTER UPDATE ON main.\"{table}\" BEGIN
                INSERT INTO caught VALUES ('{table}', 'changed', {}, {}, {});
            END;",
            object(&key, |column| format!("OLD.{column}")),
            object(&kept, changed("OLD")),
            object(&kept, changed("NEW")),
        ));
        drop.push_str(&format!("DROP TRIGGER temp.{trigger};"));
    }
    connection.execute_batch(&make)?;
    Ok(Catching { drop })
}

impl Catching {
    /// Drops the triggers and, when something was caught, writes the entry with it. A removal
    /// that fails takes the triggers with it, as everything it did.
    pub(super) fn keep(self, connection: &Connection, entry: &Entry<'_>) -> rusqlite::Result<()> {
        connection.execute_batch(&self.drop)?;
        let sql = "SELECT EXISTS (SELECT 1 FROM temp.caught)";
        if !connection.query_row(sql, [], |row| row.get(0))? {
            return Ok(());
        }
        entry.insert(connection)?;
        let sql = "INSERT INTO bin_rows (entry, seq, tbl, op, key, old, new)
            SELECT ?1, rowid, tbl, op, key, old, new FROM temp.caught";
        connection.prepare_cached(sql)?.execute(params![entry.id])?;
        let sql = "INSERT OR IGNORE INTO bin_files (entry, conversation_id, file_id, extension)
            SELECT ?1, old ->> 'conversation_id', old ->> 'id', old ->> 'extension'
            FROM temp.caught WHERE tbl = 'attachments' AND op = 'deleted'";
        connection.prepare_cached(sql)?.execute(params![entry.id])?;
        connection.execute("DELETE FROM temp.caught", [])?;
        Ok(())
    }
}

/// The columns of a table, and those that name one row of it.
fn columns(connection: &Connection, table: &str) -> rusqlite::Result<(Vec<String>, Vec<String>)> {
    let mut query =
        connection.prepare_cached("SELECT name, pk FROM pragma_table_info(?1) ORDER BY pk, cid")?;
    let columns = query
        .query_map([table], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, u32>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut key: Vec<String> = columns
        .iter()
        .filter(|(_, place)| *place > 0)
        .map(|(name, _)| name.clone())
        .collect();
    if key.is_empty() {
        key.push("rowid".to_owned());
    }
    Ok((columns.into_iter().map(|(name, _)| name).collect(), key))
}

/// A blob is a sealed key or a picture that is elsewhere: it is not kept.
fn value(from: &str, column: &str) -> String {
    format!("CASE typeof({from}.{column}) WHEN 'blob' THEN NULL ELSE {from}.{column} END")
}

/// A JSON object with one field a column, made in pieces that SQLite takes.
fn object<S: AsRef<str>>(columns: &[S], value: impl Fn(&str) -> String) -> String {
    let mut object = String::from("json_object()");
    for piece in columns.chunks(PIECE) {
        let fields: Vec<String> = piece
            .iter()
            .map(|column| {
                let column = column.as_ref();
                let quoted = format!("\"{column}\"");
                format!("'$.{column}', {}", value(&quoted))
            })
            .collect();
        object = format!("json_set({object}, {})", fields.join(", "));
    }
    object
}
