//! Putting the database back as it was at a moment, without bringing back who or what was taken
//! out since.

use std::{fs, path::Path};

use rusqlite::{Connection, params};

use crate::{
    PersonId, Store, StoreError, audience,
    backup::{self, backups, with_suffix},
    conversations, departures,
    moments::{moments, moments_folder, rebuild},
    people, schema, shares,
};

/// What was said and attached after a moment.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Since {
    pub messages: i64,
    pub files: i64,
    /// When the first of them was.
    pub first: Option<i64>,
}

/// A moment worth a name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestorePoint {
    pub at: i64,
    /// What was deleted right after it.
    pub name: String,
}

/// Nobody stays entered: whoever uses what comes back enters again.
const NOBODY_IN: &str = "
DELETE FROM main.browsers;
DELETE FROM main.invitations;
DELETE FROM main.join_requests;
DELETE FROM main.push_subscriptions;
";

/// Where a server with nothing in it sends its copies, which it may have just agreed with the one
/// whose copy it brings.
const SENDS_AS_TODAY: &str = "
UPDATE main.elsewhere SET sends = n.sends, kind = n.kind, address = n.address, region = n.region,
        access_key = n.access_key, secret = n.secret, secret_nonce = n.secret_nonce,
        locked_with = n.locked_with, locked_with_nonce = n.locked_with_nonce, sent_at = n.sent_at,
        sent_bytes = n.sent_bytes, failed = n.failed, to_name = n.to_name, to_label = n.to_label
    FROM today.elsewhere n WHERE n.id = main.elsewhere.id AND n.sends;
INSERT OR REPLACE INTO main.copy_servers SELECT * FROM today.copy_servers;
";

/// What of the database of today is kept as it is when going back: who may enter, who sees and uses
/// what, what bots may do without asking, and every key and link that lets something in or out. Each one that was there at the moment and is not there
/// today is dropped, and one that was changed since stays changed.
const AS_TODAY: &str = "
UPDATE main.people SET role = n.role, role_id = n.role_id, answers = n.answers,
        keeps_private = n.keeps_private, shares = n.shares, hides_reading = n.hides_reading
    FROM today.people n WHERE n.id = main.people.id;
DELETE FROM main.roles;
INSERT INTO main.roles SELECT * FROM today.roles;

-- What each may spend is as it is today.
DELETE FROM main.person_limits;
INSERT INTO main.person_limits
    SELECT * FROM today.person_limits WHERE person IN (SELECT id FROM main.people);

-- Where the copy of the backup goes, and whose copies are taken here.
UPDATE main.elsewhere SET sends = n.sends, kind = n.kind, address = n.address, region = n.region,
        access_key = n.access_key, secret = n.secret, secret_nonce = n.secret_nonce,
        locked_with = n.locked_with, locked_with_nonce = n.locked_with_nonce,
        sent_at = n.sent_at, sent_bytes = n.sent_bytes, failed = n.failed, takes = n.takes,
        to_name = n.to_name, to_label = n.to_label, from_key = n.from_key,
        from_label = n.from_label, from_locked = n.from_locked,
        from_locked_nonce = n.from_locked_nonce
    FROM today.elsewhere n WHERE n.id = main.elsewhere.id;
-- Who each server showed itself to be is not forgotten by going back.
DELETE FROM main.copy_servers;
INSERT INTO main.copy_servers SELECT * FROM today.copy_servers;

-- The key of push messages: whatever was made of it since stays.
UPDATE main.settings SET vapid_nonce = n.vapid_nonce, vapid_key = n.vapid_key
    FROM today.settings n WHERE n.id = main.settings.id;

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

-- How far each bot goes by itself, whether it is paused and the rules of each person: none of it
-- loosens again.
UPDATE main.agents SET autonomy = n.autonomy, paused_until = n.paused_until
    FROM today.agents n WHERE n.id = main.agents.id;
UPDATE main.settings SET bots_paused_at = n.bots_paused_at
    FROM today.settings n WHERE n.id = main.settings.id;
