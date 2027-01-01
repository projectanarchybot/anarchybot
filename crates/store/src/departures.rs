//! A person who erases their own account: asked for, given days to come back, and then carried
//! out. What is theirs goes, what they said or did among others stays without their name, and
//! what is shared passes to the owner of the server.
//!
//! [`GONE`] and the two lists of the test below say it of every column that names a person, and
//! that test reads the schema and fails on one that nobody decided.

use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    BrowserId, ConversationId, ItemId, PersonId, Role, RoutineId, Store, StoreError, browsers,
    conversations, items, moving::column, people,
};

const DAY: i64 = 24 * 60 * 60 * 1000;
/// How long an account that asked to be erased waits, and can be had back.
pub const DAYS_TO_RETURN: i64 = 7;

/// Rows that are the person's alone, by the column that says so: they are deleted.
const GONE: &[(&str, &str)] = &[
    ("adjustments", "person"),
    ("agent_people", "person_id"),
    ("answer_reports", "person"),
    ("answer_sources", "owner"),
    ("apart_answers", "person_id"),
    ("app_keys", "person_id"),
    ("app_logins", "person_id"),
    ("arrangement", "person"),
    ("automations", "person_id"),
    ("away", "person_id"),
    ("background_photos", "person"),
    ("backgrounds", "person"),
    ("bin", "person"),
    ("bin", "owner"),
    ("board_line", "person"),
    ("bot_folders", "person"),
    ("bot_offers", "person_id"),
    ("bot_trial_rounds", "person_id"),
    ("bot_trials", "person_id"),
    ("browser_profiles", "owner"),
    ("browser_taught", "owner"),
    ("browser_visits", "person"),
    ("browsers", "person_id"),
    ("calendar_feeds", "person_id"),
    ("calendar_invites", "person_id"),
    ("calendar_sources", "person_id"),
    ("card_spending", "owner"),
    ("cards", "owner"),
    ("certificates", "owner"),
    ("chat_awaiting", "person_id"),
    ("chat_codes", "person_id"),
    ("chats", "person_id"),
    ("clash_looks", "person_id"),
    ("clashes_told", "person_id"),
    ("connectors", "owner"),
    ("conversation_folders", "owner"),
    ("corrected_summaries", "person"),
    ("deeds", "person"),
    ("event_log", "owner"),
    ("favourites", "person"),
    ("first_steps_closed", "person"),
    ("flow_batches", "person_id"),
    ("flow_forms", "person_id"),
    ("free_busy", "owner_id"),
    ("free_busy", "viewer_id"),
    ("held_notices", "person"),
    ("hidden_bots", "person"),
    ("hidden_models", "person"),
    ("hidden_words", "owner"),
    ("item_changes", "owner"),
    ("kept_servers", "person"),
    ("learning_days", "person"),
    ("learning_marks", "person"),
    ("left_waiting", "person"),
    ("lessons", "person"),
    ("list_folder_items", "person"),
    ("list_folders", "person"),
    ("mail_accounts", "person_id"),
    ("mail_drafts", "person_id"),
    ("mail_rules", "person_id"),
    ("memory_findings", "owner"),
    ("memory_notes", "owner"),
    ("memory_pages", "owner"),
    ("memory_proposals", "owner"),
    ("memory_tidying", "person"),
    ("mutes", "person"),
    ("note_files", "person"),
    ("note_folders", "person"),
    ("notings", "person_id"),
    ("offer_refusals", "person_id"),
    ("offering", "person_id"),
    ("offers", "person_id"),
    ("old_conversations", "person"),
    ("page_pictures", "person"),
    ("pages", "owner"),
    ("pay_alone", "person"),
    ("pay_alone_spending", "person"),
    ("person_limits", "person"),
    ("person_photos", "person"),
    ("personal_data", "owner"),
    ("personal_data_sites", "owner"),
    ("phone_notices", "person_id"),
    ("pins", "person_id"),
    ("places", "person_id"),
    ("preferences", "person_id"),
    ("reactions", "person"),
    ("read_marks", "person_id"),
    ("redone", "owner"),
    ("registrations", "owner"),
    ("reports_out", "person"),
    ("reports_out_days", "person"),
    ("request_waits", "person_id"),
    ("routines", "person_id"),
    ("routines", "owner"),
    ("rules", "person"),
    ("scheduled", "person"),
    ("service_offers", "person_id"),
    ("sessions", "asker"),
    ("shelf_access", "person_id"),
    ("shelf_links", "person_id"),
    ("shelf_marks", "person_id"),
    ("shelf_places", "person_id"),
    ("site_desks", "person"),
    ("site_passwords", "owner"),
    ("skill_examples", "owner"),
    ("skill_proposals", "owner"),
    ("stand_ins", "person_id"),
    ("telegram_groups", "person"),
    ("tell_calls", "person"),
    ("tells", "person"),
    ("unread_notices", "person"),
    ("uploads", "person_id"),
    ("waits", "person_id"),
];

