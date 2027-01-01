//! The one place that says what a person sees and does. Every list takes its condition from
//! here, and whatever names a thing asks here first. A thing one may not see answers as one that
//! does not exist.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    AgentId, ApprovalId, AttachmentId, BotTableId, CertificateId, ConversationId, FileId,
    FlowRunId, FolderId, GroupId, PageId, PersonId, ProfileId, ProposalId, RoleId, RoutineId,
    SecretId, Sight, SitePasswordId, SkillId, Store, StoreError, people::guest_of,
};

/// The one rule of what has an owner, for a query of one table: theirs, or of everybody. The
/// person is bound as `?1`.
pub(crate) const SEEN: &str = "(owner IS NULL OR owner = ?1)";

/// [`SEEN`] for the list of things, which also shows a task to who is listed on it.
pub(crate) const OPEN_TO: &str = "(owner IS NULL OR owner = ?1 OR EXISTS (
    SELECT 1 FROM item_people p WHERE p.item = items.id AND p.who = ?1))";

/// [`SEEN`] for a table of a join, the person bound as `?{at}`.
pub(crate) fn seen(table: &str, at: u32) -> String {
    format!("({table}.owner IS NULL OR {table}.owner = ?{at})")
}

/// Whom what `person` makes is of: theirs alone, for who came in to keep to themselves, and
/// everybody's for who was already in, as what they had.
pub(crate) fn owner_of_new(
    connection: &Connection,
    person: &PersonId,
) -> rusqlite::Result<Option<PersonId>> {
    let sql = "SELECT EXISTS (SELECT 1 FROM people WHERE id = ?1 AND NOT keeps_private)";
    let shared: bool = connection
        .prepare_cached(sql)?
        .query_row([person], |row| row.get(0))?;
    Ok((!shared).then(|| person.clone()))
}

/// The condition for the bot of `table` to be used by `person`, a bound value or a column: it is
/// theirs, everybody's or one of those chosen for them, and their role does not keep them from it.
pub(crate) fn used(table: &str, person: &str) -> String {
    format!(
        "(({table}.owner = {person} OR {table}.audience = 'everybody'
            OR ({table}.audience = 'chosen' AND EXISTS (SELECT 1 FROM agent_people chosen
                WHERE chosen.agent_id = {table}.id AND chosen.person_id = {person})))
        AND NOT EXISTS (SELECT 1 FROM people guest WHERE guest.id = {person}
            AND guest.guest_of IS NOT NULL AND {table}.id NOT IN (SELECT agent_id
                FROM participants WHERE conversation_id = guest.guest_of))
        AND NOT EXISTS (SELECT 1 FROM people held JOIN roles named ON named.id = held.role_id
            WHERE held.id = {person} AND named.bots IS NOT NULL
                AND {table}.id NOT IN (SELECT value FROM json_each(named.bots))))"
    )
}

/// Something that is named, to be asked about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Named {
    Conversation(ConversationId),
    Agent(AgentId),
    Routine(RoutineId),
    Folder(FolderId),
    Page(PageId),
    Approval(ApprovalId),
    FlowRun(FlowRunId),
    Attachment(AttachmentId),
    SkillProposal(ProposalId),
    /// Of whoever uses the bot that keeps it.
    BotTable(BotTableId),
}

/// What a person may do with something.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum May {
    /// It answers as one that does not exist.
    Nothing,
    Use,
    Change,
}

