use rusqlite::Connection;

use crate::StoreError;

/// Never change one that was released: add another.
const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/001_start.sql"),
    include_str!("../migrations/002_permissions.sql"),
    include_str!("../migrations/003_accounts.sql"),
    include_str!("../migrations/004_files.sql"),
    include_str!("../migrations/005_connectors.sql"),
    include_str!("../migrations/006_loose_ends.sql"),
    include_str!("../migrations/007_search.sql"),
    include_str!("../migrations/008_routines.sql"),
    include_str!("../migrations/009_conversations.sql"),
    include_str!("../migrations/010_steering.sql"),
    include_str!("../migrations/011_memory.sql"),
    include_str!("../migrations/012_terminal.sql"),
    include_str!("../migrations/013_notices.sql"),
    include_str!("../migrations/014_team.sql"),
    include_str!("../migrations/015_accounts.sql"),
    include_str!("../migrations/016_skills.sql"),
    include_str!("../migrations/017_browser.sql"),
    include_str!("../migrations/018_oauth.sql"),
    include_str!("../migrations/019_people.sql"),
    include_str!("../migrations/020_flows.sql"),
    include_str!("../migrations/021_casa.sql"),
    include_str!("../migrations/022_items.sql"),
    include_str!("../migrations/023_automations.sql"),
    include_str!("../migrations/024_bodies.sql"),
    include_str!("../migrations/025_paths.sql"),
    include_str!("../migrations/026_calendar.sql"),
    include_str!("../migrations/028_mail.sql"),
    include_str!("../migrations/029_waits.sql"),
    include_str!("../migrations/030_limits.sql"),
    include_str!("../migrations/031_firm.sql"),
    include_str!("../migrations/032_mail_drafts.sql"),
    include_str!("../migrations/033_cost.sql"),
    include_str!("../migrations/034_voice.sql"),
    include_str!("../migrations/035_memory.sql"),
    include_str!("../migrations/036_spent.sql"),
    include_str!("../migrations/037_adjustments.sql"),
    include_str!("../migrations/039_calls.sql"),
    include_str!("../migrations/038_arrangement.sql"),
    include_str!("../migrations/041_long.sql"),
    include_str!("../migrations/045_pages.sql"),
    include_str!("../migrations/040_tools.sql"),
    include_str!("../migrations/043_chats.sql"),
    include_str!("../migrations/046_general.sql"),
    include_str!("../migrations/047_watches.sql"),
    include_str!("../migrations/048_sources.sql"),
    include_str!("../migrations/052_trust.sql"),
    include_str!("../migrations/059_care.sql"),
    include_str!("../migrations/042_sites.sql"),
    include_str!("../migrations/049_conversation.sql"),
    include_str!("../migrations/051_care.sql"),
    include_str!("../migrations/066_first.sql"),
    include_str!("../migrations/053_pictures_of_requests.sql"),
    include_str!("../migrations/058_people.sql"),
    include_str!("../migrations/057_contacts.sql"),
    include_str!("../migrations/062_meetings.sql"),
    include_str!("../migrations/068_each_time.sql"),
    include_str!("../migrations/056_shelf.sql"),
    include_str!("../migrations/067_inside.sql"),
    include_str!("../migrations/061_calls.sql"),
    include_str!("../migrations/069_kept_servers.sql"),
    include_str!("../migrations/070_step_page.sql"),
    include_str!("../migrations/055_browser.sql"),
    include_str!("../migrations/065_teams.sql"),
    include_str!("../migrations/060_noting.sql"),
    include_str!("../migrations/054_offers.sql"),
    include_str!("../migrations/064_talking.sql"),
    include_str!("../migrations/076_leftovers.sql"),
    include_str!("../migrations/063_extension.sql"),
    include_str!("../migrations/072_recipes.sql"),
    include_str!("../migrations/073_flows_together.sql"),
    include_str!("../migrations/074_parts.sql"),
    include_str!("../migrations/078_keyed.sql"),
    include_str!("../migrations/075_flow_forms.sql"),
    include_str!("../migrations/077_codes.sql"),
    include_str!("../migrations/081_noticing.sql"),
    include_str!("../migrations/080_recall.sql"),
    include_str!("../migrations/084_clashes.sql"),
    include_str!("../migrations/088_proofs.sql"),
    include_str!("../migrations/082_automations_more.sql"),
    include_str!("../migrations/106_usage_map.sql"),
    include_str!("../migrations/086_brakes.sql"),
    include_str!("../migrations/092_firm_queue.sql"),
    include_str!("../migrations/094_health.sql"),
    include_str!("../migrations/083_skill_files.sql"),
    include_str!("../migrations/087_elsewhere.sql"),
    include_str!("../migrations/115_backgrounds.sql"),
    include_str!("../migrations/090_updates.sql"),
    include_str!("../migrations/120_visit_deeds.sql"),
    include_str!("../migrations/116_store.sql"),
    include_str!("../migrations/121_effort.sql"),
    include_str!("../migrations/122_faces.sql"),
    include_str!("../migrations/126_keep_awake.sql"),
    include_str!("../migrations/123_account_line.sql"),
    include_str!("../migrations/085_mending.sql"),
    include_str!("../migrations/099_conversation_more.sql"),
    include_str!("../migrations/117_service_offers.sql"),
    include_str!("../migrations/119_registrations.sql"),
    include_str!("../migrations/096_mail_whole.sql"),
    include_str!("../migrations/118_local_programs.sql"),
    include_str!("../migrations/114_answer_reports.sql"),
    include_str!("../migrations/108_mail_tidy.sql"),
    include_str!("../migrations/125_pay_alone.sql"),
    include_str!("../migrations/129_server_name.sql"),
    include_str!("../migrations/093_routines_more.sql"),
    include_str!("../migrations/128_waiting.sql"),
    include_str!("../migrations/140_came_by_account.sql"),
    include_str!("../migrations/137_reports_out.sql"),
    include_str!("../migrations/095_bin.sql"),
    include_str!("../migrations/098_notice_measure.sql"),
    include_str!("../migrations/101_files.sql"),
    include_str!("../migrations/097_routines_calendar.sql"),
    include_str!("../migrations/100_requests.sql"),
    include_str!("../migrations/104_ties.sql"),
    include_str!("../migrations/102_help.sql"),
    include_str!("../migrations/103_groups_family.sql"),
    include_str!("../migrations/141_voice_own.sql"),
    include_str!("../migrations/105_browser_logins.sql"),
    include_str!("../migrations/142_bots_paused.sql"),
    include_str!("../migrations/110_documents.sql"),
    include_str!("../migrations/160_error_counts.sql"),
    include_str!("../migrations/111_prepared_bots.sql"),
    include_str!("../migrations/153_copies_agreed.sql"),
    include_str!("../migrations/145_who_waits.sql"),
    include_str!("../migrations/112_people_together.sql"),
    include_str!("../migrations/147_certificates.sql"),
    include_str!("../migrations/144_way.sql"),
    include_str!("../migrations/109_conversation_notes.sql"),
    include_str!("../migrations/113_person_data.sql"),
    include_str!("../migrations/148_home_way.sql"),
    include_str!("../migrations/143_call_recordings.sql"),
    include_str!("../migrations/152_split_rows_and_visits.sql"),
    include_str!("../migrations/154_app_logins.sql"),
    include_str!("../migrations/149_care_alone.sql"),
    include_str!("../migrations/146_phone_notices.sql"),
    include_str!("../migrations/162_my_year.sql"),
    include_str!("../migrations/163_exceptions_and_topics.sql"),
];

