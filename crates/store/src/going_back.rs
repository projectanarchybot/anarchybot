//! Putting the database back as it was at a moment, without bringing back who or what was taken
//! out since.

use std::{fs, path::Path};

use rusqlite::{Connection, params};

use crate::{
    PersonId, Store, StoreError, audience,
    backup::{self, back_up, backups, with_suffix},
    conversations,
    moments::{moments, moments_folder, rebuild},
    people, schema, shares,
};

/// A moment worth a name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestorePoint {
    pub at: i64,
    /// What was deleted right after it.
    pub name: String,
}

/// What of the database of today is kept as it is when going back: who may enter, who sees and uses
/// what, what bots may do without asking, and every key and link that lets something in or out. Each one that was there at the moment and is not there
/// today is dropped, and one that was changed since stays changed.
const AS_TODAY: &str = "
DELETE FROM main.browsers;
DELETE FROM main.invitations;
DELETE FROM main.push_subscriptions;

UPDATE main.people SET role = n.role, role_id = n.role_id, answers = n.answers,
        keeps_private = n.keeps_private, shares = n.shares
    FROM today.people n WHERE n.id = main.people.id;
DELETE FROM main.roles;
INSERT INTO main.roles SELECT * FROM today.roles;

-- Whose each bot is and who uses it.
UPDATE main.agents SET owner = n.owner, audience = n.audience
    FROM today.agents n WHERE n.id = main.agents.id;
DELETE FROM main.agent_people;
INSERT INTO main.agent_people
    SELECT * FROM today.agent_people WHERE agent_id IN (SELECT id FROM main.agents);

-- A thing that was somebody's then or is today is theirs.
UPDATE main.conversations SET owner = coalesce(n.owner, main.conversations.owner)
    FROM today.conversations n WHERE n.id = main.conversations.id;
UPDATE main.conversation_folders SET owner = coalesce(n.owner, main.conversation_folders.owner)
    FROM today.conversation_folders n WHERE n.id = main.conversation_folders.id;
UPDATE main.memory_pages SET owner = coalesce(n.owner, main.memory_pages.owner)
    FROM today.memory_pages n WHERE n.id = main.memory_pages.id;
UPDATE main.skill_proposals SET owner = coalesce(n.owner, main.skill_proposals.owner)
    FROM today.skill_proposals n WHERE n.id = main.skill_proposals.id;
UPDATE main.routines SET owner = coalesce(n.owner, main.routines.owner)
    FROM today.routines n WHERE n.id = main.routines.id;
UPDATE main.items SET owner = coalesce(n.owner, main.items.owner)
    FROM today.items n WHERE n.id = main.items.id;
UPDATE main.pages SET owner = n.owner, everybody = main.pages.everybody AND n.everybody
    FROM today.pages n WHERE n.id = main.pages.id;

-- Nothing is done in the name of who only reads.
UPDATE main.automations SET enabled = 0
    WHERE person_id IN (SELECT id FROM main.people WHERE role = 'viewer');
UPDATE main.routines SET enabled = 0, next_at = NULL
    WHERE person_id IN (SELECT id FROM main.people WHERE role = 'viewer');

-- How far each bot goes by itself and the rules of each person: none of it loosens again.
UPDATE main.agents SET autonomy = n.autonomy FROM today.agents n WHERE n.id = main.agents.id;
DELETE FROM main.trust;
INSERT INTO main.trust SELECT * FROM today.trust WHERE agent_id IN (SELECT id FROM main.agents);
DELETE FROM main.rules;
INSERT INTO main.rules SELECT * FROM today.rules;
-- A Codex thread keeps what it was allowed when it began.
DELETE FROM main.sessions WHERE engine = 'codex';

DELETE FROM main.app_keys WHERE id NOT IN (SELECT id FROM today.app_keys);
UPDATE main.app_keys SET name = n.name, bots = n.bots, until = n.until
    FROM today.app_keys n WHERE n.id = main.app_keys.id;

DELETE FROM main.secrets WHERE id NOT IN (SELECT id FROM today.secrets);
UPDATE main.secrets SET nonce = n.nonce, value = n.value, tail = n.tail
    FROM today.secrets n WHERE n.id = main.secrets.id;
DELETE FROM main.secret_agents WHERE (secret_id, agent_id) NOT IN
    (SELECT secret_id, agent_id FROM today.secret_agents);

DELETE FROM main.connectors WHERE id NOT IN (SELECT id FROM today.connectors);
UPDATE main.connectors SET nonce = n.nonce, value = n.value, enabled = n.enabled
    FROM today.connectors n WHERE n.id = main.connectors.id;
DELETE FROM main.agent_connectors WHERE (agent_id, connector_id) NOT IN
    (SELECT agent_id, connector_id FROM today.agent_connectors);
DELETE FROM main.connector_logins WHERE connector_id NOT IN
    (SELECT connector_id FROM today.connector_logins);
UPDATE main.connector_logins SET nonce = n.nonce, value = n.value, signed_in = n.signed_in
    FROM today.connector_logins n WHERE n.connector_id = main.connector_logins.connector_id;

DELETE FROM main.accounts WHERE id NOT IN (SELECT id FROM today.accounts);
UPDATE main.accounts SET nonce = n.nonce, value = n.value, tail = n.tail
    FROM today.accounts n WHERE n.id = main.accounts.id;
DELETE FROM main.providers WHERE id NOT IN (SELECT id FROM today.providers);
UPDATE main.providers SET nonce = n.nonce, value = n.value, tail = n.tail, address = n.address
    FROM today.providers n WHERE n.id = main.providers.id;

DELETE FROM main.telegram WHERE id NOT IN (SELECT id FROM today.telegram);
UPDATE main.telegram SET nonce = n.nonce, token = n.token
    FROM today.telegram n WHERE n.id = main.telegram.id;