DELETE FROM main.trust;
INSERT INTO main.trust SELECT * FROM today.trust WHERE agent_id IN (SELECT id FROM main.agents);
DELETE FROM main.rules;
INSERT INTO main.rules SELECT * FROM today.rules;
-- The folders a bot is kept to: going back never widens what it sees.
DELETE FROM main.agent_folders;
INSERT INTO main.agent_folders
    SELECT * FROM today.agent_folders WHERE agent_id IN (SELECT id FROM main.agents);
-- Who writes in a group, which bots are stopped there and who answers for who is away.
UPDATE main.group_pages SET writers = (SELECT writers FROM today.group_pages n
    WHERE n.conversation_id = main.group_pages.conversation_id);
INSERT INTO main.group_pages (conversation_id, writers)
    SELECT conversation_id, writers FROM today.group_pages
    WHERE writers IS NOT NULL AND conversation_id IN (SELECT id FROM main.conversations)
    ON CONFLICT (conversation_id) DO UPDATE SET writers = excluded.writers;
UPDATE main.participants SET stopped = n.stopped FROM today.participants n
    WHERE n.conversation_id = main.participants.conversation_id
        AND n.agent_id = main.participants.agent_id;
DELETE FROM main.stand_ins;
INSERT INTO main.stand_ins SELECT * FROM today.stand_ins;
-- Who hears of each bot is as it is today, and a no to a bot that was offered holds.
UPDATE main.agents SET carer = n.carer FROM today.agents n WHERE n.id = main.agents.id;
DELETE FROM main.bot_offers;
INSERT INTO main.bot_offers SELECT * FROM today.bot_offers;
-- A Codex thread keeps what it was allowed when it began.
DELETE FROM main.sessions WHERE engine = 'codex';

-- Who sees each file and the links to them. What was shared stays no wider than it is today.
DELETE FROM main.shelf_links;
INSERT INTO main.shelf_links SELECT * FROM today.shelf_links;
DELETE FROM main.shelf_access;
INSERT INTO main.shelf_access SELECT * FROM today.shelf_access;
UPDATE main.shelf_folders SET owner = coalesce(n.owner, main.shelf_folders.owner)
    FROM today.shelf_folders n WHERE n.id = main.shelf_folders.id;
-- Whoever left since approves nothing: who may change the document does.
UPDATE main.file_approvals SET approver = NULL
    WHERE approver IN (SELECT id FROM main.people WHERE removed_at IS NOT NULL);
DELETE FROM main.common_files WHERE (folder_id, file_id) NOT IN
    (SELECT folder_id, file_id FROM today.common_files);
DELETE FROM main.shelf_places WHERE folder_id IN (SELECT thing_id FROM main.shelf_access)
    AND (person_id, file_id, folder_id) NOT IN
        (SELECT person_id, file_id, folder_id FROM today.shelf_places);

-- A bot at a site is as the person has it today, with what it already spent.
DELETE FROM main.site_desks WHERE agent NOT IN (SELECT agent FROM today.site_desks);
UPDATE main.site_desks SET live = n.live, site = n.site, document = n.document,
        daily_usd = n.daily_usd, token = n.token
    FROM today.site_desks n WHERE n.agent = main.site_desks.agent;
INSERT OR IGNORE INTO main.site_desks
    SELECT * FROM today.site_desks WHERE agent IN (SELECT id FROM main.agents);
DELETE FROM main.site_days;
INSERT INTO main.site_days
    SELECT * FROM today.site_days WHERE agent IN (SELECT agent FROM main.site_desks);
DELETE FROM main.telegram_groups;
INSERT INTO main.telegram_groups SELECT * FROM today.telegram_groups;
DELETE FROM main.tell_calls;
DELETE FROM main.tells;
INSERT INTO main.tells SELECT * FROM today.tells;
INSERT INTO main.tell_calls SELECT * FROM today.tell_calls;
-- The index of the notes is made again from the files.
DELETE FROM main.note_words;
DELETE FROM main.note_links;
DELETE FROM main.note_files;
DELETE FROM main.note_folders;
INSERT INTO main.note_folders SELECT * FROM today.note_folders;
DELETE FROM main.local_ai_dismissed;
INSERT INTO main.local_ai_dismissed SELECT * FROM today.local_ai_dismissed;