/// An account that is to be erased.
#[derive(Debug, PartialEq, Eq)]
pub struct Departure {
    /// The day it goes.
    pub at: i64,
    /// The browsers of the person, which are held to reading until then.
    pub browsers: Vec<BrowserId>,
    /// Who else is told: the owner of the server, and who was let into a folder of theirs.
    pub told: Vec<PersonId>,
}

/// An account that was kept after all.
#[derive(Debug, PartialEq, Eq)]
pub struct Stayed {
    /// To be put back on the clock.
    pub routines: Vec<RoutineId>,
    pub role: Role,
    pub browsers: Vec<BrowserId>,
}

/// What is left to do outside the database.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Departed {
    /// The browsers that were in, to be shut.
    pub browsers: Vec<BrowserId>,
}

impl Store {
    /// Has the account of `person` erased [`DAYS_TO_RETURN`] days after `at`. Until then what
    /// runs by itself for them stands still and their own bots are paused.
    ///
    /// # Errors
    ///
    /// Fails for the owner of the server, a guest or someone who already left.
    pub async fn ask_to_leave(&self, person: PersonId, at: i64) -> Result<Departure, StoreError> {
        let leaves = at + DAYS_TO_RETURN * DAY;
        let change = move |connection: &Connection| {
            let sql = "UPDATE people SET leaves_at = ?2 WHERE id = ?1 AND role <> 'owner'
                AND removed_at IS NULL AND guest_of IS NULL AND leaves_at IS NULL";
            people::found(connection.execute(sql, params![person, leaves])?, "person")?;
            for sql in [
                "UPDATE routines SET stopped_leaving = 1, enabled = 0, next_at = NULL
                    WHERE person_id = ?1 AND enabled",
                "UPDATE automations SET stopped_leaving = 1, enabled = 0
                    WHERE person_id = ?1 AND enabled",
                "UPDATE site_desks SET stopped_leaving = 1, live = 0 WHERE person = ?1 AND live",
                "UPDATE flow_forms SET stopped_leaving = 1, receiving = 0
                    WHERE person_id = ?1 AND receiving",
            ] {
                connection.execute(sql, [&person])?;
            }
            // A bot that only they use stands still; one of the house goes on for the house, and
            // one they had paused themselves keeps their pause.
            let sql = "UPDATE agents SET paused_until = ?2 WHERE owner = ?1 AND audience = 'mine'
                AND removed_at IS NULL AND ifnull(paused_until, 0) <= ?3";
            connection.execute(sql, params![person, leaves, at])?;
            let sql = "SELECT id FROM people WHERE role = 'owner' UNION
                SELECT a.person_id FROM shelf_access a
                    JOIN shelf_folders f ON f.id = a.thing_id
                    JOIN people p ON p.id = a.person_id
                    WHERE f.person_id = ?1 AND a.person_id <> ?1 AND p.removed_at IS NULL";
            let told = connection
                .prepare(sql)?
                .query_map([&person], |row| row.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            Ok(Departure {
                at: leaves,
                browsers: browsers::of(connection, &person)?,
                told,
            })
        };
        self.writer.write(change).await
    }

    /// Keeps the account after all.
    ///
    /// # Errors
    ///
    /// Fails when the account was not to be erased.
    pub async fn stay(&self, person: PersonId) -> Result<Stayed, StoreError> {
        let change = move |connection: &Connection| {
            // The bots first: the day that says which pauses are of the leaving is cleared below.
            let sql = "UPDATE agents SET paused_until = NULL WHERE owner = ?1 AND audience = 'mine'
                AND paused_until = (SELECT leaves_at FROM people WHERE id = ?1)";
            connection.execute(sql, [&person])?;
            let sql = "UPDATE people SET leaves_at = NULL
                WHERE id = ?1 AND leaves_at IS NOT NULL AND removed_at IS NULL";
            people::found(connection.execute(sql, [&person])?, "person")?;
            let routines = connection
                .prepare(
                    "UPDATE routines SET stopped_leaving = 0, enabled = 1
                        WHERE person_id = ?1 AND stopped_leaving RETURNING id",
                )?
                .query_map([&person], |row| row.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            for sql in [
                "UPDATE automations SET stopped_leaving = 0, enabled = 1
                    WHERE person_id = ?1 AND stopped_leaving",
                "UPDATE site_desks SET stopped_leaving = 0, live = 1
                    WHERE person = ?1 AND stopped_leaving",
                "UPDATE flow_forms SET stopped_leaving = 0, receiving = 1
                    WHERE person_id = ?1 AND stopped_leaving",
            ] {
                connection.execute(sql, [&person])?;
            }
            let sql = "SELECT role FROM people WHERE id = ?1";
            let role = connection.query_row(sql, [&person], |row| row.get(0))?;
            Ok(Stayed {
                routines,
                role,
                browsers: browsers::of(connection, &person)?,
            })
        };
        self.writer.write(change).await
    }

    /// When the account of `person` is to be erased, when it is.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn leaves_at(&self, person: PersonId) -> Result<Option<i64>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT leaves_at FROM people WHERE id = ?1 AND removed_at IS NULL";
            let found = connection
                .prepare_cached(sql)?
                .query_row([&person], |row| row.get(0))
                .optional()?;
            Ok(found.flatten())
        })
        .await
    }

    /// Whose days to come back are over at `now`.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn due_to_leave(&self, now: i64) -> Result<Vec<PersonId>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT id FROM people WHERE leaves_at <= ?1 AND removed_at IS NULL";
            let due = connection
                .prepare_cached(sql)?
                .query_map([now], |row| row.get(0))?
                .collect::<Result<_, _>>()?;
            Ok(due)
        })
        .await
    }

    /// The conversations that are the person's alone.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn conversations_owned(
        &self,
        person: PersonId,
    ) -> Result<Vec<ConversationId>, StoreError> {
        self.read(move |connection| Ok(owned(connection, &person)?))
            .await
    }

    /// Erases the account of `person`, who asked and did not come back.
    ///
    /// # Errors
    ///
    /// Fails when there is no such person, or the database cannot be written.
    pub async fn erase_person(&self, person: PersonId, at: i64) -> Result<Departed, StoreError> {
        let change = move |connection: &Connection| {
            let browsers = people::take_out(connection, &person, at)?;
            erase(connection, &person, at)?;
            Ok(Departed { browsers })
        };
        self.writer.write(change).await
    }
}