impl Store {
    /// What the person may do with each of these, in their order. What does not exist is nobody's
    /// to hide, so it is answered by whoever looks for it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn may(&self, person: PersonId, things: Vec<Named>) -> Result<Vec<May>, StoreError> {
        self.read(move |connection| {
            let mut answers = Vec::with_capacity(things.len());
            for thing in &things {
                answers.push(may(connection, &person, thing)?);
            }
            Ok(answers)
        })
        .await
    }

    /// Those of `people` who see a thing.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn seeing(
        &self,
        thing: Named,
        people: Vec<PersonId>,
    ) -> Result<Vec<PersonId>, StoreError> {
        self.read(move |connection| {
            let mut sees = Vec::new();
            for person in people {
                if may(connection, &person, &thing)? != May::Nothing {
                    sees.push(person);
                }
            }
            Ok(sees)
        })
        .await
    }

    /// Whether a person answers what bots ask: who takes part, unless their role with a name
    /// keeps them from it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn answers(&self, person: PersonId) -> Result<bool, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT role <> 'viewer' AND leaves_at IS NULL AND answers FROM people
                WHERE id = ?1 AND removed_at IS NULL";
            let found = connection
                .prepare_cached(sql)?
                .query_row([&person], |row| row.get(0))
                .optional()?;
            Ok(found.unwrap_or(false))
        })
        .await
    }

    /// The bots a person does not use, and those they use and may not change. With nobody in
    /// particular, only everybody's are used.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn bot_limits(&self, person: Sight) -> Result<BotLimits, StoreError> {
        self.read(move |connection| {
            let (used, changes) = (used("a", "?1"), changes("a", 1));
            let sql = format!(
                "SELECT a.id, {used}, {changes} FROM agents a WHERE NOT ({used} AND {changes})"
            );
            let mut limits = BotLimits::default();
            let mut query = connection.prepare_cached(&sql)?;
            let mut rows = query.query([&person])?;
            while let Some(row) = rows.next()? {
                let id = row.get(0)?;
                if row.get(1)? {
                    limits.use_only.push(id);
                } else {
                    limits.unused.push(id);
                }
            }
            Ok(limits)
        })
        .await
    }
}

/// Where a person stops with the bots.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BotLimits {
    pub unused: Vec<AgentId>,
    pub use_only: Vec<AgentId>,
}

/// A list of bots that is kept and saved whole.
#[derive(Debug, Clone)]
pub enum BotList {
    Skill(SkillId),
    Secret(SecretId),
    SitePassword(SitePasswordId),
    Certificate(CertificateId),
    Group(GroupId),
    Role(RoleId),
    BrowserProfile(ProfileId),
}

impl Store {
    /// The bots of a list that `person` does not see: saving it keeps them as they were.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn bots_out_of_sight(
        &self,
        list: BotList,
        person: PersonId,
    ) -> Result<Vec<AgentId>, StoreError> {
        self.read(move |connection| {
            let (of, id) = match &list {
                BotList::Skill(id) => (
                    "SELECT agent_id FROM skill_agents WHERE skill_id = ?1",
                    id.as_str(),
                ),
                BotList::Secret(id) => (
                    "SELECT agent_id FROM secret_agents WHERE secret_id = ?1",
                    id.as_str(),
                ),
                BotList::SitePassword(id) => (
                    "SELECT agent_id FROM site_password_agents WHERE password_id = ?1",
                    id.as_str(),
                ),
                BotList::Certificate(id) => (
                    "SELECT agent_id FROM certificate_agents WHERE certificate_id = ?1",
                    id.as_str(),
                ),
                BotList::Group(id) => (
                    "SELECT agent_id FROM group_agents WHERE group_id = ?1",
                    id.as_str(),
                ),
                BotList::Role(id) => (
                    "SELECT j.value FROM roles r, json_each(r.bots) j WHERE r.id = ?1",
                    id.as_str(),
                ),
                BotList::BrowserProfile(id) => (
                    "SELECT agent_id FROM browser_profile_agents WHERE profile_id = ?1",
                    id.as_str(),
                ),
            };
            let used = used("a", "?2");
            let sql = format!("SELECT a.id FROM agents a WHERE a.id IN ({of}) AND NOT {used}");
            let mut query = connection.prepare_cached(&sql)?;
            let kept = query.query_map(params![id, person], |row| row.get(0))?;
            Ok(kept.collect::<Result<_, _>>()?)
        })
        .await
    }
}

/// Who changes a bot of `table` they use: whose it is, who was chosen to, and anyone when it is
/// everybody's.
pub(crate) fn changes(table: &str, at: u32) -> String {
    format!(
        "({table}.owner IS ?{at} OR {table}.audience = 'everybody' OR EXISTS (
            SELECT 1 FROM agent_people may
            WHERE may.agent_id = {table}.id AND may.person_id = ?{at} AND may.changes))"
    )
}