DELETE FROM main.whatsapp WHERE id NOT IN (SELECT id FROM today.whatsapp);
UPDATE main.whatsapp SET nonce = n.nonce, keys = n.keys
    FROM today.whatsapp n WHERE n.id = main.whatsapp.id;
DELETE FROM main.chats WHERE (way, chat, user, person_id) NOT IN
    (SELECT way, chat, user, person_id FROM today.chats);

DELETE FROM main.page_links WHERE token NOT IN (SELECT token FROM today.page_links);
DELETE FROM main.calendar_feeds WHERE hash NOT IN (SELECT hash FROM today.calendar_feeds);
DELETE FROM main.calendar_sources WHERE id NOT IN (SELECT id FROM today.calendar_sources);
UPDATE main.calendar_sources SET password_nonce = n.password_nonce, password = n.password
    FROM today.calendar_sources n WHERE n.id = main.calendar_sources.id;
DELETE FROM main.mail_accounts WHERE id NOT IN (SELECT id FROM today.mail_accounts);
UPDATE main.mail_accounts SET password_nonce = n.password_nonce, password = n.password
    FROM today.mail_accounts n WHERE n.id = main.mail_accounts.id;

UPDATE main.routines SET secret_nonce = NULL, secret = NULL
    WHERE id NOT IN (SELECT id FROM today.routines);
UPDATE main.routines SET secret_nonce = n.secret_nonce, secret = n.secret
    FROM today.routines n WHERE n.id = main.routines.id;
UPDATE main.automations SET secret_nonce = NULL, secret = NULL
    WHERE id NOT IN (SELECT id FROM today.automations);
UPDATE main.automations SET secret_nonce = n.secret_nonce, secret = n.secret
    FROM today.automations n WHERE n.id = main.automations.id;
";

impl Store {
    /// The latest moments that have a name, the latest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn restore_points(&self) -> Result<Vec<RestorePoint>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT at, name FROM restore_points ORDER BY seq DESC LIMIT 3";
            let mut query = connection.prepare_cached(sql)?;
            let points = query.query_map([], |row| {
                Ok(RestorePoint {
                    at: row.get(0)?,
                    name: row.get(1)?,
                })
            })?;
            Ok(points.collect::<rusqlite::Result<_>>()?)
        })
        .await
    }
}

/// The earliest time the database kept in `copies` can go back to.
///
/// # Errors
///
/// Fails when the folder cannot be read.
pub fn earliest(copies: &Path) -> Result<Option<i64>, StoreError> {
    let moment = moments(&moments_folder(copies))?.first().copied();
    let copy = backups(copies)?.first().map(|backup| backup.at);
    Ok(moment.into_iter().chain(copy).min())
}

/// Puts the database back as it was at `at`, from the changes kept beside the copies in
/// `copies`, or from the last copy before it when they do not reach that far. A copy of now is
/// made first. No server may be using the database.
///
/// # Errors
///
/// Fails, leaving the database as it was, when nothing reaches back that far, the disk is full or
/// a server holds it.
pub fn go_back(
    database: &Path,
    files: &Path,
    copies: &Path,
    at: i64,
    now: i64,
) -> Result<(), StoreError> {
    let built = with_suffix(database, ".going-back");
    // What a try cut short left.
    backup::remove_database(&built)?;
    let went = (|| {
        if !rebuild(&moments_folder(copies), at, &built)? {
            let copy = backups(copies)?.into_iter().rfind(|copy| copy.at <= at);
            let copy = copy.ok_or(StoreError::NotFound("moment"))?;
            fs::copy(copy.path, &built)?;
        }
        back_up(database, files, copies, now)?;
        keep_today(&built, database, now)?;
        backup::restore(database, files, &built, now)?;
        backup::bring_back_attached(database, files, copies)
    })();
    backup::remove_database(&built)?;
    went
}

/// Brings the rebuilt database up to date and lays over it what today has to say about who and
/// what may get in.
fn keep_today(built: &Path, today: &Path, now: i64) -> Result<(), StoreError> {
    schema::migrate(&mut Connection::open(today)?)?;
    let mut connection = Connection::open(built)?;
    schema::migrate(&mut connection)?;
    connection.execute_batch("PRAGMA foreign_keys = ON; PRAGMA secure_delete = ON")?;
    let today = today
        .to_str()
        .ok_or_else(|| std::io::Error::other("the folder has no name in UTF-8"))?;
    connection.execute("ATTACH DATABASE ?1 AS today", params![today])?;
    let transaction = connection.transaction()?;
    let gone: Vec<PersonId> = transaction
        .prepare(
            "SELECT id FROM main.people WHERE role <> 'owner' AND removed_at IS NULL
                AND id NOT IN (SELECT id FROM today.people WHERE removed_at IS NULL)",
        )?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for person in gone {
        people::take_out(&transaction, &person, now)?;
    }
    // Before the people of today replace those of then, which say what was divided.
    shares::give_back_gone(&transaction)?;
    transaction.execute_batch(AS_TODAY)?;
    audience::turn_off_barred(&transaction)?;
    // What waits to be done for someone who may no longer have it done does not begin.
    let barred = audience::barred();
    let sql = format!(
        "UPDATE turns SET state = 'stopped', ended_at = ?1 WHERE id IN (SELECT t.id {barred})"
    );
    transaction.execute(&sql, [now])?;
    // What only an app wrote goes with its key, as when the person takes it away.
    // Of no key at all is not the same: with no key left, `NOT IN` is true even of NULL.
    let without = "app_key IS NOT NULL AND app_key NOT IN (SELECT id FROM main.app_keys)";
    conversations::remove_where(&transaction, without, now)?;
    transaction.commit()?;
    Ok(())
}
