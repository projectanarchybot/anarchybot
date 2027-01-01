//! Bots that come in from a copy or a file, all of them or none.
//!
//! One change writes the bots, what they know and what they do without being asked. Names are
//! chosen inside it, so that two arriving at once never take the same one.

use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    AgentId, AutomationPlan, PersonId, Profile, ProjectId, RoutinePlan, SkillDraft, SkillId, Store,
    StoreError,
    access::used,
    agents::{first_of, insert_agent},
    automations::write_automation,
    memory::title_key,
    routines::write_routine,
    secrets::Sealed,
    skill_files,
    skills::write_skill,
};

/// A bot about to arrive. Its name may still change.
#[derive(Debug, Clone)]
pub struct Arriving {
    pub id: AgentId,
    pub profile: Profile,
    pub skills: Vec<SkillDraft>,
    /// Kept off, whatever they say.
    pub routines: Vec<RoutinePlan>,
    /// The bot this one is a copy of, whose restrictions it takes. None for one of a file or of a
    /// model: it arrives able to do the least, and what restricts the first stays with who lent it.
    pub like: Option<AgentId>,
}

/// Everything that arrives together.
#[derive(Debug, Clone, Default)]
pub struct Arrival {
    pub bots: Vec<Arriving>,
    /// Skills of nobody yet.
    pub skills: Vec<SkillDraft>,
    /// Kept off, whatever they say. Their steps are of the bots above.
    pub automations: Vec<AutomationPlan>,
}

