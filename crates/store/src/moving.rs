//! The database made ready to go and live on another machine: the folders where they will be
//! there, and nothing that only works here. Sealed values cannot be opened without the key of the
//! vault, which stays; what has to be typed again is named.
//!
//! All of it is done to a copy. The database in use is only ever read.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags, params, types::FromSql};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::{
    ProjectId, StoreError,
    backup::{attached_files, check, vacuum},
    conversations,
    items::{json, written},
    private,
};

/// Takes the sealed fields out of the data of a thing, and says whether there were any. Whoever
/// seals them knows them.
pub type Forget = fn(&mut Map<String, Value>) -> bool;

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
    /// Sites the person who moves it kept a password of.
    pub passwords: Vec<String>,
    /// The last digits of the card of the person who moves it.
    pub card: Option<String>,
    /// Services of models that had a key.
    pub services: Vec<String>,
    /// Connectors that had a key or had signed in.
    pub connectors: Vec<String>,
    /// Routines, and automations of the person who moves it, that had an address to be called at.
    pub routines: Vec<String>,
    /// The Telegram bot.
    pub bot: Option<String>,
    /// The number on WhatsApp.
    pub number: Option<String>,
    /// Where a copy was also kept: there it is off until it is set up again.
    pub elsewhere: Option<String>,
    /// Calendars of the person who moves it: their address and password were sealed.
    pub calendars: Vec<String>,
    /// E-mail accounts of the person who moves it: their password was sealed.
    pub mail: Vec<String>,
    /// Things with a sealed field, of the person who moves it and of everybody: the titles of
    /// what is another person's are not for this one to read.
    pub items: Vec<String>,
}

/// Nothing below is of use elsewhere: sessions of the tools and of browsers, links, what a
/// conversation changed (kept beside the database, not in it) and everything sealed. A secret
/// keeps its name and who may use it, so that only its value has to be typed.
const LEFT_HERE: &str = "
    -- A program was agreed to on this machine, and is of it.
    DELETE FROM connectors WHERE program IS NOT NULL;
    DELETE FROM changes;
    DELETE FROM sessions;
    -- Who entered here, by browsers that stay.
    DELETE FROM entries;
    DELETE FROM transcripts;
    DELETE FROM browsers;
    -- The folders of the browser stay, and with them what they are signed in to and opened.
    DELETE FROM browser_logins;
    DELETE FROM browser_visits;
    DELETE FROM join_requests;
    DELETE FROM invitations;
    DELETE FROM app_keys;
    -- What failed on this machine says nothing of the one it goes to.
    DELETE FROM error_counts;
    UPDATE elsewhere SET sends = 0, secret = NULL, secret_nonce = NULL, locked_with = NULL,
        locked_with_nonce = NULL, takes = NULL, from_key = '', from_label = '',
        from_locked = NULL, from_locked_nonce = NULL;
    DELETE FROM connector_logins;
    DELETE FROM registrations;
    DELETE FROM google_logins;
    DELETE FROM telegram;
    DELETE FROM whatsapp;
    DELETE FROM chats;
    -- A window at a site answers at this server's address, and its code is put again.
    UPDATE site_desks SET live = 0, token = lower(hex(randomblob(16)));
    DELETE FROM telegram_groups;
    -- The other system was told by this server, with a key sealed here.
    DELETE FROM tell_calls;
    DELETE FROM tells;
    -- The folder of notes and the programs of AI are of this machine.
    DELETE FROM note_words;
    DELETE FROM note_links;
    DELETE FROM note_files;
    DELETE FROM note_folders;
    DELETE FROM local_ai_dismissed;
    DELETE FROM chat_messages;
    DELETE FROM chat_waiting;
    DELETE FROM chat_awaiting;
    DELETE FROM chat_seen;
    DELETE FROM unread_notices;
    DELETE FROM chat_codes;
    UPDATE settings SET vapid_nonce = NULL, vapid_key = NULL, figures_key = NULL;
    UPDATE secrets SET nonce = x'', value = x'', tail = '';
    DELETE FROM site_passwords;
    DELETE FROM certificates;
    DELETE FROM cards;
    DELETE FROM card_spending;
    UPDATE browser_profiles SET nonce = NULL, value = NULL;
    UPDATE providers SET nonce = NULL, value = NULL, tail = '';
    UPDATE connectors SET nonce = NULL, value = NULL;
    UPDATE routines SET secret_nonce = NULL, secret = NULL;
    UPDATE automations SET secret_nonce = NULL, secret = NULL;
    UPDATE calendar_sources SET address_nonce = x'', address = x'',
        password_nonce = NULL, password = NULL;
    DELETE FROM calendar_feeds;
    UPDATE flow_forms SET receiving = 0, token = NULL, token_nonce = NULL, token_sealed = NULL;
    DELETE FROM flow_form_arrivals;
    -- A link answers at this server's address, and is made again where it goes.
    DELETE FROM shelf_links;
    UPDATE mail_accounts SET password_nonce = x'', password = x'';
    DELETE FROM accounts WHERE id NOT IN ('claude', 'codex');
    -- Nobody pays without asking on a server they did not choose it on.
    DELETE FROM pay_alone;
    UPDATE accounts SET nonce = NULL, value = NULL, tail = '', chosen = 1,
        limited_at = NULL, resets_at = NULL, return_to = NULL;
    UPDATE agents SET folder = NULL WHERE removed_at IS NOT NULL;
    -- A notice decided and not yet sent is this program's to send: there too, it would come
    -- twice, or late.
    UPDATE items SET telling = NULL;
    -- A send that waits is this program's too, and so is what its bots sent in the last hour.
    UPDATE mail_drafts SET send_at = NULL, leaving = 0;
    DELETE FROM mail_bot_sends;
    DELETE FROM reports_out;
    DELETE FROM reports_out_days;
    -- The same of what happened and set an automation off a moment ago.
    DELETE FROM automation_runs WHERE state = 'pending';
    -- Waits and returns go, and happen there once. The times of files change when they are
    -- copied: what was there is looked at again, not taken for a change.
    UPDATE waits SET seen = NULL WHERE watch = 'file_changed';
    UPDATE routines SET check_seen = NULL WHERE check_first ->> 'when' = 'file_changed';
