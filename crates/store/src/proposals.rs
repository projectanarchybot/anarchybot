//! The notes of each agent, and what an agent wants to keep while the person has not said yes.

use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;

use crate::{
    AgentId, ConversationId, FactSubject, Learned, NoteId, Origin, PageDraft, PageId, PersonId,
    ProjectId, ProposalId, Sight, Store, StoreError,
    access::{SEEN, seen},
    binned::{self, Gone},
    briefing::Told,
    facts,
    fuzzy::{self, Vocabulary},
    memory::{named, text_at, title_key, write_page, written_for},
    note_changes,
    search::MOST,
};

/// Notes an agent may keep.
const MOST_NOTES: u32 = 500;
/// Proposals of one agent that may wait for the person.
pub(crate) const MOST_WAITING: u32 = 20;
/// Titles and notes read to tell an agent what is kept. More than fit in what it is told.
const BRIEF_PAGES: u32 = 100;
/// Sentences brought from elsewhere that may wait for one person.
const MOST_IMPORTED: u32 = 500;
const BRIEF_NOTES: u32 = 40;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Note {
    pub id: NoteId,
    pub text: String,
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PageListing {
    pub id: PageId,
    pub folder: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteCount {
    pub agent_id: AgentId,
    pub count: u32,
}

/// What an agent wants to keep: a page when it has a title, a note when not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Proposal {
    pub id: ProposalId,
    pub agent_id: AgentId,
    pub at: i64,
    /// The page it changes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_id: Option<PageId>,
    pub folder: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub text: String,
    /// What a note is about, and where it came from.
    pub subject: FactSubject,
    pub origin: Learned,
    /// The page changed after this was written from it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub stale: bool,
}

/// The pages of a project, who keeps notes, and what waits.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct MemoryOverview {
    pub pages: Vec<PageListing>,
    pub notes: Vec<NoteCount>,
    pub proposals: Vec<Proposal>,
}

/// What an agent is told is kept: the pinned ones first, then the newest.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Kept {
    pub titles: Vec<String>,
    pub notes: Vec<KeptNote>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptNote {
    pub text: String,
    pub pinned: bool,
    pub confirmed: bool,
}

/// A note about to be kept or proposed.
#[derive(Debug, Clone)]
pub struct NewNote {
    pub agent_id: AgentId,
    /// Absent: everybody's.
    pub owner: Option<PersonId>,
    pub text: String,
    pub subject: FactSubject,
    pub origin: Learned,
    /// The last day it holds, `YYYY-MM-DD`, for one that ends.
    pub until: Option<String>,
}

/// A page an agent wants to write.
#[derive(Debug, Clone)]
pub struct ProposedPage {
    /// Where it goes. A page that exists stays where it is when absent.
    pub folder: Option<String>,
    pub title: String,
    pub text: String,
    /// The version the agent read, 0 for a new page.
    pub version: u32,
}

