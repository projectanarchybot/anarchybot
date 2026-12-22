//! The database made ready to go and live on another machine: the folders where they will be
//! there, and nothing that only works here. Sealed values cannot be opened without the key of the
//! vault, which stays; what has to be typed again is named.
//!
//! All of it is done to a copy. The database in use is only ever read.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags, params};
use serde::Serialize;

use crate::{
    ProjectId, StoreError,
    backup::{attached_files, check, vacuum},
    private,
};

/// What a copy for moving is made of, as the database knows it.
#[derive(Debug)]
pub struct ToMove {
    pub projects: Vec<String>,
    /// The folders of the agents there are.
    pub agent_folders: Vec<String>,
    /// The folders of the assistants of people.
    pub assistant_folders: Vec<String>,
    /// As `conversation/file`.
    pub attachments: Vec<PathBuf>,
    pub typed_again: TypedAgain,
}

/// The names of what was sealed with the key that stays.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TypedAgain {
    pub secrets: Vec<String>,
    /// Services of models that had a key.
    pub services: Vec<String>,
    /// Connectors that had a key or had signed in.
    pub connectors: Vec<String>,
    /// Routines that had an address to be called at.
    pub routines: Vec<String>,
    /// The Telegram bot.
    pub bot: Option<String>,
}

/// Nothing below is of use elsewhere: sessions of the tools and of browsers, links, what a
/// conversation changed (kept beside the database, not in it) and everything sealed. A secret
/// keeps its name and who may use it, so that only its value has to be typed.
const LEFT_HERE: &str = "
    DELETE FROM changes;
    DELETE FROM sessions;
    DELETE FROM browsers;
    DELETE FROM invitations;
    DELETE FROM connector_logins;
    DELETE FROM telegram;
    DELETE FROM telegram_messages;
    UPDATE settings SET vapid_nonce = NULL, vapid_key = NULL;
    UPDATE secrets SET nonce = x'', value = x'', tail = '';
    UPDATE providers SET nonce = NULL, value = NULL, tail = '';
    UPDATE connectors SET nonce = NULL, value = NULL;
    UPDATE routines SET secret_nonce = NULL, secret = NULL;
    DELETE FROM accounts WHERE id NOT IN ('claude', 'codex');
    UPDATE accounts SET nonce = NULL, value = NULL, tail = '', chosen = 1,
        limited_at = NULL, resets_at = NULL;
    UPDATE agents SET folder = NULL WHERE removed_at IS NOT NULL;
";

/// Reads what would go.
///
/// # Errors
///
/// Fails when the database cannot be read.
pub fn to_move(database: &Path) -> Result<ToMove, StoreError> {
    let connection = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let names = |sql: &str| -> rusqlite::Result<Vec<String>> {
        let mut query = connection.prepare(sql)?;
        let found = query.query_map([], |row| row.get(0))?;
        found.collect()
    };
    let assistant_folders = names(
        "SELECT DISTINCT folder FROM agents JOIN preferences ON assistant_id = agents.id
         WHERE folder IS NOT NULL AND removed_at IS NULL ORDER BY folder",
    )?;
    Ok(ToMove {
        projects: names("SELECT path FROM projects ORDER BY path")?,
        agent_folders: names(
            "SELECT DISTINCT folder FROM agents
             WHERE folder IS NOT NULL AND removed_at IS NULL ORDER BY folder",
        )?,
        assistant_folders,
        attachments: attached_files(&connection)?,
        typed_again: TypedAgain {
            secrets: names("SELECT name FROM secrets ORDER BY name COLLATE NOCASE")?,
            services: names("SELECT name FROM providers WHERE value IS NOT NULL ORDER BY name")?,
            connectors: names(
                "SELECT name FROM connectors WHERE value IS NOT NULL
                 OR id IN (SELECT connector_id FROM connector_logins) ORDER BY name",
            )?,
            routines: names("SELECT name FROM routines WHERE secret IS NOT NULL ORDER BY name")?,
            bot: names("SELECT bot FROM telegram")?.pop(),
        },
    })
}