DELETE FROM main.app_keys WHERE id NOT IN (SELECT id FROM today.app_keys);
UPDATE main.app_keys SET name = n.name, bots = n.bots, until = n.until
    FROM today.app_keys n WHERE n.id = main.app_keys.id;

DELETE FROM main.secrets WHERE id NOT IN (SELECT id FROM today.secrets);
UPDATE main.secrets SET nonce = n.nonce, value = n.value, tail = n.tail
    FROM today.secrets n WHERE n.id = main.secrets.id;
DELETE FROM main.secret_agents WHERE (secret_id, agent_id) NOT IN
    (SELECT secret_id, agent_id FROM today.secret_agents);

-- What is filled into pages for people: nothing forgotten comes back.
DELETE FROM main.site_passwords WHERE id NOT IN (SELECT id FROM today.site_passwords);
-- Two may have traded names since, and one name of a site is of one password at every step.
UPDATE main.site_passwords SET user = id;
UPDATE main.site_passwords SET site = n.site, user = n.user, nonce = n.nonce, value = n.value,
    changed_at = n.changed_at, code_nonce = n.code_nonce, code_value = n.code_value,
    code_by_mail = n.code_by_mail, code_step = n.code_step, refused = n.refused, called = n.called,
    ask_each = n.ask_each, used_at = n.used_at, used_bot = n.used_bot, used_in = n.used_in
    FROM today.site_passwords n WHERE n.id = main.site_passwords.id;
DELETE FROM main.site_password_agents WHERE (password_id, agent_id) NOT IN
    (SELECT password_id, agent_id FROM today.site_password_agents);
DELETE FROM main.certificates WHERE id NOT IN (SELECT id FROM today.certificates);
UPDATE main.certificates SET name = n.name, holder = n.holder, number = n.number,
    until = n.until, nonce = n.nonce, value = n.value, warned = n.warned,
    changed_at = n.changed_at FROM today.certificates n WHERE n.id = main.certificates.id;
DELETE FROM main.certificate_agents WHERE (certificate_id, agent_id) NOT IN
    (SELECT certificate_id, agent_id FROM today.certificate_agents);
DELETE FROM main.cards WHERE owner NOT IN (SELECT owner FROM today.cards);
UPDATE main.cards SET holder = n.holder, expiry = n.expiry, tail = n.tail, nonce = n.nonce,
    value = n.value, currency = n.currency, each_limit = n.each_limit, day_limit = n.day_limit
    FROM today.cards n WHERE n.owner = main.cards.owner;
-- What was paid today still counts, and a word once hidden stays hidden.
DELETE FROM main.card_spending;
INSERT INTO main.card_spending SELECT * FROM today.card_spending;
DELETE FROM main.pay_alone_spending;
INSERT INTO main.pay_alone_spending
    SELECT * FROM today.pay_alone_spending WHERE agent_id IN (SELECT id FROM main.agents);
-- No bot goes back to paying alone, and no code of a card comes back: the person turns it on.
DELETE FROM main.pay_alone;
DELETE FROM main.hidden_words;
INSERT INTO main.hidden_words SELECT * FROM today.hidden_words;
DELETE FROM main.personal_data WHERE owner NOT IN (SELECT owner FROM today.personal_data);
UPDATE main.personal_data SET data = n.data
    FROM today.personal_data n WHERE n.owner = main.personal_data.owner;
DELETE FROM main.personal_data_sites WHERE (owner, site) NOT IN
    (SELECT owner, site FROM today.personal_data_sites);

-- What the folders of the browser are signed in to, and what was opened in it, are of this
-- machine as it is today.
DELETE FROM main.browser_logins;
INSERT INTO main.browser_logins SELECT * FROM today.browser_logins;
DELETE FROM main.browser_visits;
INSERT INTO main.browser_visits SELECT * FROM today.browser_visits;

-- The profiles of the browser: whose they are, who is private and where each goes out by.
DELETE FROM main.browser_profiles WHERE id NOT IN (SELECT id FROM today.browser_profiles);
UPDATE main.browser_profiles SET owner = n.owner, private = n.private, proxy = n.proxy,
    proxy_user = n.proxy_user, proxy_local = n.proxy_local, nonce = n.nonce, value = n.value,
    home = n.home, home_name = n.home_name, home_or_here = n.home_or_here
    FROM today.browser_profiles n WHERE n.id = main.browser_profiles.id;