/// The condition for `who`, a bound value or a column, to hold `file` as theirs to give: a file
/// of a conversation or a document that is kept, and theirs or of everybody.
pub(crate) fn holds(file: &str, who: &str) -> String {
    format!(
        "(EXISTS (SELECT 1 FROM attachments ha JOIN conversations hc ON hc.id = ha.conversation_id
            WHERE ha.id = {file} AND hc.removed_at IS NULL AND hc.unkept_of IS NULL
                AND (ha.recorded IS NULL OR ha.recorded ->> 'by' = {who})
                AND (hc.owner IS NULL OR hc.owner = {who}))
        OR EXISTS (SELECT 1 FROM documents hd JOIN items hi ON hi.id = hd.item_id
            WHERE hd.item_id = {file} AND (hi.owner IS NULL OR hi.owner = {who})))"
    )
}

/// The folders granted to `?1` in `column` (a person or a bot), with the ones inside them, as
/// `given(folder_id, giver, changes)`. The giver is whose the folder is.
pub(crate) fn given_folders(column: &str) -> String {
    format!(
        "WITH RECURSIVE given(folder_id, giver, changes) AS (
            SELECT f.id, f.person_id, a.changes FROM shelf_access a
                JOIN shelf_folders f ON f.id = a.thing_id
                WHERE a.folder AND a.{column} = ?1
            UNION
            SELECT f.id, g.giver, g.changes FROM shelf_folders f
                JOIN given g ON f.parent = g.folder_id AND f.person_id = g.giver)"
    )
}

/// The files granted to `?1` in `column`, as `(file_id, changes)`: each one named, and what a
/// granted folder holds, at any depth, of what its owner has to give. What another lent to that
/// owner is not passed on.
fn given_files(column: &str) -> String {
    format!(
        "{} SELECT thing_id, changes FROM shelf_access WHERE NOT folder AND {column} = ?1
        UNION ALL
        SELECT p.file_id, g.changes FROM given g JOIN shelf_places p
            ON p.folder_id = g.folder_id AND p.person_id = g.giver
            WHERE {}",
        given_folders(column),
        holds("p.file_id", "g.giver")
    )
}

fn read_grants(
    connection: &Connection,
    sql: &str,
    to: &str,
) -> rusqlite::Result<HashMap<FileId, bool>> {
    let mut grants = HashMap::new();
    let mut query = connection.prepare_cached(sql)?;
    let mut rows = query.query([to])?;
    while let Some(row) = rows.next()? {
        *grants.entry(row.get(0)?).or_default() |= row.get::<_, bool>(1)?;
    }
    Ok(grants)
}

/// The files shared with a person, on each or on its folder.
pub(crate) fn shared_with(
    connection: &Connection,
    person: &PersonId,
) -> rusqlite::Result<HashMap<FileId, bool>> {
    of_others(connection, person, &given_files("person_id"))
}

/// What a person has from the others, as `sql` reads it. A guest has nothing of them.
fn of_others(
    connection: &Connection,
    person: &PersonId,
    sql: &str,
) -> rusqlite::Result<HashMap<FileId, bool>> {
    if guest_of(connection, person)?.is_some() {
        return Ok(HashMap::new());
    }
    read_grants(connection, sql, person.as_str())
}

/// The files a person has beyond their own, and whether they change each: those shared with them
/// and those of the common folders.
pub(crate) fn lent(
    connection: &Connection,
    person: &PersonId,
) -> rusqlite::Result<HashMap<FileId, bool>> {
    let sql = format!(
        "{} UNION ALL SELECT c.file_id, 1 FROM common_files c
            JOIN shelf_folders f ON f.id = c.folder_id WHERE f.owner IS NULL OR f.owner = ?1",
        given_files("person_id")
    );
    of_others(connection, person, &sql)
}

/// The files a bot was named for, on each or on its folder, and whether it changes each.
pub(crate) fn lent_to_bot(
    connection: &Connection,
    agent: &AgentId,
) -> rusqlite::Result<HashMap<FileId, bool>> {
    read_grants(connection, &given_files("agent_id"), agent.as_str())
}

