//! The notes of each agent, and what an agent wants to keep while the person has not said yes.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;

use crate::{
    AgentId, ConversationId, NoteId, Origin, PageDraft, PageId, ProjectId, ProposalId, Store,
    StoreError,
    briefing::{self, Whose},
    memory::{title_key, write_page},
    search::{MOST, query},
};

/// Notes an agent may keep.
const MOST_NOTES: u32 = 500;
/// Proposals of one agent that may wait for the person.
pub(crate) const MOST_WAITING: u32 = 20;
/// Titles and notes read to tell an agent what is kept. More than fit in what it is told.
const BRIEF_PAGES: u32 = 100;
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

/// What an agent is told is kept, newest first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Kept {
    pub titles: Vec<String>,
    pub notes: Vec<String>,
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
    pub async fn memory(&self, project_id: ProjectId) -> Result<MemoryOverview, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT id, folder, title FROM memory_pages WHERE project_id = ?1
                ORDER BY folder, title_key";
            let pages = connection
                .prepare_cached(sql)?
                .query_map([&project_id], |row| {
                    Ok(PageListing {
                        id: row.get(0)?,
                        folder: row.get(1)?,
                        title: row.get(2)?,
                    })
                })?
                .collect::<Result<_, _>>()?;
            let sql = "SELECT n.agent_id, count(*) FROM memory_notes n
                JOIN agents a ON a.id = n.agent_id AND a.removed_at IS NULL
                GROUP BY n.agent_id ORDER BY min(a.created_at)";
            let notes = connection
                .prepare_cached(sql)?
                .query_map([], |row| {
                    Ok(NoteCount {
                        agent_id: row.get(0)?,
                        count: row.get(1)?,
                    })
                })?
                .collect::<Result<_, _>>()?;
            let proposals = waiting(connection, &project_id)?;
            Ok(MemoryOverview {
                pages,
                notes,
                proposals,
            })
        })
        .await
    }

    /// How many proposals wait for the person in a project.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn proposals_waiting(&self, project_id: ProjectId) -> Result<u32, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT count(*) FROM memory_proposals WHERE project_id = ?1";
            Ok(connection
                .prepare_cached(sql)?
                .query_row([project_id], |row| row.get(0))?)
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
        let change = move |connection: &Connection| {
            let key = title_key(&page.title);
            let current = named(connection, &project_id, &key)?;
            let version = current.as_ref().map_or(0, |(_, version, _)| *version);
            if version != page.version {
                return Err(StoreError::Changed);
            }
            let page_id = current.as_ref().map(|(id, ..)| id.clone());
            let folder = page
                .folder
                .or_else(|| current.map(|(.., folder)| folder))
                .unwrap_or_default();
            if now {
                let draft = PageDraft {
                    id: page_id.unwrap_or_else(PageId::random),
                    folder,
                    title: page.title,
                    text: page.text,
                    version,
                };
                return write_page(connection, &project_id, &draft, &origin, at);
            }
            let sql = "DELETE FROM memory_proposals
                WHERE project_id = ?1 AND agent_id = ?2 AND title_key = ?3";
            connection.execute(sql, params![project_id, origin.agent_id, key])?;
            make_room(connection, "memory_proposals", origin.agent_id.as_ref())?;
            let sql = "INSERT INTO memory_proposals
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)";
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
                    page.text
                ],
            )?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// Keeps a note of an agent when `now`, and otherwise leaves it for the person to say.
    ///
    /// # Errors
    ///
    /// Fails with [`StoreError::NoRoom`] when the agent has too many, or too much already waits.
    pub async fn propose_note(
        &self,
        project_id: ProjectId,
        agent_id: AgentId,
        conversation_id: ConversationId,
        text: String,
        now: bool,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            if now {
                return keep_note(connection, &agent_id, Some(&conversation_id), &text, at);
            }
            make_room(connection, "memory_proposals", Some(&agent_id))?;
            let sql = "INSERT INTO memory_proposals
                VALUES (?1, ?2, ?3, ?4, ?5, NULL, 0, '', NULL, NULL, ?6)";
            connection.execute(
                sql,
                params![
                    ProposalId::random(),
                    project_id,
                    agent_id,
                    conversation_id,
                    at,
                    text
                ],
            )?;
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
        project_id: ProjectId,
        id: ProposalId,
        keep: bool,
        text: Option<String>,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let filter = "id = ?1 AND project_id = ?2";
            let sql = format!(
                "SELECT conversation_id, base_version, title_key, {PROPOSAL}
                FROM memory_proposals r WHERE {filter}"
            );
            let found = connection
                .query_row(&sql, params![id, project_id], |row| {
                    let conversation: Option<ConversationId> = row.get(0)?;
                    let base: u32 = row.get(1)?;
                    let key: Option<String> = row.get(2)?;
                    Ok((conversation, base, key, read_proposal(row)?))
                })
                .optional()?;
            let Some((conversation_id, base, key, proposal)) = found else {
                return Ok(());
            };
            if keep {
                let chosen = text.is_some();
                let text = text.unwrap_or(proposal.text);
                match (proposal.title, key) {
                    (Some(title), Some(key)) => {
                        let current = match &proposal.page_id {
                            Some(page) => versioned(connection, page)?,
                            None => named(connection, &project_id, &key)?
                                .map(|(id, version, _)| (id, version)),
                        };
                        let version = current.as_ref().map_or(0, |(_, version)| *version);
                        if version != base && !chosen {
                            return Err(StoreError::Changed);
                        }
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
                        };
                        write_page(connection, &project_id, &draft, &origin, at)?;
                    }
                    _ => keep_note(
                        connection,
                        &proposal.agent_id,
                        conversation_id.as_ref(),
                        &text,
                        at,
                    )?,
                }
            }
            connection.execute("DELETE FROM memory_proposals WHERE id = ?1", [&id])?;
            Ok(())
        };
        self.writer.write(change).await
    }

    /// The notes of an agent, the latest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn notes(&self, agent_id: AgentId) -> Result<Vec<Note>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT id, text, at FROM memory_notes WHERE agent_id = ?1
                ORDER BY at DESC, seq DESC";
            let mut statement = connection.prepare_cached(sql)?;
            let notes = statement.query_map([agent_id], read_note)?;
            Ok(notes.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// The notes of an agent with all the words of `text`, the latest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn search_notes(
        &self,
        agent_id: AgentId,
        text: &str,
    ) -> Result<Vec<Note>, StoreError> {
        let Some(wanted) = query(text) else {
            return Ok(Vec::new());
        };
        self.read(move |connection| {
            let sql = "SELECT n.id, n.text, n.at FROM memory_note_words
                CROSS JOIN memory_notes n ON n.seq = memory_note_words.rowid
                WHERE memory_note_words MATCH ?1 AND n.agent_id = ?2
                ORDER BY memory_note_words.rowid DESC LIMIT ?3";
            let mut statement = connection.prepare_cached(sql)?;
            let notes = statement.query_map(params![wanted, agent_id, MOST], read_note)?;
            Ok(notes.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Removes a note, if it is still there.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_note(&self, id: NoteId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM memory_notes WHERE id = ?1 RETURNING agent_id";
            let agent: Option<AgentId> = connection
                .query_row(sql, [&id], |row| row.get(0))
                .optional()?;
            if let Some(agent) = agent {
                briefing::forget(connection, Whose::Agent(agent.as_str()))?;
            }
            Ok(())
        };
        self.writer.write(change).await
    }

    /// What to tell an agent is kept: the titles of its project and its own notes.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn kept(&self, project_id: ProjectId, agent_id: AgentId) -> Result<Kept, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT title FROM memory_pages WHERE project_id = ?1
                ORDER BY changed_at DESC LIMIT ?2";
            let titles = connection
                .prepare_cached(sql)?
                .query_map(params![project_id, BRIEF_PAGES], |row| row.get(0))?
                .collect::<Result<_, _>>()?;
            let sql = "SELECT text FROM memory_notes WHERE agent_id = ?1
                ORDER BY at DESC, seq DESC LIMIT ?2";
            let notes = connection
                .prepare_cached(sql)?
                .query_map(params![agent_id, BRIEF_NOTES], |row| row.get(0))?
                .collect::<Result<_, _>>()?;
            Ok(Kept { titles, notes })
        })
        .await
    }
}