DELETE FROM main.browser_profile_agents;
INSERT INTO main.browser_profile_agents SELECT * FROM today.browser_profile_agents
    WHERE agent_id IN (SELECT id FROM main.agents)
    AND profile_id IN (SELECT id FROM main.browser_profiles);

DELETE FROM main.connectors WHERE id NOT IN (SELECT id FROM today.connectors);
UPDATE main.connectors SET nonce = n.nonce, value = n.value, enabled = n.enabled
    FROM today.connectors n WHERE n.id = main.connectors.id;
DELETE FROM main.agent_connectors WHERE (agent_id, connector_id) NOT IN
    (SELECT agent_id, connector_id FROM today.agent_connectors);
UPDATE main.agent_connectors SET level = n.level FROM today.agent_connectors n
    WHERE n.agent_id = main.agent_connectors.agent_id
        AND n.connector_id = main.agent_connectors.connector_id;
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
-- The forms of flows: a link turned off or made again stays so, and none is turned back on.
UPDATE main.flow_forms SET receiving = 0, token = NULL, token_nonce = NULL, token_sealed = NULL
    WHERE flow_id NOT IN (SELECT flow_id FROM today.flow_forms);
UPDATE main.flow_forms SET person_id = n.person_id, receiving = n.receiving,
        per_day = n.per_day, token = n.token, token_nonce = n.token_nonce,
        token_sealed = n.token_sealed
    FROM today.flow_forms n WHERE n.flow_id = main.flow_forms.flow_id;
DELETE FROM main.calendar_feeds WHERE hash NOT IN (SELECT hash FROM today.calendar_feeds);
DELETE FROM main.calendar_sources WHERE id NOT IN (SELECT id FROM today.calendar_sources);
-- Whether it signs in with Google goes with what it keeps of a password.
UPDATE main.calendar_sources SET password_nonce = n.password_nonce, password = n.password,
        google = n.google
    FROM today.calendar_sources n WHERE n.id = main.calendar_sources.id;
DELETE FROM main.mail_accounts WHERE id NOT IN (SELECT id FROM today.mail_accounts);
UPDATE main.mail_accounts SET password_nonce = n.password_nonce, password = n.password,
        google = n.google, microsoft = n.microsoft
    FROM today.mail_accounts n WHERE n.id = main.mail_accounts.id;
DELETE FROM main.app_logins WHERE (person_id, provider, email) NOT IN
    (SELECT person_id, provider, email FROM today.app_logins);
UPDATE main.app_logins SET nonce = n.nonce, value = n.value
    FROM today.app_logins n WHERE n.person_id = main.app_logins.person_id
        AND n.provider = main.app_logins.provider AND n.email = main.app_logins.email;
-- What was registered at a service, and which bots use a password vault.
DELETE FROM main.registrations WHERE (provider, owner) NOT IN
    (SELECT provider, owner FROM today.registrations);
UPDATE main.registrations SET shown = n.shown, agents = n.agents, nonce = n.nonce, value = n.value
    FROM today.registrations n
    WHERE n.provider = main.registrations.provider AND n.owner = main.registrations.owner;

UPDATE main.routines SET secret_nonce = NULL, secret = NULL
    WHERE id NOT IN (SELECT id FROM today.routines);
UPDATE main.routines SET secret_nonce = n.secret_nonce, secret = n.secret
    FROM today.routines n WHERE n.id = main.routines.id;
UPDATE main.automations SET secret_nonce = NULL, secret = NULL
    WHERE id NOT IN (SELECT id FROM today.automations);
UPDATE main.automations SET secret_nonce = n.secret_nonce, secret = n.secret
    FROM today.automations n WHERE n.id = main.automations.id;

-- A yes for good taken back stays taken back, no code of a chat comes back, no e-mail about a
-- wait is sent again, and how long one is asked for and told by e-mail stay as today.
UPDATE main.approvals SET mailed = 1
    WHERE id IN (SELECT id FROM today.approvals WHERE mailed) AND NOT mailed;