fn owned(connection: &Connection, person: &PersonId) -> rusqlite::Result<Vec<ConversationId>> {
    connection
        .prepare("SELECT id FROM conversations WHERE owner = ?1")?
        .query_map([person], |row| row.get(0))?
        .collect()
}

/// Takes what is the person's out of the database, and their name off what stays. Also done to a
/// copy of before that is brought back.
pub(crate) fn erase(connection: &Connection, person: &PersonId, at: i64) -> Result<(), StoreError> {
    for conversation in owned(connection, person)? {
        conversations::remove(connection, &conversation, at)?;
    }
    let things: Vec<ItemId> = connection
        .prepare("SELECT id FROM items WHERE owner = ?1")?
        .query_map([person], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for thing in things {
        items::delete_item(connection, &thing)?;
    }
    // A folder of theirs that others were let into stays with them, and so does a bot.
    for sql in [
        "UPDATE shelf_folders SET person_id = 'owner' WHERE person_id = ?1 AND id IN
            (SELECT thing_id FROM shelf_access WHERE person_id IS NOT ?1)",
        "DELETE FROM shelf_folders WHERE person_id = ?1",
        "UPDATE shelf_folders SET owner = 'owner' WHERE owner = ?1",
        "UPDATE agents SET removed_at = ?2 WHERE owner = ?1 AND audience = 'mine'
            AND removed_at IS NULL",
        "UPDATE agents SET owner = NULL, paused_until = NULL WHERE owner = ?1",
    ] {
        let values: &[&dyn rusqlite::ToSql] = match sql.contains("?2") {
            true => &[person, &at],
            false => &[person],
        };
        connection.execute(sql, values)?;
    }
    for (table, column) in GONE {
        let sql = format!("DELETE FROM {table} WHERE {column} = ?1");
        connection.execute(&sql, [person])?;
    }
    let sql = "UPDATE people SET name = '', color = NULL, zone = NULL, fixed_zone = NULL,
            quiet = NULL, silent_until = NULL, audio_days = NULL, leaves_at = NULL,
            erased_at = ?2
        WHERE id = ?1";
    connection.execute(sql, params![person, at])?;
    Ok(())
}

/// Who erased their account, as the database of today says.
pub(crate) fn erased(connection: &Connection) -> rusqlite::Result<Vec<PersonId>> {
    column(
        connection,
        "SELECT id FROM today.people WHERE erased_at IS NOT NULL",
    )
}

#[cfg(test)]
mod tests {
    use anyhow::Result;

    use super::*;

    /// Rows that stay with the others, and only say who by an id whose name is taken: what was
    /// written, answered and done in front of the house.
    const UNNAMED: &[(&str, &str)] = &[
        ("approvals", "person_id"),
        ("calls", "person_id"),
        ("entries", "person_id"),
        ("entries", "done_by"),
        ("flow_versions", "person_id"),
        ("group_facts", "person_id"),
        ("item_changes", "author"),
        ("items", "made_by"),
        ("items", "author"),
        ("kept_results", "asker"),
        ("meeting_points", "person_id"),
        ("meetings", "person_id"),
        ("messages", "person_id"),
        ("routine_runs", "asker"),
        ("shelf_changes", "person_id"),
        ("site_says", "who"),
        ("turns", "asker"),
    ];

    /// What goes by a rule of its own in [`erase`]: what is shared passes to the owner of the server,
    /// and the rest goes as it goes elsewhere, with what hangs from it.
    const PASSED: &[(&str, &str)] = &[
        ("agents", "owner"),
        ("ballots", "person"),
        ("conversations", "owner"),
        ("items", "owner"),
        ("shelf_folders", "person_id"),
        ("shelf_folders", "owner"),
        ("stand_ins", "delegate_id"),
    ];
    use crate::schema::migrate;

    /// How a column that names a person is called.
    const NAMES_A_PERSON: [&str; 9] = [
        "person",
        "person_id",
        "owner",
        "owner_id",
        "viewer_id",
        "delegate_id",
        "author",
        "asker",
        "done_by",
    ];
    /// Columns named otherwise that hold a person, and ones named so that hold none.
    const ALSO: [&str; 3] = ["items.made_by", "site_says.who", "connectors.owner"];

    #[test]
    fn every_column_that_names_a_person_was_decided() -> Result<()> {
        let mut connection = Connection::open_in_memory()?;
        migrate(&mut connection)?;

        let mut found = column::<String>(
            &connection,
            &format!(
                "SELECT m.name || '.' || c.name FROM pragma_table_list AS m,
                     pragma_table_info(m.name) AS c
                 WHERE m.type = 'table' AND m.schema = 'main' AND m.name NOT LIKE 'sqlite%'
                     AND c.name IN ('{}')",
                NAMES_A_PERSON.join("', '")
            ),
        )?;
        found.extend(ALSO.map(str::to_owned));
        found.sort_unstable();
        found.dedup();

        let mut decided: Vec<String> = [GONE, UNNAMED, PASSED]
            .concat()
            .iter()
            .map(|(table, column)| format!("{table}.{column}"))
            .collect();
        decided.sort_unstable();
        decided.dedup();
        assert_eq!(
            found, decided,
            "a column that names a person: say in `GONE`, `UNNAMED` or `PASSED` what becomes of \
             its rows when they erase their account"
        );
        Ok(())
    }

    #[test]
    fn every_statement_of_what_goes_runs() -> Result<()> {
        let mut connection = Connection::open_in_memory()?;
        migrate(&mut connection)?;
        connection.execute(
            "INSERT INTO people (id, name, role, joined_at, seen_at)
             VALUES ('p', 'Bia', 'member', 1, 1)",
            [],
        )?;

        erase(&connection, &"p".parse()?, 10)?;

        let left: String =
            connection.query_row("SELECT name FROM people WHERE id = 'p'", [], |row| {
                row.get(0)
            })?;
        assert_eq!(left, "");
        Ok(())
    }
}