/// The columns of a proposal, after the three that only answering needs.
const PROPOSAL: &str = "r.id, r.agent_id, r.at, r.page_id, r.folder, r.title, r.text,
    r.title IS NOT NULL AND r.base_version != ifnull(
        (SELECT p.version FROM memory_pages p WHERE p.id = r.page_id OR r.page_id IS NULL
            AND p.project_id = r.project_id AND p.title_key = r.title_key), 0)";

fn waiting(connection: &Connection, project_id: &ProjectId) -> rusqlite::Result<Vec<Proposal>> {
    let sql = format!(
        "SELECT NULL, NULL, NULL, {PROPOSAL} FROM memory_proposals r
        WHERE r.project_id = ?1 ORDER BY r.at, r.id"
    );
    let mut statement = connection.prepare_cached(&sql)?;
    let proposals = statement.query_map([project_id], read_proposal)?;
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
        stale: row.get(10)?,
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
fn named(
    connection: &Connection,
    project_id: &ProjectId,
    key: &str,
) -> rusqlite::Result<Option<(PageId, u32, String)>> {
    let sql = "SELECT id, version, folder FROM memory_pages
        WHERE project_id = ?1 AND title_key = ?2";
    connection
        .query_row(sql, params![project_id, key], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })
        .optional()
}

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
    let sql = format!("SELECT count(*) >= ?2 FROM {table} WHERE agent_id = ?1");
    if connection.query_row(&sql, params![agent_id, MOST_WAITING], |row| row.get(0))? {
        return Err(StoreError::NoRoom("proposals"));
    }
    Ok(())
}

fn keep_note(
    connection: &Connection,
    agent_id: &AgentId,
    conversation_id: Option<&ConversationId>,
    text: &str,
    at: i64,
) -> Result<(), StoreError> {
    let sql = "SELECT count(*) >= ?2 FROM memory_notes WHERE agent_id = ?1";
    if connection.query_row(sql, params![agent_id, MOST_NOTES], |row| row.get(0))? {
        return Err(StoreError::NoRoom("notes"));
    }
    let sql = "INSERT INTO memory_notes (id, agent_id, conversation_id, text, at)
        VALUES (?1, ?2, ?3, ?4, ?5)";
    connection.execute(
        sql,
        params![NoteId::random(), agent_id, conversation_id, text, at],
    )?;
    Ok(())
}