/// Writes into `copy`, which is made here, the database as it is to be in the new place, and
/// returns the time to name it with. `relocate` says where each folder will be. A folder of
/// `added` that is no project yet becomes one.
///
/// # Errors
///
/// Fails when the copy cannot be made or does not pass the check.
pub fn copy_to_move(
    database: &Path,
    copy: &Path,
    at: i64,
    added: &[String],
    relocate: impl Fn(&str) -> Option<String>,
) -> Result<String, StoreError> {
    private(copy)?;
    let stamp = vacuum(database, copy, at)?;
    let mut connection = Connection::open(copy)?;
    // One file, with no other beside it, and rows that go take what hangs from them.
    connection.execute_batch("PRAGMA journal_mode = DELETE; PRAGMA foreign_keys = ON;")?;
    let change = connection.transaction()?;
    for folder in added {
        let name = Path::new(folder).file_name().map_or_else(
            || folder.clone(),
            |name| name.to_string_lossy().into_owned(),
        );
        change.execute(
            "INSERT INTO projects (id, name, path, created_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (path) DO NOTHING",
            params![ProjectId::random(), name, folder, at],
        )?;
    }
    change.execute_batch(LEFT_HERE)?;
    move_folders(&change, &relocate)?;
    change.commit()?;
    // What was deleted or rewritten is otherwise still in the pages of the file.
    connection.execute_batch("VACUUM")?;
    drop(connection);
    check(copy)?;
    Ok(stamp)
}

/// What a folder carries while it has moved and others are still to: a folder may move to where
/// another one was, which must not move it again.
const MOVED: char = '\u{1}';

/// Where each table keeps a folder: what lists them, what moves one and what unmarks them all.
const FOLDERS: [[&str; 3]; 4] = [
    [
        "SELECT path FROM projects",
        "UPDATE projects SET path = ?2 WHERE path = ?1",
        "UPDATE projects SET path = substr(path, 2) WHERE path >= char(1) AND path < char(2)",
    ],
    [
        "SELECT DISTINCT folder FROM agents WHERE folder IS NOT NULL",
        "UPDATE agents SET folder = ?2 WHERE folder = ?1",
        "UPDATE agents SET folder = substr(folder, 2)
         WHERE folder >= char(1) AND folder < char(2)",
    ],
    [
        "SELECT DISTINCT folder FROM approvals",
        "UPDATE approvals SET folder = ?2 WHERE folder = ?1",
        "UPDATE approvals SET folder = substr(folder, 2)
         WHERE folder >= char(1) AND folder < char(2)",
    ],
    [
        "SELECT DISTINCT ceiling ->> 'folder' FROM handoffs",
        "UPDATE handoffs SET ceiling = json_set(ceiling, '$.folder', ?2)
         WHERE ceiling ->> 'folder' = ?1",
        "UPDATE handoffs SET ceiling = json_set(ceiling, '$.folder', substr(ceiling ->> 'folder', 2))
         WHERE ceiling ->> 'folder' >= char(1) AND ceiling ->> 'folder' < char(2)",
    ],
];

fn move_folders(
    connection: &Connection,
    relocate: &impl Fn(&str) -> Option<String>,
) -> rusqlite::Result<()> {
    for [list, movement, unmark] in FOLDERS {
        for folder in column(connection, list)? {
            if let Some(new) = relocate(&folder) {
                connection.execute(movement, params![folder, format!("{MOVED}{new}")])?;
            }
        }
        connection.execute(unmark, [])?;
    }
    Ok(())
}

fn column(connection: &Connection, sql: &str) -> rusqlite::Result<Vec<String>> {
    let mut query = connection.prepare(sql)?;
    let found = query.query_map([], |row| row.get(0))?;
    found.collect()
}