/// The version this program writes, which is how many steps there are.
pub const VERSION: usize = MIGRATIONS.len();

/// Brings the database to the current version, one whole step at a time.
pub(crate) fn migrate(connection: &mut Connection) -> Result<(), StoreError> {
    migrate_to(connection, MIGRATIONS.len())
}

/// [`migrate`] up to some step, which tests need to make a database of an older program.
pub(crate) fn migrate_to(connection: &mut Connection, steps: usize) -> Result<(), StoreError> {
    let found = version(connection)?;
    known(found)?;
    for (version, script) in (1_u32..).zip(MIGRATIONS).take(steps).skip(found) {
        let transaction = connection.transaction()?;
        transaction.execute_batch(script)?;
        transaction.pragma_update(None, "user_version", version)?;
        transaction.commit()?;
    }
    Ok(())
}

/// A database of an older program, one that went through `steps`, with its `rows`, brought up to
/// date.
#[cfg(test)]
pub(crate) fn upgraded(steps: usize, rows: &str) -> Result<Connection, StoreError> {
    let mut connection = Connection::open_in_memory()?;
    migrate_to(&mut connection, steps)?;
    connection.execute_batch(rows)?;
    migrate(&mut connection)?;
    Ok(connection)
}

/// How many steps a database went through.
pub(crate) fn version(connection: &Connection) -> rusqlite::Result<usize> {
    connection
        .pragma_query_value(None, "user_version", |row| row.get::<_, u32>(0))
        .map(|version| version as usize)
}