UPDATE main.approvals SET revoked = 1 WHERE answer = 'always' AND NOT revoked
    AND id NOT IN (SELECT id FROM today.approvals WHERE answer = 'always' AND NOT revoked);
DELETE FROM main.chat_codes;
DELETE FROM main.request_waits;
INSERT INTO main.request_waits
    SELECT * FROM today.request_waits WHERE person_id IN (SELECT id FROM main.people);
-- Last, as what was put back above dated its leaves again.
DELETE FROM main.standing;
INSERT INTO main.standing SELECT * FROM today.standing;
";

impl Store {
    /// What is newer than `at`.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn said_since(&self, at: i64) -> Result<Since, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT count(*) FILTER (WHERE message), count(*) FILTER (WHERE NOT message),
                    min(at)
                FROM (SELECT at, 1 AS message FROM messages WHERE at > ?1
                    UNION ALL SELECT at, 0 FROM attachments WHERE at > ?1)";
            Ok(connection.query_row(sql, [at], |row| {
                Ok(Since {
                    messages: row.get(0)?,
                    files: row.get(1)?,
                    first: row.get(2)?,
                })
            })?)
        })
        .await
    }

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
        put_over(&built, database, files, copies, now)?;
        backup::bring_back_attached(database, files, copies)
    })();
    backup::remove_database(&built)?;
    went?;
    backup::prune(copies)
}

/// Puts in the place of a database found damaged what the changes kept since the last copy make
/// of it, which reaches further than the copy does. No server may be using the database.
///
/// # Errors
///
/// Fails, leaving the database as it was, when the changes kept are older than the last copy or
/// do not make a whole database.
pub fn go_back_damaged(
    database: &Path,
    files: &Path,
    copies: &Path,
    now: i64,
) -> Result<(), StoreError> {
    let folder = moments_folder(copies);
    let copied = backups(copies)?.last().map(|copy| copy.at);
    if moments(&folder)?.last().copied() < copied {
        return Err(StoreError::NotFound("moment"));
    }
    let built = with_suffix(database, ".going-back");
    backup::remove_database(&built)?;
    let went = (|| {
        if !rebuild(&folder, now, &built)? {
            return Err(StoreError::NotFound("moment"));
        }
        backup::restore(database, files, &built, now)?;
        backup::bring_back_attached(database, files, copies)
    })();
    backup::remove_database(&built)?;
    went
}

/// Goes back to `opened`, a copy the person brought, whose attachments are beside it. On a server
/// where nothing was said yet, what the copy says of who may get in comes with it: it is how a
/// server begins again. No server may be using the database.
///
/// # Errors
///
/// Fails, leaving the database as it was, when the copy is damaged or of a newer version, the
/// disk is full or a server holds the database.
pub fn go_back_to(
    database: &Path,
    files: &Path,
    copies: &Path,
    opened: &Path,
    now: i64,
) -> Result<(), StoreError> {
    backup::check(opened)?;
    put_over(opened, database, files, copies, now)?;
    backup::prune(copies)
}

/// Keeps a copy of now, then puts `built` in the place of the database.
fn put_over(
    built: &Path,
    database: &Path,
    files: &Path,
    copies: &Path,
    now: i64,
) -> Result<(), StoreError> {
    backup::back_up_before(database, files, copies, now)?;
    if holds_nothing(database)? {
        let mut connection = Connection::open(built)?;
        schema::migrate(&mut connection)?;
        connection.execute_batch(NOBODY_IN)?;
        schema::migrate(&mut Connection::open(database)?)?;
        attach_today(&connection, database)?;
        connection.execute_batch(SENDS_AS_TODAY)?;
    } else {
        keep_today(built, database, now)?;
    }
    backup::restore(database, files, built, now)?;
    Ok(())
}

/// Whether nothing was said here yet, and nobody but the owner is here.
fn holds_nothing(database: &Path) -> Result<bool, StoreError> {
    let connection = Connection::open(database)?;
    let sql = "SELECT NOT EXISTS (SELECT 1 FROM messages)
        AND (SELECT count(*) FROM people WHERE removed_at IS NULL) < 2";
    Ok(connection.query_row(sql, [], |row| row.get(0))?)
}