impl Store {
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn memory(
        &self,
        project_id: ProjectId,
        sight: Sight,
    ) -> Result<MemoryOverview, StoreError> {
        self.read(move |connection| {
            let theirs = seen("p", 2);
            let sql = format!(
                "SELECT id, folder, title FROM memory_pages p WHERE project_id = ?1 AND {theirs}
                ORDER BY folder, substr(title_key, instr(title_key, char(31)) + 1)"
            );
            let pages = connection
                .prepare_cached(&sql)?
                .query_map(params![project_id, sight], |row| {
                    Ok(PageListing {
                        id: row.get(0)?,
                        folder: row.get(1)?,
                        title: row.get(2)?,
                    })
                })?
                .collect::<Result<_, _>>()?;
            let mine = seen("n", 1);
            // A bot with somebody waiting is listed too: its page is where they are seen.
            let sql = format!(
                "SELECT k.agent_id, sum(k.notes) FROM (
                    SELECT n.agent_id, 1 AS notes FROM memory_notes n
                    WHERE {mine} AND n.archived_at IS NULL
                    UNION ALL
                    SELECT w.agent_id, 0 FROM left_waiting w
                    WHERE (?1 IS NULL OR w.person = ?1) AND w.state = 'waiting'
                        AND w.until_at > unixepoch() * 1000
                ) k
                JOIN agents a ON a.id = k.agent_id AND a.removed_at IS NULL
                GROUP BY k.agent_id ORDER BY min(a.created_at)"
            );
            let notes = connection
                .prepare_cached(&sql)?
                .query_map([&sight], |row| {
                    Ok(NoteCount {
                        agent_id: row.get(0)?,
                        count: row.get(1)?,
                    })
                })?
                .collect::<Result<_, _>>()?;
            let proposals = waiting(connection, &project_id, sight.as_ref())?;
            Ok(MemoryOverview {
                pages,
                notes,
                proposals,
            })
        })
        .await
    }

    /// How many proposals wait in a project for `sight`.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn proposals_waiting(
        &self,
        project_id: ProjectId,
        sight: Sight,
    ) -> Result<u32, StoreError> {
        self.read(move |connection| {
            let seen = seen("r", 2);
            let sql =
                format!("SELECT count(*) FROM memory_proposals r WHERE project_id = ?1 AND {seen}");
            Ok(connection
                .prepare_cached(&sql)?
                .query_row(params![project_id, sight], |row| row.get(0))?)
        })
        .await
    }

    /// Keeps a page an agent wrote when `now`, and otherwise leaves it for the person to say. It
    /// takes the place of what the same agent proposed before for the same title.
    ///
    /// # Errors
    ///
    /// Fails with [`StoreError::Changed`] when the page is not at the version the agent read, and
    /// with [`StoreError::NoRoom`] when too much already waits.
    pub async fn propose_page(
        &self,
        project_id: ProjectId,
        origin: Origin,
        page: ProposedPage,
        now: bool,
        at: i64,
    ) -> Result<(), StoreError> {
        let mask = self.mask();
        let change = move |connection: &Connection| {
            let key = title_key(&page.title);
            let owner = written_for(connection, &origin)?;
            let current = named(connection, &project_id, &page.title, owner.as_ref())?;
            let version = current.as_ref().map_or(0, |(_, version, _)| *version);
            if version != page.version {
                return Err(StoreError::Changed);
            }
            let page_id = current.as_ref().map(|(id, ..)| id.clone());
            let folder = page
                .folder
                .or_else(|| current.map(|(.., folder)| folder))
                .unwrap_or_default();
            let before = match &page_id {
                Some(id) => text_at(connection, id, None)?,
                None => None,
            };
            let text = mask.unmask(before.as_deref().as_slice(), page.text)?;
            if now {
                let draft = PageDraft {
                    id: page_id.unwrap_or_else(PageId::random),
                    folder,
                    title: page.title,
                    text,
                    version,
                };
                return write_page(connection, &project_id, &draft, &origin, at);
            }
            let sql = "DELETE FROM memory_proposals
                WHERE project_id = ?1 AND agent_id = ?2 AND title_key = ?3 AND owner IS ?4";
            connection.execute(sql, params![project_id, origin.agent_id, key, owner])?;
            make_room(connection, "memory_proposals", origin.agent_id.as_ref())?;
            let sql = "INSERT INTO memory_proposals (id, project_id, agent_id, conversation_id,
                    at, page_id, base_version, folder, title, title_key, text, owner)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)";
            connection.execute(
                sql,
                params![
                    ProposalId::random(),
                    project_id,
                    origin.agent_id,
                    origin.conversation_id,
                    at,
                    page_id,
                    version,
                    folder,
                    page.title,
                    key,
                    text,
                    owner
                ],
            )?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Keeps a note of an agent when `now`, and otherwise leaves it for the person to say. One
    /// kept without their yes is confirmed only when it is what they said.
    ///
    /// # Errors
    ///
    /// Fails with [`StoreError::NoRoom`] when the agent has too many, or too much already waits.
    pub async fn propose_note(
        &self,
        project_id: ProjectId,
        conversation_id: ConversationId,
        note: NewNote,
        now: bool,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            if now {
                let confirmed = matches!(note.origin, Learned::Told | Learned::Correction);
                let kept = NoteRow {
                    note: &note,
                    conversation_id: Some(&conversation_id),
                    confirmed,
                    everyone: false,
                };
                return keep_note(connection, &kept, at);
            }
            // The very note that already waits for them is not put to them twice.
            let sql = "SELECT EXISTS (SELECT 1 FROM memory_proposals WHERE project_id = ?1
                AND agent_id = ?2 AND owner IS ?3 AND title IS NULL AND text = ?4)";
            let waiting = params![project_id, note.agent_id, note.owner, note.text];
            if connection.query_row(sql, waiting, |row| row.get(0))? {
                return Ok(());
            }
            make_room(connection, "memory_proposals", Some(&note.agent_id))?;
            insert_proposed(connection, &project_id, Some(&conversation_id), &note, at)?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Puts before the person, one by one, what they brought from another assistant. What is
    /// already known or waiting, or comes twice, is left out. Returns how many were put.
    ///
    /// # Errors
    ///
    /// Fails with [`StoreError::NoRoom`] when too much already waits.
    pub async fn propose_imported(
        &self,
        project_id: ProjectId,
        notes: Vec<NewNote>,
        at: i64,
    ) -> Result<u32, StoreError> {
        let change = move |connection: &Connection| {
            let known = "SELECT text FROM memory_notes WHERE owner = ?1
                UNION ALL
                SELECT text FROM memory_proposals WHERE owner = ?1 AND title IS NULL";
            let sql = "SELECT count(*) FROM memory_proposals
                WHERE owner = ?1 AND origin = 'imported'";
            let Some(person) = notes.first().and_then(|note| note.owner.clone()) else {
                return Ok(0);
            };
            let mut seen: HashSet<String> = connection
                .prepare_cached(known)?
                .query_map([&person], |row| Ok(alike(&row.get::<_, String>(0)?)))?
                .collect::<rusqlite::Result<_>>()?;
            let waiting: u32 = connection.query_row(sql, [&person], |row| row.get(0))?;
            let mut put = 0;
            for note in &notes {
                if !seen.insert(alike(&note.text)) {
                    continue;
                }
                if waiting + put >= MOST_IMPORTED {
                    return Err(StoreError::NoRoom("imported memories"));
                }
                insert_proposed(connection, &project_id, None, note, at)?;
                put += 1;
            }
            Ok(put)
        };
        self.writer.write(change).await
    }

    /// Keeps, or lets go, everything a person brought that still waits.
    ///
    /// # Errors
    ///
    /// Fails when a bot has no room for so much, and then nothing changes.
    pub async fn answer_imports(
        &self,
        person: PersonId,
        keep: bool,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            if keep {
                let sql = "SELECT agent_id, text, subject FROM memory_proposals
                    WHERE owner = ?1 AND origin = 'imported' ORDER BY at, id";
                let notes = connection
                    .prepare_cached(sql)?
                    .query_map([&person], |row| {
                        Ok(NewNote {
                            agent_id: row.get(0)?,
                            owner: Some(person.clone()),
                            text: row.get(1)?,
                            subject: row.get(2)?,
                            origin: Learned::Imported,
                            until: None,
                        })
                    })?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                for note in &notes {
                    let kept = NoteRow {
                        note,
                        conversation_id: None,
                        confirmed: true,
                        everyone: true,
                    };
                    keep_note(connection, &kept, at)?;
                }
            }
            let sql = "DELETE FROM memory_proposals WHERE owner = ?1 AND origin = 'imported'";
            connection.execute(sql, [&person])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Keeps or lets go what an agent proposed. `text` is what the person chose after seeing what
    /// the page is now, and takes the place of what was proposed. One already answered is left as
    /// it is.
    ///
    /// # Errors
    ///
    /// Fails with [`StoreError::Changed`] when the page changed after the proposal was written and
    /// the person chose no text.
    pub async fn answer_proposal(
        &self,
        sight: Sight,
        answer: ProposalAnswer,
        at: i64,
    ) -> Result<(), StoreError> {
        let mask = self.mask();
        let change = move |connection: &Connection| {
            let ProposalAnswer {
                project_id,
                id,
                keep,
                text,
                everyone,
            } = answer;
            let sql = format!(
                "SELECT conversation_id, base_version, title_key, {PROPOSAL}, owner, until
                FROM memory_proposals r WHERE id = ?2 AND project_id = ?3 AND {SEEN}"
            );
            let found = connection
                .query_row(&sql, params![sight, id, project_id], |row| {
                    let conversation: Option<ConversationId> = row.get(0)?;
                    let base: u32 = row.get(1)?;
                    let key: Option<String> = row.get(2)?;
                    let owner: Option<PersonId> = row.get(13)?;
                    let until: Option<String> = row.get(14)?;
                    Ok((conversation, base, key, owner, until, read_proposal(row)?))
                })
                .optional()?;
            let Some((conversation_id, base, key, owner, until, proposal)) = found else {
                return Ok(());
            };
            if keep {
                let chosen = text.is_some();
                let proposed = proposal.text;
                // What they chose may come from what they read, of the proposal or of the page.
                let restored = |page: Option<&PageId>| -> Result<String, StoreError> {
                    let Some(text) = text else {
                        return Ok(proposed.clone());
                    };
                    let current = match page {
                        Some(id) => text_at(connection, id, None)?,
                        None => None,
                    };
                    let originals: Vec<&str> = [Some(proposed.as_str()), current.as_deref()]
                        .into_iter()
                        .flatten()
                        .collect();
                    mask.unmask(&originals, text)
                };
                match (proposal.title, key) {
                    (Some(title), Some(key)) => {
                        let current = match &proposal.page_id {
                            Some(page) => versioned(connection, page)?,
                            None => named(connection, &project_id, &key, owner.as_ref())?
                                .map(|(id, version, _)| (id, version)),
                        };
                        let version = current.as_ref().map_or(0, |(_, version)| *version);
                        if version != base && !chosen {
                            return Err(StoreError::Changed);
                        }
                        let text = restored(current.as_ref().map(|(id, _)| id))?;
                        let draft = PageDraft {
                            id: current.map_or_else(PageId::random, |(id, _)| id),
                            folder: proposal.folder,
                            title,
                            text,
                            version,
                        };
                        let origin = Origin {
                            agent_id: Some(proposal.agent_id),
                            conversation_id,
                            person: owner,
                        };
                        write_page(connection, &project_id, &draft, &origin, at)?;
                    }
                    _ => {
                        let text = restored(None)?;
                        let note = NewNote {
                            agent_id: proposal.agent_id,
                            owner,
                            text,
                            subject: proposal.subject,
                            origin: proposal.origin,
                            until,
                        };
                        let kept = NoteRow {
                            note: &note,
                            conversation_id: conversation_id.as_ref(),
                            confirmed: true,
                            everyone,
                        };
                        keep_note(connection, &kept, at)?;
                    }
                }
            }
            connection.execute("DELETE FROM memory_proposals WHERE id = ?1", [&id])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The notes of an agent the person sees, the latest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn notes(&self, agent_id: AgentId, sight: Sight) -> Result<Vec<Note>, StoreError> {
        self.read(move |connection| {
            let sql = format!(
                "SELECT id, text, at FROM memory_notes
                WHERE agent_id = ?2 AND {SEEN} AND archived_at IS NULL
                ORDER BY at DESC, seq DESC"
            );
            let mut statement = connection.prepare_cached(&sql)?;
            let notes = statement.query_map(params![sight, agent_id], read_note)?;
            Ok(notes.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// The notes a bot reaches with all the words of `text`, the archived ones too, the latest
    /// first. With few of those, also the ones with words close to them.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn search_notes(
        &self,
        agent_id: AgentId,
        sight: Sight,
        text: &str,
    ) -> Result<Vec<Note>, StoreError> {
        let text = text.to_owned();
        self.read(move |connection| {
            let sql = format!(
                "SELECT n.id, n.text, n.at FROM memory_note_words
                CROSS JOIN memory_notes n ON n.seq = memory_note_words.rowid
                WHERE memory_note_words MATCH ?2 AND {SEEN}
                    AND (n.agent_id = ?3 OR n.everyone OR n.pinned)
                ORDER BY memory_note_words.rowid DESC LIMIT ?4"
            );
            let mut statement = connection.prepare_cached(&sql)?;
            fuzzy::tolerant(
                connection,
                Vocabulary::Notes,
                &text,
                |wanted| {
                    statement
                        .query_map(params![sight, wanted, agent_id, MOST], read_note)?
                        .collect()
                },
                |one, other| one.id == other.id,
            )
        })
        .await
    }

    /// Removes a note the person sees, if it is still there, with what it was before.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_note(
        &self,
        sight: Sight,
        id: NoteId,
        by: PersonId,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            if note_changes::held(connection, sight.as_ref(), &id, None)? {
                return Ok(());
            }
            facts::set_aside(connection, sight.as_ref(), &id)?;
            binned::keeping(connection, Gone::Note(&id), &by, |connection| {
                let sql = format!(
                    "DELETE FROM memory_notes WHERE id = ?2 AND {SEEN}
                    RETURNING agent_id, owner, everyone OR pinned"
                );
                let removed = connection
                    .query_row(&sql, params![sight, id], |row| Told::read(row, 0))
                    .optional()?;
                if let Some(told) = removed {
                    told.forget(connection)?;
                }
                Ok(())
            })
        };
        self.writer.write(change).await
    }

    /// What to tell an agent is kept: the titles of its project, and the notes of the person it
    /// answers that are its own, everyone's or pinned. Nothing is asked of the archive.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn kept(
        &self,
        project_id: ProjectId,
        agent_id: AgentId,
        sight: Sight,
        today: String,
    ) -> Result<Kept, StoreError> {
        self.read(move |connection| {
            let seen = seen("p", 3);
            let sql = format!(
                "SELECT title FROM memory_pages p WHERE project_id = ?1 AND {seen}
                ORDER BY changed_at DESC LIMIT ?2"
            );
            let titles = connection
                .prepare_cached(&sql)?
                .query_map(params![project_id, BRIEF_PAGES, sight], |row| row.get(0))?
                .collect::<Result<_, _>>()?;
            let sql = format!(
                "SELECT text, pinned, confirmed FROM memory_notes
                WHERE {SEEN} AND archived_at IS NULL AND (agent_id = ?2 OR everyone OR pinned)
                    AND (until IS NULL OR until >= ?4)
                ORDER BY pinned DESC, at DESC, seq DESC LIMIT ?3"
            );
            let notes = connection
                .prepare_cached(&sql)?
                .query_map(params![sight, agent_id, BRIEF_NOTES, today], |row| {
                    Ok(KeptNote {
                        text: row.get(0)?,
                        pinned: row.get(1)?,
                        confirmed: row.get(2)?,
                    })
                })?
                .collect::<Result<_, _>>()?;
            Ok(Kept { titles, notes })
        })
        .await
    }
}

/// What the person answers to a proposal.
#[derive(Debug, Clone)]
pub struct ProposalAnswer {
    pub project_id: ProjectId,
    pub id: ProposalId,
    pub keep: bool,
    /// What the person chose instead of what was proposed.
    pub text: Option<String>,
    /// A note is for every bot, not only the one that proposed it.
    pub everyone: bool,
}

/// The columns of a proposal, after the three that only answering needs.
const PROPOSAL: &str = "r.id, r.agent_id, r.at, r.page_id, r.folder, r.title, r.text,
    r.subject, r.origin, r.title IS NOT NULL AND r.base_version != ifnull(
        (SELECT p.version FROM memory_pages p WHERE p.id = r.page_id OR r.page_id IS NULL
            AND p.project_id = r.project_id AND p.title_key IN
            (r.title_key, r.owner || char(31) || r.title_key) ORDER BY p.owner IS NULL LIMIT 1), 0)";

fn waiting(
    connection: &Connection,
    project_id: &ProjectId,
    sight: Option<&PersonId>,
) -> rusqlite::Result<Vec<Proposal>> {
    let sql = format!(
        "SELECT NULL, NULL, NULL, {PROPOSAL} FROM memory_proposals r
        WHERE r.project_id = ?2 AND {SEEN} ORDER BY r.at, r.id"
    );
    let mut statement = connection.prepare_cached(&sql)?;
    let proposals = statement.query_map(params![sight, project_id], read_proposal)?;
    proposals.collect()
}

fn read_proposal(row: &Row<'_>) -> rusqlite::Result<Proposal> {
    Ok(Proposal {
        id: row.get(3)?,
        agent_id: row.get(4)?,
        at: row.get(5)?,
        page_id: row.get(6)?,
        folder: row.get(7)?,
        title: row.get(8)?,
        text: row.get(9)?,
        subject: row.get(10)?,
        origin: row.get(11)?,
        stale: row.get(12)?,
    })
}

fn read_note(row: &Row<'_>) -> rusqlite::Result<Note> {
    Ok(Note {
        id: row.get(0)?,
        text: row.get(1)?,
        at: row.get(2)?,
    })
}

/// The page of a title: its id, version and folder.
fn versioned(connection: &Connection, id: &PageId) -> rusqlite::Result<Option<(PageId, u32)>> {
    let sql = "SELECT id, version FROM memory_pages WHERE id = ?1";
    connection
        .query_row(sql, [id], |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()
}

/// Refuses one more proposal of an agent with too many waiting.
pub(crate) fn make_room(
    connection: &Connection,
    table: &str,
    agent_id: Option<&AgentId>,
) -> Result<(), StoreError> {
    // What the person brought from elsewhere is theirs to review, not the agent asking for more.
    let brought = if table == "memory_proposals" {
        " AND origin <> 'imported'"
    } else {
        ""
    };
    let sql = format!("SELECT count(*) >= ?2 FROM {table} WHERE agent_id = ?1{brought}");
    if connection.query_row(&sql, params![agent_id, MOST_WAITING], |row| row.get(0))? {
        return Err(StoreError::NoRoom("proposals"));
    }
    Ok(())
}

/// The same sentence written twice differs only in case and spacing.
fn alike(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_end_matches('.')
        .to_lowercase()
}

/// Proposes a note, as a bot did or as it was brought from elsewhere.
pub(crate) fn insert_proposed(
    connection: &Connection,
    project_id: &ProjectId,
    conversation_id: Option<&ConversationId>,
    note: &NewNote,
    at: i64,
) -> rusqlite::Result<()> {
    let sql = "INSERT INTO memory_proposals (id, project_id, agent_id, conversation_id, at,
            base_version, folder, text, owner, subject, origin, until)
        VALUES (?1, ?2, ?3, ?4, ?5, 0, '', ?6, ?7, ?8, ?9, ?10)";
    connection.prepare_cached(sql)?.execute(params![
        ProposalId::random(),
        project_id,
        note.agent_id,
        conversation_id,
        at,
        note.text,
        note.owner,
        note.subject,
        note.origin,
        note.until
    ])?;
    Ok(())
}

/// A note with what is settled when it is kept.
struct NoteRow<'a> {
    note: &'a NewNote,
    conversation_id: Option<&'a ConversationId>,
    confirmed: bool,
    everyone: bool,
}

fn keep_note(connection: &Connection, row: &NoteRow<'_>, at: i64) -> Result<(), StoreError> {
    let note = row.note;
    let sql = "SELECT count(*) >= ?2 FROM memory_notes
        WHERE agent_id = ?1 AND archived_at IS NULL";
    if connection.query_row(sql, params![note.agent_id, MOST_NOTES], |one| one.get(0))? {
        return Err(StoreError::NoRoom("notes"));
    }
    // Who wrote it: whose it is, or who last asked in the conversation it came from.
    let sql = "INSERT INTO memory_notes (id, agent_id, conversation_id, text, at, owner, subject,
            origin, confirmed, everyone, used_at, until, by_person)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?5, ?11,
            coalesce(?6, (SELECT ifnull(person_id, 'owner') FROM messages
                WHERE conversation_id = ?3 AND agent_id IS NULL ORDER BY seq DESC LIMIT 1)))";
    connection.execute(
        sql,
        params![
            NoteId::random(),
            note.agent_id,
            row.conversation_id,
            note.text,
            at,
            note.owner,
            note.subject,
            note.origin,
            row.confirmed,
            row.everyone,
            note.until
        ],
    )?;
    Ok(())
}