/// Refuses a database that went through steps this program does not have.
pub(crate) fn known(found: usize) -> Result<(), StoreError> {
    let known = MIGRATIONS.len();
    if found > known {
        return Err(StoreError::Newer { found, known });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use anyhow::Result;
    use sha2::{Digest, Sha256};

    use super::*;

    /// The sum of a step as `published/migrations` keeps it, whatever the system checked it out on.
    fn sum(step: &str) -> String {
        let step = step.replace("\r\n", "\n");
        let sum = Sha256::digest(step);
        sum.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    /// The first line of the `ledger` whose step is not there as it went out.
    fn changed<'a>(ledger: &'a str, steps: &[&str]) -> Option<&'a str> {
        let mut steps = steps.iter();
        let mut published = ledger.lines().filter(|line| !line.starts_with('#'));
        published.find(|line| {
            let found = steps.next().map(|step| sum(step));
            line.split_whitespace().next() != found.as_deref()
        })
    }

    #[test]
    fn no_published_step_changed_moved_or_went_away() {
        let ledger = include_str!("../../../published/migrations");

        assert_eq!(changed(ledger, MIGRATIONS), None);
    }

    #[test]
    fn a_step_that_is_not_there_as_it_went_out_is_found() {
        let one = "CREATE TABLE a (b);\n";
        let line = format!("{}  001.sql", sum(one));
        let ledger = format!("# published\n{line}\n");

        assert_eq!(changed(&ledger, &[one, "added later"]), None);
        assert_eq!(changed(&ledger, &["CREATE TABLE a (b);\r\n"]), None);
        for steps in [&["CREATE TABLE a (c);\n"][..], &["added before", one], &[]] {
            assert_eq!(changed(&ledger, steps), Some(line.as_str()));
        }
    }

    #[test]
    fn what_was_remembered_before_gets_an_owner_and_a_confirmation() -> Result<()> {
        /// The migrations before the one of what is known of each person.
        const BEFORE: usize = 33;
        let connection = upgraded(
            BEFORE,
            "INSERT INTO agents (id, name, role, instructions, engine, model, shape, color,
                autonomy, created_at)
                VALUES ('a', 'Nina', '', '', 'claude', 'm', 'leaf', 'blue', 'ask', 1);
            INSERT INTO memory_notes (id, agent_id, text, at) VALUES ('n', 'a', 'Mora longe', 7);",
        )?;
        let sql = "SELECT owner, confirmed, used_at FROM memory_notes";
        let kept: (String, bool, i64) =
            connection.query_row(sql, [], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
        assert_eq!(kept, ("owner".to_owned(), true, 7));
        Ok(())
    }

    #[test]
    fn a_database_already_used_gets_the_changes_of_the_bots() -> Result<()> {
        /// The migrations before the one of the changes made by conversation.
        const BEFORE: usize = 36;
        let connection = upgraded(
            BEFORE,
            "INSERT INTO projects (id, name, path, created_at) VALUES ('p', 'p', '/p', 1);
             INSERT INTO conversations (id, project_id, title, updated_at)
                 VALUES ('c', 'p', 'Oi', 1);",
        )?;
        connection.execute_batch(
            "INSERT INTO adjustments (id, person, conversation_id, message, setting, at)
                 VALUES ('a', 'owner', 'c', 1, 'theme', 1);
             DELETE FROM conversations WHERE id = 'c';",
        )?;
        let sql = "SELECT count(*) FROM adjustments";
        let left: i64 = connection.query_row(sql, [], |row| row.get(0))?;
        assert_eq!(left, 0, "gone with the conversation");
        Ok(())
    }

    #[test]
    fn a_database_already_used_can_be_arranged() -> Result<()> {
        /// The migrations before the one of the order.
        const BEFORE: usize = 36;
        let connection = upgraded(
            BEFORE,
            "INSERT INTO agents (id, name, role, instructions, engine, model, shape, color,
                autonomy, created_at)
                VALUES ('a', 'Nina', '', '', 'claude', 'm', 'leaf', 'blue', 'ask', 1);",
        )?;
        connection.execute_batch(
            "INSERT INTO arrangement (person, kind, id, place, pinned)
                 VALUES ('owner', 'bot', 'a', 0, 1);
             UPDATE agents SET removed_at = 2 WHERE id = 'a';",
        )?;
        let sql = "SELECT count(*) FROM arrangement";
        let left: i64 = connection.query_row(sql, [], |row| row.get(0))?;
        assert_eq!(left, 0, "gone with the bot");
        Ok(())
    }

    #[test]
    fn who_was_in_goes_on_seeing_what_they_saw() -> Result<()> {
        /// The migrations before the one of who sees what.
        const BEFORE: usize = 50;
        let connection = upgraded(
            BEFORE,
            "INSERT INTO people (id, name, role, joined_at, seen_at)
                VALUES ('bia', 'Bia', 'member', 1, 1);
             INSERT INTO projects (id, name, path, created_at) VALUES ('p', 'p', '/p', 1);
             INSERT INTO conversations (id, project_id, title, updated_at)
                 VALUES ('c', 'p', 'Oi', 1), ('d', 'p', 'Contas', 2);
             INSERT INTO agents (id, name, role, instructions, engine, model, shape, color,
                autonomy, created_at)
                VALUES ('a', 'Nina', '', '', 'claude', 'm', 'leaf', 'blue', 'ask', 1);
             INSERT INTO items (id, kind, owner, list, title, text, data, zone, insist, version,
                made_by, created_at, changed_at)
                VALUES ('shared', 'entry', NULL, '', 'Arroz', '', '{}', 'UTC', 0, 1, 'Bia', 1, 1),
                       ('own', 'task', 'bia', '', 'Dentista', '', '{}', 'UTC', 0, 1, 'Nina', 1, 1);",
        )?;
        let shared: (i64, i64) = connection.query_row(
            "SELECT (SELECT count(*) FROM conversations WHERE owner IS NULL),
                (SELECT count(*) FROM agents WHERE owner IS NULL AND audience = 'everybody')",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        assert_eq!(shared, (2, 1), "what was there stays of everybody");
        let sql = "SELECT group_concat(author, ' ') FROM (SELECT author FROM items ORDER BY id)";
        let authors: String = connection.query_row(sql, [], |row| row.get(0))?;
        assert_eq!(authors, "bia bia", "each thing goes back to who it is of");
        let sql = "SELECT count(*) FROM people WHERE shares = 3 AND answers AND NOT keeps_private";
        let divided: i64 = connection.query_row(sql, [], |row| row.get(0))?;
        assert_eq!(divided, 2);
        Ok(())
    }

    #[test]
    fn the_shapes_of_before_become_bodies() -> Result<()> {
        /// The migrations before the one of the bodies.
        const BEFORE: usize = 23;
        let mut connection = Connection::open_in_memory()?;
        migrate_to(&mut connection, BEFORE)?;
        for (id, shape) in [
            ("a", "domes"),
            ("b", "pinwheel"),
            ("c", "leaf"),
            ("d", "ring"),
        ] {
            connection.execute(
                "INSERT INTO agents (id, name, role, instructions, engine, model, shape, color,
                    autonomy, created_at)
                    VALUES (?1, ?1, '', '', 'claude', 'm', ?2, 'blue', 'ask', 1)",
                [id, shape],
            )?;
        }
        migrate(&mut connection)?;
        let mut query = connection.prepare("SELECT shape FROM agents ORDER BY id")?;
        let shapes: Vec<String> = query
            .query_map([], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        assert_eq!(shapes, ["arch", "clover", "leaf", "shield"]);
        Ok(())
    }

    #[test]
    fn connectors_of_before_are_the_house_s_and_keep_what_hung_on_them() -> Result<()> {
        /// The migrations before the one of the store.
        const BEFORE: usize = 88;
        let connection = upgraded(
            BEFORE,
            "INSERT INTO agents (id, name, role, instructions, engine, model, shape, color,
                autonomy, created_at)
                VALUES ('a', 'Nina', '', '', 'claude', 'm', 'leaf', 'blue', 'ask', 1);
            INSERT INTO connectors (id, name, address, enabled, tools, monthly_limit)
                VALUES ('c', 'Crm', 'https://crm.example.com/mcp', 1, 2, 30);
            INSERT INTO agent_connectors (agent_id, connector_id) VALUES ('a', 'c');
            INSERT INTO connector_logins VALUES ('c', x'01', x'02', 1);
            INSERT INTO connector_uses VALUES ('c', '2026-12', 4);",
        )?;
        let sql = "SELECT concat_ws(' ', c.name, c.tools, c.monthly_limit,
                c.owner IS NULL, c.service IS NULL, a.agent_id, a.level IS NULL,
                l.signed_in, u.calls)
            FROM connectors c
            JOIN agent_connectors a ON a.connector_id = c.id
            JOIN connector_logins l ON l.connector_id = c.id
            JOIN connector_uses u ON u.connector_id = c.id";
        let kept: String = connection.query_row(sql, [], |row| row.get(0))?;
        assert_eq!(kept, "Crm 2 30 1 1 a 1 1 4");
        Ok(())
    }

    #[test]
    fn answers_of_before_keep_no_times_and_new_ones_do() -> Result<()> {
        /// The migrations before the one of the times.
        const BEFORE: usize = 34;
        let connection = upgraded(
            BEFORE,
            "PRAGMA foreign_keys = OFF;
            INSERT INTO turns (conversation_id, agent_id, state) VALUES ('c', 'a', 'done');",
        )?;
        connection.execute_batch(
            "INSERT INTO turns (conversation_id, agent_id, state) VALUES ('c', 'a', 'queued');",
        )?;
        let sql = "SELECT group_concat(state || ':' || (queued_at > 1000000000000), ';') FROM
            (SELECT state, queued_at FROM turns ORDER BY id)";
        let told: String = connection.query_row(sql, [], |row| row.get(0))?;
        // What was there before has no time, and `||` with none gives none.
        assert_eq!(told, "queued:1");
        let joined = "SELECT count(*) FROM turns WHERE joined IS NULL AND waited_ms IS NULL";
        let untouched: i64 = connection.query_row(joined, [], |row| row.get(0))?;
        assert_eq!(untouched, 2);
        Ok(())
    }

    #[test]
    fn only_a_server_nobody_has_used_is_prepared() -> Result<()> {
        /// The migrations before the one of the preparing.
        const BEFORE: usize = 46;
        let cases = [
            ("", Some(0)),
            (
                "INSERT INTO agents (id, name, role, instructions, engine, model, shape, color,
                    autonomy, created_at)
                    VALUES ('a', 'a', '', '', 'claude', 'm', 'leaf', 'blue', 'ask', 1)",
                None,
            ),
            (
                "INSERT INTO people (id, name, role, joined_at, seen_at)
                    VALUES ('p', 'Bia', 'member', 1, 1)",
                None,
            ),
        ];
        for (rows, step) in cases {
            let connection = upgraded(BEFORE, rows)?;
            let sql = "SELECT preparing FROM settings";
            let kept: Option<u8> = connection.query_row(sql, [], |row| row.get(0))?;
            assert_eq!(kept, step, "{rows}");
        }
        Ok(())
    }

    #[test]
    fn how_hard_a_bot_thought_is_the_level_it_is_kept_at() -> Result<()> {
        /// The migrations before the one of the levels.
        const BEFORE: usize = 86;
        let connection = upgraded(
            BEFORE,
            "PRAGMA foreign_keys = OFF;
            INSERT INTO agents (id, name, role, instructions, engine, model, shape, color,
                autonomy, created_at, care)
                VALUES ('a', 'a', '', '', 'claude', 'm', 'leaf', 'blue', 'ask', 1, 'fast'),
                    ('b', 'b', '', '', 'claude', 'm', 'leaf', 'blue', 'ask', 1, 'balanced'),
                    ('c', 'c', '', '', 'claude', 'm', 'leaf', 'blue', 'ask', 1, 'careful');
            INSERT INTO routines (id, project_id, agent_id, name, task, enabled, schedule, zone,
                place, created_at, model_engine, model)
                VALUES ('r', 'p', 'c', 'r', 't', 1, '{}', 'UTC', 'same', 1, 'claude', 'm'),
                    ('s', 'p', 'c', 's', 't', 1, '{}', 'UTC', 'same', 1, NULL, NULL);
            INSERT INTO adjustments (id, person, conversation_id, message, setting, before, after,
                at)
                VALUES ('j', 'p', 'c', 1, 'bot_effort', 'balanced', 'careful', 1),
                    ('k', 'p', 'c', 1, 'mode', 'fast', 'careful', 1);",
        )?;
        let told = |sql: &str| -> rusqlite::Result<String> {
            connection.query_row(sql, [], |row| row.get(0))
        };
        let bots = "SELECT group_concat(ifnull(effort, '-'), ' ') FROM
            (SELECT effort FROM agents ORDER BY id)";
        assert_eq!(told(bots)?, "low - high");
        let routines = "SELECT group_concat(ifnull(model_effort, '-'), ' ') FROM
            (SELECT model_effort FROM routines ORDER BY id)";
        assert_eq!(told(routines)?, "high -");
        let rows = "SELECT group_concat(before || '>' || after, ' ') FROM
            (SELECT before, after FROM adjustments ORDER BY id)";
        assert_eq!(told(rows)?, "default>high fast>careful");
        Ok(())
    }
}