fn attach_today(connection: &Connection, today: &Path) -> Result<(), StoreError> {
    let today = today
        .to_str()
        .ok_or_else(|| std::io::Error::other("the folder has no name in UTF-8"))?;
    connection.execute("ATTACH DATABASE ?1 AS today", params![today])?;
    Ok(())
}

/// Brings the rebuilt database up to date and lays over it what today has to say about who and
/// what may get in.
fn keep_today(built: &Path, today: &Path, now: i64) -> Result<(), StoreError> {
    schema::migrate(&mut Connection::open(today)?)?;
    let mut connection = Connection::open(built)?;
    schema::migrate(&mut connection)?;
    connection.execute_batch("PRAGMA foreign_keys = ON; PRAGMA secure_delete = ON")?;
    attach_today(&connection, today)?;
    let transaction = connection.transaction()?;
    transaction.execute_batch(NOBODY_IN)?;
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
    // What an account erased since had then does not come back with it.
    for person in departures::erased(&transaction)? {
        departures::erase(&transaction, &person, now)?;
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

#[cfg(test)]
mod tests {
    use std::{collections::HashSet, path::PathBuf};

    use anyhow::{Result, ensure};

    use super::*;

    const BOTS: &str = "INSERT INTO agents
        (id, name, role, instructions, engine, model, shape, color, autonomy, created_at)
        VALUES ('a', 'Nina', '', '', 'claude', 'm', 'leaf', 'blue', 'ask', 1),
            ('b', 'Rui', '', '', 'claude', 'm', 'arch', 'blue', 'ask', 1);";

    /// A database of `folder` with two bots and these rows.
    fn database(folder: &Path, name: &str, rows: &str) -> Result<PathBuf> {
        let path = folder.join(name);
        let mut connection = Connection::open(&path)?;
        schema::migrate(&mut connection)?;
        connection.execute_batch(BOTS)?;
        connection.execute_batch(rows)?;
        Ok(path)
    }

    fn lines(connection: &Connection, sql: &str) -> Result<Vec<String>> {
        let mut query = connection.prepare(sql)?;
        let found = query.query_map([], |row| row.get(0))?;
        Ok(found.collect::<rusqlite::Result<_>>()?)
    }

    #[test]
    fn where_an_empty_server_sends_its_copies_stays_when_another_database_comes() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let brought = database(
            folder.path(),
            "brought.db",
            "UPDATE elsewhere SET sends = 1, address = 'https://antigo.test';",
        )?;
        let today = folder.path().join("today.db");
        let mut connection = Connection::open(&today)?;
        schema::migrate(&mut connection)?;
        connection.execute_batch(
            "UPDATE elsewhere SET sends = 1, address = 'https://casa.test', to_name = 'casa';
            INSERT INTO copy_servers (name, key) VALUES ('casa', 'k');",
        )?;
        drop(connection);
        let (files, copies) = (folder.path().join("files"), folder.path().join("copies"));

        go_back_to(&today, &files, &copies, &brought, 1)?;

        let connection = Connection::open(&today)?;
        let sql = "SELECT address || ' ' || to_name FROM elsewhere
            UNION ALL SELECT key FROM copy_servers";
        ensure!(lines(&connection, sql)? == ["https://casa.test casa", "k"]);
        Ok(())
    }

    #[test]
    fn going_back_brings_no_password_card_or_detail_taken_since() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let then = database(
            folder.path(),
            "then.db",
            "INSERT INTO site_passwords (id, owner, site, user, nonce, value, changed_at)
                VALUES ('kept', 'owner', 'https://loja.test', 'ana', x'01', x'01', 1),
                    ('changed', 'owner', 'https://loja.test', 'bia', x'02', x'02', 1),
                    ('forgotten', 'owner', 'https://clube.test', 'ana', x'03', x'03', 1);
            INSERT INTO site_password_agents (password_id, agent_id)
                VALUES ('kept', 'a'), ('kept', 'b'), ('changed', 'a'), ('forgotten', 'a');
            INSERT INTO cards (owner, holder, expiry, tail, nonce, value)
                VALUES ('owner', 'Ana', '01/30', '1111', x'01', x'01'),
                    ('guest', 'Bia', '01/30', '3333', x'03', x'03');
            INSERT INTO personal_data (owner, data) VALUES ('owner', 'old'), ('guest', 'hers');
            INSERT INTO personal_data_sites (owner, site)
                VALUES ('owner', 'https://loja.test'), ('owner', 'https://clube.test');
            INSERT INTO pay_alone (agent_id, person, each_limit, day_limit, currency, sites)
                VALUES ('a', 'owner', 1, 1, 'BRL', '[]');",
        )?;
        // Since then: one forgotten, two that traded names, a bot that lost one and another
        // that was given one, and a new password.
        let today = database(
            folder.path(),
            "today.db",
            "INSERT INTO site_passwords (id, owner, site, user, nonce, value, changed_at)
                VALUES ('kept', 'owner', 'https://loja.test', 'bia', x'01', x'01', 2),
                    ('changed', 'owner', 'https://loja.test', 'ana', x'09', x'09', 5),
                    ('added', 'owner', 'https://novo.test', 'ana', x'04', x'04', 6);
            INSERT INTO site_password_agents (password_id, agent_id)
                VALUES ('kept', 'a'), ('changed', 'a'), ('changed', 'b'), ('added', 'a');
            INSERT INTO cards (owner, holder, expiry, tail, nonce, value)
                VALUES ('owner', 'Ana', '02/31', '2222', x'02', x'02');
            INSERT INTO personal_data (owner, data) VALUES ('owner', 'new');
            INSERT INTO personal_data_sites (owner, site) VALUES ('owner', 'https://loja.test');",
        )?;

        keep_today(&then, &today, 9)?;

        let went = Connection::open(&then)?;
        let sql = "SELECT id || ' ' || user || ' ' || hex(value) FROM site_passwords ORDER BY id";
        assert_eq!(lines(&went, sql)?, ["changed ana 09", "kept bia 01"]);
        let sql = "SELECT password_id || ' ' || agent_id FROM site_password_agents ORDER BY 1";
        assert_eq!(lines(&went, sql)?, ["changed a", "kept a"]);
        let sql = "SELECT owner || ' ' || tail || ' ' || hex(value) FROM cards";
        assert_eq!(lines(&went, sql)?, ["owner 2222 02"]);
        let sql = "SELECT owner || ' ' || data FROM personal_data";
        assert_eq!(lines(&went, sql)?, ["owner new"]);
        let sql = "SELECT site FROM personal_data_sites";
        assert_eq!(lines(&went, sql)?, ["https://loja.test"]);
        let sql = "SELECT agent_id FROM pay_alone";
        assert!(lines(&went, sql)?.is_empty());
        Ok(())
    }

    /// A migration that brings a secret has to say what going back does with it.
    #[test]
    fn every_table_with_a_secret_is_named_in_what_stays_as_today() -> Result<()> {
        let connection = schema::upgraded(0, "")?;
        let sql = "SELECT t.name, c.name FROM sqlite_schema t
            JOIN pragma_table_info(t.name) c WHERE t.type = 'table'";
        let mut query = connection.prepare(sql)?;
        let columns = query
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<rusqlite::Result<Vec<(String, String)>>>()?;
        let apart = |c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.');
        let said = [NOBODY_IN, AS_TODAY];
        let named: HashSet<&str> = said.iter().flat_map(|sql| sql.split(apart)).collect();
        let secrets: Vec<_> = columns
            .iter()
            .filter(|(_, column)| {
                let kind = column.rsplit('_').next();
                matches!(kind, Some("nonce" | "hash" | "token" | "password"))
            })
            .collect();
        ensure!(!secrets.is_empty(), "no secret was seen");
        let forgotten: Vec<_> = secrets
            .iter()
            .filter(|(table, _)| !named.contains(format!("main.{table}").as_str()))
            .collect();
        ensure!(forgotten.is_empty(), "not in AS_TODAY: {forgotten:?}");
        Ok(())
    }
}