/// What a person, or a bot that acts for them, may do with a file. A bot sees what its person
/// sees, and changes no more than it was named to.
pub(crate) fn may_file(
    connection: &Connection,
    person: &PersonId,
    sight: &Sight,
    file: &FileId,
    agent: Option<&AgentId>,
) -> rusqlite::Result<May> {
    if let Some(group) = guest_of(connection, person)? {
        let sql = "SELECT EXISTS (SELECT 1 FROM attachments WHERE id = ?1 AND conversation_id = ?2
            AND (recorded IS NULL OR recorded ->> 'by' = ?3))";
        let theirs: bool = connection
            .prepare_cached(sql)?
            .query_row(params![file, group, person], |row| row.get(0))?;
        return Ok(if theirs { May::Change } else { May::Nothing });
    }
    let sql = format!(
        "SELECT {} FROM attachments a JOIN conversations c ON c.id = a.conversation_id
            WHERE a.id = ?1 AND (a.recorded IS NULL OR a.recorded ->> 'by' = ?2)
        UNION ALL
        SELECT {} FROM documents d JOIN items i ON i.id = d.item_id WHERE d.item_id = ?1",
        seen("c", 2),
        seen("i", 3)
    );
    let own: Option<bool> = connection
        .prepare_cached(&sql)?
        .query_row(params![file, person, sight], |row| row.get(0))
        .optional()?;
    let may = if own == Some(true) {
        May::Change
    } else {
        match lent(connection, person)?.get(file) {
            Some(true) => May::Change,
            Some(false) => May::Use,
            None => May::Nothing,
        }
    };
    Ok(match agent {
        Some(agent) if lent_to_bot(connection, agent)?.get(file) == Some(&false) => {
            may.min(May::Use)
        }
        _ => may,
    })
}

pub(crate) fn may(
    connection: &Connection,
    person: &PersonId,
    thing: &Named,
) -> rusqlite::Result<May> {
    // A guest has one group, and nothing else that could be named.
    if let Some(theirs) = guest_of(connection, person)? {
        let theirs = matches!(thing, Named::Conversation(id) if *id == theirs);
        return Ok(if theirs { May::Use } else { May::Nothing });
    }
    let of_conversation = |table: &str| {
        let seen = seen("c", 2);
        format!(
            "SELECT {seen} FROM {table} of JOIN conversations c ON c.id = of.conversation_id
                WHERE of.id = ?1"
        )
    };
    let owned = |table: &str| {
        let seen = seen("t", 2);
        format!("SELECT {seen} FROM {table} t WHERE t.id = ?1")
    };
    let (sql, id): (String, &str) = match thing {
        Named::Conversation(id) => (owned("conversations"), id.as_str()),
        Named::Routine(id) => (owned("routines"), id.as_str()),
        Named::Folder(id) => (owned("conversation_folders"), id.as_str()),
        Named::Page(id) => (owned("memory_pages"), id.as_str()),
        Named::SkillProposal(id) => (owned("skill_proposals"), id.as_str()),
        Named::Approval(id) => (of_conversation("approvals"), id.as_str()),
        Named::FlowRun(id) => (of_conversation("flow_runs"), id.as_str()),
        Named::Attachment(id) => (of_conversation("attachments"), id.as_str()),
        Named::Agent(id) => return may_bot(connection, person, id),
        Named::BotTable(id) => {
            let sql = "SELECT agent_id FROM bot_tables WHERE id = ?1";
            let found: Option<AgentId> = connection
                .prepare_cached(sql)?
                .query_row([id], |row| row.get(0))
                .optional()?;
            return found.map_or(Ok(May::Change), |of| may_bot(connection, person, &of));
        }
    };
    let seen: Option<bool> = connection
        .prepare_cached(&sql)?
        .query_row(params![id, person], |row| row.get(0))
        .optional()?;
    Ok(match seen {
        Some(false) => May::Nothing,
        Some(true) | None => May::Change,
    })
}

pub(crate) fn may_bot(
    connection: &Connection,
    person: &PersonId,
    id: &AgentId,
) -> rusqlite::Result<May> {
    let (used, changes) = (used("a", "?2"), changes("a", 2));
    let sql = format!("SELECT {used}, {changes} FROM agents a WHERE a.id = ?1");
    let found: Option<(bool, bool)> = connection
        .prepare_cached(&sql)?
        .query_row(params![id, person], |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?;
    Ok(match found {
        Some((false, _)) => May::Nothing,
        Some((true, false)) => May::Use,
        Some((true, true)) | None => May::Change,
    })
}