impl Store {
    /// Writes all of it, or nothing. A name that is taken gets a number; a skill already known
    /// word for word is the same one. The bots that are already there are left as they are.
    ///
    /// # Errors
    ///
    /// Fails when there is no room, or the database cannot be written.
    pub async fn take_in(
        &self,
        arrival: Arrival,
        project_id: ProjectId,
        by: PersonId,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT EXISTS (SELECT 1 FROM agents WHERE id = ?1)";
            if let Some(first) = arrival.bots.first()
                && connection.query_row(sql, [&first.id], |row| row.get(0))?
            {
                return Ok(());
            }
            // What another keeps to themselves takes no name, or a number would tell of it.
            let used = used("a", "?1");
            let sql = format!("SELECT a.name FROM agents a WHERE a.removed_at IS NULL AND {used}");
            let mut names: HashSet<String> = connection
                .prepare(&sql)?
                .query_map([&by], |row| row.get::<_, String>(0))?
                .map(|name| name.map(|name| name.to_lowercase()))
                .collect::<Result<_, _>>()?;
            let first = arrival.bots.first().map(|bot| bot.id.clone());
            for bot in arrival.bots {
                let mut profile = bot.profile;
                profile.name = free(&profile.name, |name| {
                    Ok(names.contains(&name.to_lowercase()))
                })?;
                names.insert(profile.name.to_lowercase());
                insert_agent(connection, Some(&by), &bot.id, &profile, at)?;
                if let Some(first) = &bot.like {
                    for (_, sql) in COPIED {
                        connection.execute(sql, params![first, bot.id])?;
                    }
                }
                for draft in bot.skills {
                    let skill_id = known_or_new(connection, draft, at)?;
                    let sql = "INSERT OR IGNORE INTO skill_agents (skill_id, agent_id)
                        VALUES (?1, ?2)";
                    connection.execute(sql, params![skill_id, bot.id])?;
                }
                for mut plan in bot.routines {
                    plan.on = false;
                    write_routine(connection, plan, project_id.clone(), None, by.clone(), at)?;
                }
            }
            if let Some(first) = first {
                first_of(connection, &by, &first)?;
            }
            for draft in arrival.skills {
                known_or_new(connection, draft, at)?;
            }
            for mut plan in arrival.automations {
                plan.on = false;
                write_automation(connection, &plan, &project_id, &by, None, at)?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Every value of the vault, sealed, so that none of them goes out in a file.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn sealed_secrets(&self) -> Result<Vec<(String, Sealed)>, StoreError> {
        self.read(|connection| {
            let sql = "SELECT id, nonce, value, tail FROM secrets";
            let mut query = connection.prepare_cached(sql)?;
            let secrets = query.query_map([], |row| {
                let sealed = Sealed {
                    nonce: row.get(1)?,
                    value: row.get(2)?,
                    tail: row.get(3)?,
                };
                Ok((row.get(0)?, sealed))
            })?;
            Ok(secrets.collect::<Result<_, _>>()?)
        })
        .await
    }
}

/// The tables that hold a bot back, each with what gives a copy (`?2`) what the first (`?1`) has:
/// without it the copy would reach more than the first.
const COPIED: [(&str, &str); 3] = [
    (
        "trust",
        "INSERT INTO trust (agent_id, data) SELECT ?2, data FROM trust WHERE agent_id = ?1",
    ),
    (
        "agent_folders",
        "INSERT INTO agent_folders (agent_id, path)
            SELECT ?2, path FROM agent_folders WHERE agent_id = ?1",
    ),
    (
        "browser_profile_agents",
        "INSERT INTO browser_profile_agents (agent_id, profile_id)
            SELECT ?2, profile_id FROM browser_profile_agents WHERE agent_id = ?1",
    ),
];

/// The skill that says the same under this name, or a new one under a name nobody has.
fn known_or_new(
    connection: &Connection,
    mut draft: SkillDraft,
    at: i64,
) -> Result<SkillId, StoreError> {
    let sql = "SELECT id FROM skills WHERE name_key = ?1 AND about = ?2 AND text = ?3";
    let same = params![title_key(&draft.name), draft.about, draft.text];
    if let Some(id) = connection
        .query_row(sql, same, |row| row.get(0))
        .optional()?
        && skill_files::contents(connection, &id)?
            == skill_files::named(connection, draft.files.as_deref().unwrap_or_default())?
    {
        return Ok(id);
    }
    draft.name = free(&draft.name, |name| {
        let sql = "SELECT EXISTS (SELECT 1 FROM skills WHERE name_key = ?1)";
        Ok(connection.query_row(sql, [title_key(name)], |row| row.get(0))?)
    })?;
    write_skill(connection, &draft, None, at)?;
    Ok(draft.id)
}

/// The name, or the first of "name 2", "name 3" that `taken` does not have. The name is only
/// shortened where the number would not fit what any name may be.
///
/// # Errors
///
/// Fails when `taken` does, or there are too many of the same name.
pub fn free(
    name: &str,
    taken: impl Fn(&str) -> Result<bool, StoreError>,
) -> Result<String, StoreError> {
    if !taken(name)? {
        return Ok(name.to_owned());
    }
    let longest = name.chars().count().max(ROOM);
    for number in 2..=MOST_NAMESAKES {
        let number = format!(" {number}");
        let kept: String = name.chars().take(longest - number.len()).collect();
        let numbered = format!("{}{number}", kept.trim_end());
        if !taken(&numbered)? {
            return Ok(numbered);
        }
    }
    Err(StoreError::Taken)
}

/// The shortest limit a name of the program has, which a numbered one may always reach.
const ROOM: usize = 40;
const MOST_NAMESAKES: u32 = 999;

#[cfg(test)]
mod tests {
    use anyhow::Result;

    use super::*;
    use crate::schema::{VERSION, upgraded};

    /// The other tables of a bot, which a copy starts without.
    const LEFT: &[&str] = &[
        // What happened with it.
        "apart_answers",
        "approvals",
        "assemblies",
        "bot_trial_rounds",
        "calls",
        "certificate_uses",
        "changes",
        "deeds",
        "deliveries",
        "flow_run_steps",
        "given",
        "handoffs",
        "kept_results",
        "left_waiting",
        "mail_drafts",
        "messages",
        "model_changes",
        "offers",
        "pages",
        "participants",
        "pay_alone_spending",
        "quiet_runs",
        "redone",
        "routine_runs",
        "routine_waiting",
        "service_offers",
        "sessions",
        "shelf_changes",
        "site_days",
        "site_desks",
        "site_visits",
        "skill_uses",
        "transcripts",
        "turns",
        "unread_notices",
        "waits",
        // Leaves given to it: without them it reaches less.
        "agent_connectors",
        "agent_people",
        "app_keys",
        "browser_taught",
        "certificate_agents",
        "pay_alone",
        "registrations",
        "roles",
        "secret_agents",
        "shelf_access",
        "site_password_agents",
        "telegram",
        // What it keeps, knows and does. What the person asks to go along is written anew.
        "bot_tables",
        "bot_trials",
        "flow_steps",
        "item_people",
        "items",
        "memory_notes",
        "memory_pages",
        "memory_proposals",
        "memory_versions",
        "routine_bots",
        "routines",
        "skill_agents",
        "skill_proposals",
        "skill_versions",
        "skills",
        // Where a person put it.
        "bot_folders",
        "group_agents",
        "hidden_bots",
        "meeting_bots",
        "meeting_hands",
        "meeting_points",
        "meeting_topics",
        "meetings",
        "preferences",
    ];

    #[test]
    fn every_table_of_a_bot_is_decided_for_a_copy_of_it() -> Result<()> {
        let connection = upgraded(VERSION, "")?;
        let sql = "SELECT t.name FROM sqlite_master t WHERE t.type = 'table' AND (
                EXISTS (SELECT 1 FROM pragma_table_info(t.name) WHERE name IN
                    ('agent_id', 'agent', 'agents', 'bot', 'bots', 'chair', 'from_agent'))
                OR EXISTS (SELECT 1 FROM pragma_foreign_key_list(t.name)
                    WHERE \"table\" = 'agents'))";
        let found: HashSet<String> = connection
            .prepare(sql)?
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let copied = COPIED.iter().map(|(table, _)| *table);
        let decided: Vec<_> = copied.chain(LEFT.iter().copied()).collect();

        let once: HashSet<String> = decided.iter().map(|&table| table.to_owned()).collect();
        assert_eq!(once.len(), decided.len(), "a table is decided twice");
        let mut undecided: Vec<_> = found.symmetric_difference(&once).collect();
        undecided.sort_unstable();
        assert!(undecided.is_empty(), "{undecided:?}");
        Ok(())
    }
}