";

/// Reads what would go.
///
/// # Errors
///
/// Fails when the database cannot be read.
pub fn to_move(database: &Path, forget: Forget) -> Result<ToMove, StoreError> {
    let connection = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let names = |sql| column(&connection, sql);
    let assistant_folders = names(
        "SELECT DISTINCT folder FROM agents JOIN preferences ON assistant_id = agents.id
         WHERE folder IS NOT NULL AND removed_at IS NULL ORDER BY folder",
    )?;
    Ok(ToMove {
        projects: names("SELECT path FROM projects ORDER BY path")?,
        agent_folders: names(
            "SELECT folder FROM agents WHERE folder IS NOT NULL AND removed_at IS NULL
             UNION SELECT bots_folder FROM settings WHERE bots_folder IS NOT NULL ORDER BY 1",
        )?,
        assistant_folders,
        attachments: attached_files(&connection)?,
        typed_again: TypedAgain {
            secrets: names("SELECT name FROM secrets ORDER BY name COLLATE NOCASE")?,
            passwords: names(
                "SELECT DISTINCT site FROM site_passwords WHERE owner = 'owner' ORDER BY site",
            )?,
            card: names("SELECT tail FROM cards WHERE owner = 'owner'")?.pop(),
            services: names("SELECT name FROM providers WHERE value IS NOT NULL ORDER BY name")?,
            // Somebody else's own accounts are not told to whoever moves the program.
            connectors: names(
                "SELECT name FROM connectors WHERE ifnull(owner, 'owner') = 'owner'
                    AND (value IS NOT NULL
                        OR id IN (SELECT connector_id FROM connector_logins))
                 UNION SELECT provider FROM registrations WHERE owner IN ('', 'owner')
                 ORDER BY 1",
            )?,
            routines: names(
                "SELECT name FROM routines WHERE secret IS NOT NULL
                 UNION ALL SELECT name FROM automations
                    WHERE secret IS NOT NULL AND person_id = 'owner' ORDER BY name",
            )?,
            bot: names("SELECT bot FROM telegram")?.pop(),
            number: names("SELECT number FROM whatsapp")?.pop(),
            elsewhere: names("SELECT address FROM elsewhere WHERE sends = 1")?.pop(),
            calendars: names(
                "SELECT name FROM calendar_sources WHERE person_id = 'owner' ORDER BY name",
            )?,
            mail: names("SELECT name FROM mail_accounts WHERE person_id = 'owner' ORDER BY name")?,
            items: sealed_things(&connection, forget)?,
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
    forget: Forget,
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
    // What only an app wrote goes with its key.
    conversations::remove_where(&change, "app_key IS NOT NULL", at)?;
    forget_sealed_fields(&change, forget)?;
    move_folders(&change, &relocate)?;
    change.commit()?;
    // What was deleted or rewritten is otherwise still in the pages of the file.
    connection.execute_batch("VACUUM")?;
    drop(connection);
    check(copy)?;
    Ok(stamp)
}

fn sealed_things(connection: &Connection, forget: Forget) -> rusqlite::Result<Vec<String>> {
    let mut query = connection.prepare(
        "SELECT data, title FROM items WHERE owner IS NULL OR owner = 'owner'
         ORDER BY title COLLATE NOCASE",
    )?;
    let mut rows = query.query([])?;
    let mut titles = Vec::new();
    while let Some(row) = rows.next()? {
        if json(row, 0)?.is_some_and(|mut data| forget(&mut data)) {
            titles.push(row.get(1)?);
        }
    }
    Ok(titles)
}

/// Where the data of a thing is kept, as it is and as it was before each change: what reads it,
/// by the number of the row, and what writes it back.
const DATA: [[&str; 2]; 2] = [
    [
        "SELECT seq, data FROM items",
        "UPDATE items SET data = ?2 WHERE seq = ?1",
    ],
    [
        "SELECT seq, before -> '$.data' FROM item_changes",
        "UPDATE item_changes SET before = json_set(before, '$.data', json(?2)) WHERE seq = ?1",
    ],
];

fn forget_sealed_fields(connection: &Connection, forget: Forget) -> rusqlite::Result<()> {
    for [list, rewrite] in DATA {
        let mut query = connection.prepare(list)?;
        let mut rows = query.query([])?;
        let mut update = connection.prepare(rewrite)?;
        while let Some(row) = rows.next()? {
            let Some(mut data) = json::<Map<String, Value>>(row, 1)? else {
                continue;
            };
            if forget(&mut data) {
                update.execute(params![row.get::<_, i64>(0)?, written(&data)])?;
            }
        }
    }
    Ok(())
}

/// What a folder carries while it has moved and others are still to: a folder may move to where
/// another one was, which must not move it again.
const MOVED: char = '\u{1}';

/// Where each table keeps a folder: what lists them, what moves one and what unmarks them all.
const FOLDERS: [[&str; 3]; 5] = [
    [
        "SELECT bots_folder FROM settings WHERE bots_folder IS NOT NULL",
        "UPDATE settings SET bots_folder = ?2 WHERE bots_folder = ?1",
        "UPDATE settings SET bots_folder = substr(bots_folder, 2)
         WHERE bots_folder >= char(1) AND bots_folder < char(2)",
    ],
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
        for folder in column::<String>(connection, list)? {
            if let Some(new) = relocate(&folder) {
                connection.execute(movement, params![folder, format!("{MOVED}{new}")])?;
            }
        }
        connection.execute(unmark, [])?;
    }
    Ok(())
}

pub(crate) fn column<T: FromSql>(connection: &Connection, sql: &str) -> rusqlite::Result<Vec<T>> {
    let mut query = connection.prepare(sql)?;
    let found = query.query_map([], |row| row.get(0))?;
    found.collect()
}

#[cfg(test)]
mod tests {
    use anyhow::Result;

    use super::*;
    use crate::schema::migrate;

    /// Sealed values and hashes of tokens, which `LEFT_HERE` empties or takes with their rows.
    const LEFT: [&str; 64] = [
        // Another system is told by this server alone.
        "tells.key",
        "tells.key_nonce",
        "tells.link",
        "tells.link_nonce",
        "accounts.nonce",
        "accounts.value",
        "app_keys.token_hash",
        "automations.secret",
        "automations.secret_nonce",
        "browser_profiles.nonce",
        "browser_profiles.value",
        "browsers.token_hash",
        "calendar_feeds.hash",
        "calendar_sources.address",
        "calendar_sources.address_nonce",
        "calendar_sources.password",
        "calendar_sources.password_nonce",
        "certificates.nonce",
        "certificates.value",
        "cards.nonce",
        "cards.value",
        "connector_logins.nonce",
        "connector_logins.value",
        "connectors.nonce",
        "connectors.value",
        "elsewhere.from_locked",
        "elsewhere.from_locked_nonce",
        "elsewhere.locked_with",
        "elsewhere.locked_with_nonce",
        "elsewhere.secret",
        "elsewhere.secret_nonce",
        "elsewhere.takes",
        "flow_forms.token_nonce",
        "flow_forms.token_sealed",
        "google_logins.nonce",
        "google_logins.value",
        "invitations.token_hash",
        "join_requests.token_hash",
        "mail_accounts.password",
        "mail_accounts.password_nonce",
        "pay_alone.nonce",
        "pay_alone.value",
        "providers.nonce",
        "providers.value",
        "registrations.nonce",
        "registrations.value",
        "routines.secret",
        "routines.secret_nonce",
        "secrets.nonce",
        "secrets.value",
        "settings.figures_key",
        "settings.vapid_key",
        "settings.vapid_nonce",
        "shelf_links.token_hash",
        "shelf_links.token_nonce",
        "shelf_links.token_sealed",
        "site_passwords.code_nonce",
        "site_passwords.code_value",
        "site_passwords.nonce",
        "site_passwords.value",
        "telegram.nonce",
        "telegram.token",
        "whatsapp.keys",
        "whatsapp.nonce",
    ];
    /// Named like them, and nothing to hide.
    const GOES: [&str; 9] = [
        // The person's own photo behind their menu.
        "background_photos.photo",
        // The picture of a site, as anyone finds it there.
        "connectors.icon",
        // The picture of a group, which goes wherever it does.
        "group_pages.photo",
        // The files put with a draft of an e-mail, which go wherever it does.
        "mail_draft_files.content",
        // A hash of the pairs the tidying last compared.
        "memory_tidying.compared",
        // The photo of a person, which goes wherever they do.
        "person_photos.photo",
        "secret_agents.secret_id",
        // The files of the skills, which go wherever they do.
        "skill_blobs.bytes",
        // Whether a vote names who voted: nothing hidden in the flag itself.
        "votes.secret",
    ];

    #[test]
    fn no_column_that_may_hold_a_secret_is_forgotten() -> Result<()> {
        let mut connection = Connection::open_in_memory()?;
        migrate(&mut connection)?;

        let found = column::<String>(
            &connection,
            "SELECT m.name || '.' || c.name FROM pragma_table_list AS m,
                 pragma_table_info(m.name) AS c
             WHERE m.type = 'table' AND m.schema = 'main' AND m.name NOT LIKE 'sqlite%'
                 AND (c.type = 'BLOB' OR c.name LIKE '%nonce%' OR c.name LIKE '%secret%')
             ORDER BY 1",
        )?;

        let mut decided = [LEFT.as_slice(), &GOES].concat();
        decided.sort_unstable();
        assert_eq!(
            found, decided,
            "a column that may hold a secret: clear it in `LEFT_HERE` (and name what has to be \
             typed again in `TypedAgain`) and list it in `LEFT`, or list it in `GOES` if it may \
             travel"
        );
        Ok(())
    }

    #[test]
    fn a_notice_that_waits_is_not_taken() -> Result<()> {
        let mut connection = Connection::open_in_memory()?;
        migrate(&mut connection)?;
        connection.execute(
            "INSERT INTO items (id, kind, list, title, text, data, zone, insist, version,
                 made_by, created_at, changed_at, telling)
             VALUES ('a', 'task', '', 't', '', '{}', 'UTC', 0, 1, 'owner', 0, 0, 1)",
            [],
        )?;

        connection.execute_batch(LEFT_HERE)?;

        let waiting: i64 = connection.query_row(
            "SELECT count(*) FROM items WHERE telling IS NOT NULL",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(waiting, 0);
        Ok(())
    }

    #[test]
    fn what_was_left_for_later_moves_and_files_are_looked_at_again() -> Result<()> {
        let mut connection = Connection::open_in_memory()?;
        migrate(&mut connection)?;
        connection.pragma_update(None, "foreign_keys", false)?;
        for watch in ["file_changed", "page_changed"] {
            connection.execute(
                "INSERT INTO waits (id, person_id, conversation_id, agent_id, watch, target, note,
                     seen, next_at, ends_at, marks, created_at)
                 VALUES (?1, 'owner', 'c', 'a', ?1, 't', 'n', 's', 1, 2, 1, 0)",
                [watch],
            )?;
        }

        connection.execute_batch(LEFT_HERE)?;

        let seen = column::<String>(
            &connection,
            "SELECT ifnull(seen, '-') FROM waits ORDER BY watch",
        )?;
        assert_eq!(seen, ["-", "s"]);
        Ok(())
    }
}
