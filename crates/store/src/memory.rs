//! The pages a team keeps about a project, their versions and who mentions whom.
//!
//! A change says which version it was written from, and one written from an older version is
//! refused: nothing is ever overwritten without being seen.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use crate::{
    AgentId, ConversationId, PageId, PersonId, ProjectId, Sight, Store, StoreError,
    access::{owner_of_new, seen},
    binned::{self, Gone},
    briefing::{self, Whose},
    fuzzy::{self, Vocabulary},
    search::{AROUND, END, MOST, RANKED, START, parts},
};

/// Versions kept of each page, besides the current one.
pub(crate) const KEPT_VERSIONS: u32 = 50;

/// A page as it is to be saved.
#[derive(Debug, Clone, Deserialize)]
pub struct PageDraft {
    pub id: PageId,
    pub folder: String,
    pub title: String,
    pub text: String,
    /// The version it was written from, 0 for a new page.
    pub version: u32,
}

/// Who a change comes from. Nobody named: the person.
#[derive(Debug, Clone, Default)]
pub struct Origin {
    pub agent_id: Option<AgentId>,
    pub conversation_id: Option<ConversationId>,
    /// Who writes outside a conversation: a new page is theirs.
    pub person: Option<PersonId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PageName {
    pub id: PageId,
    pub title: String,
}

/// The conversation something came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Source {
    pub id: ConversationId,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryPage {
    pub id: PageId,
    pub folder: String,
    pub title: String,
    pub text: String,
    pub version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<AgentId>,
    pub at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conversation: Option<Source>,
    /// It came from something the person took away since.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub source_taken: bool,
    /// The pages that mention it.
    pub mentions: Vec<PageName>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageVersion {
    pub version: u32,
    pub folder: String,
    pub title: String,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<AgentId>,
    pub at: i64,
}

/// A page that has the words, with the piece of it where they are.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PageFound {
    pub id: PageId,
    pub title: String,
    pub before: String,
    #[serde(rename = "match")]
    pub matched: String,
    pub after: String,
}

impl Store {
    /// Creates a page in a project, or changes one of it.
    ///
    /// # Errors
    ///
    /// Fails with [`StoreError::Changed`] when the page is no longer at the version the draft was
    /// written from, with [`StoreError::Taken`] when another page has the title, and when there is
    /// no such page or project.
    pub async fn save_page(
        &self,
        project_id: ProjectId,
        draft: PageDraft,
        origin: Origin,
        at: i64,
    ) -> Result<(), StoreError> {
        let mask = self.mask();
        let change = move |connection: &Connection| {
            let mut draft = draft;
            // Of another version nothing is put back: writing it is refused as changed.
            let before = text_at(connection, &draft.id, Some(draft.version))?;
            draft.text = mask.unmask(before.as_deref().as_slice(), draft.text)?;
            write_page(connection, &project_id, &draft, &origin, at)
        };
        self.writer.write(change).await
    }

    /// Removes a page with its versions, if it is still there.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_page(
        &self,
        project_id: ProjectId,
        id: PageId,
        by: PersonId,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            binned::keeping(connection, Gone::Page(&id), &by, |connection| {
                let sql = "DELETE FROM memory_pages WHERE id = ?1 AND project_id = ?2";
                if connection.execute(sql, params![id, project_id])? > 0 {
                    briefing::forget(connection, Whose::Project(project_id.as_str()))?;
                }
                Ok(())
            })
        };
        self.writer.write(change).await
    }

    /// # Errors
    ///
    /// Fails when the project has no such page.
    pub async fn page(&self, project_id: ProjectId, id: PageId) -> Result<MemoryPage, StoreError> {
        self.read(move |connection| {
            let filter = "p.id = ?2";
            select_page(connection, &project_id, filter, &id)?.ok_or(StoreError::NotFound("page"))
        })
        .await
    }

    /// The page of a title that `sight` sees, however it is written: their own before one of
    /// everybody.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn page_named(
        &self,
        project_id: ProjectId,
        title: &str,
        sight: Sight,
    ) -> Result<Option<MemoryPage>, StoreError> {
        let title = title.to_owned();
        self.read(move |connection| {
            let Some((id, ..)) = named(connection, &project_id, &title, sight.as_ref())? else {
                return Ok(None);
            };
            Ok(select_page(connection, &project_id, "p.id = ?2", &id)?)
        })
        .await
    }

    /// What a page was before, the latest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn page_versions(
        &self,
        project_id: ProjectId,
        id: PageId,
    ) -> Result<Vec<PageVersion>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT v.version, v.folder, v.title, v.text, v.agent_id, v.changed_at
                FROM memory_versions v JOIN memory_pages p ON p.id = v.page_id
                WHERE v.page_id = ?1 AND p.project_id = ?2 ORDER BY v.version DESC";
            let mut statement = connection.prepare_cached(sql)?;
            let versions = statement.query_map(params![id, project_id], read_version)?;
            Ok(versions.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Makes a page what it was at a version. What it is now stays among its versions.
    ///
    /// # Errors
    ///
    /// Fails when there is no such version, or another page has its title now.
    pub async fn restore_page(
        &self,
        project_id: ProjectId,
        id: PageId,
        version: u32,
        at: i64,
    ) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "SELECT v.folder, v.title, v.text, p.version
                FROM memory_versions v JOIN memory_pages p ON p.id = v.page_id
                WHERE v.page_id = ?1 AND v.version = ?2 AND p.project_id = ?3";
            let draft = connection
                .query_row(sql, params![id, version, project_id], |row| {
                    Ok(PageDraft {
                        id: id.clone(),
                        folder: row.get(0)?,
                        title: row.get(1)?,
                        text: row.get(2)?,
                        version: row.get(3)?,
                    })
                })
                .optional()?
                .ok_or(StoreError::NotFound("version"))?;
            write_page(connection, &project_id, &draft, &Origin::default(), at)
        };
        self.writer.write(change).await
    }

    /// The pages `sight` sees with all the words of `text`, the last one by how it begins, the best
    /// first. With few of those, also the ones with words close to them.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn search_pages(
        &self,
        project_id: ProjectId,
        text: &str,
        sight: Sight,
    ) -> Result<Vec<PageFound>, StoreError> {
        let text = text.to_owned();
        self.read(move |connection| {
            // A word in the title counts for much more than one in the text.
            let seen = seen("p", 8);
            let sql = format!(
                "SELECT id, title, piece FROM (
                    SELECT p.id, p.title,
                        snippet(memory_page_words, 1, ?3, ?4, '…', ?5) AS piece,
                        bm25(memory_page_words, 10.0, 1.0) AS score
                    FROM memory_page_words
                    CROSS JOIN memory_pages p ON p.seq = memory_page_words.rowid
                    WHERE memory_page_words MATCH ?1 AND p.project_id = ?2 AND {seen}
                    ORDER BY memory_page_words.rowid DESC LIMIT ?6
                ) ORDER BY score, title LIMIT ?7"
            );
            let mut statement = connection.prepare_cached(&sql)?;
            let run = |wanted: &str| {
                let parameters = params![
                    wanted,
                    project_id,
                    START.to_string(),
                    END.to_string(),
                    AROUND,
                    RANKED,
                    MOST,
                    sight
                ];
                statement
                    .query_map(parameters, |row| {
                        let piece: String = row.get(2)?;
                        let (before, matched, after) = parts(&piece);
                        Ok(PageFound {
                            id: row.get(0)?,
                            title: row.get(1)?,
                            before,
                            matched,
                            after,
                        })
                    })?
                    .collect()
            };
            fuzzy::tolerant(connection, Vocabulary::Pages, &text, run, |one, other| {
                one.id == other.id
            })
        })
        .await
    }
}

/// Saves a page, keeping what it was before. Saving what it already is changes nothing, so that
/// sending a change again after a lost answer is harmless.
/// The text a page has now, when it is at `version`, or whatever its version.
pub(crate) fn text_at(
    connection: &Connection,
    id: &PageId,
    version: Option<u32>,
) -> rusqlite::Result<Option<String>> {
    let sql = "SELECT text FROM memory_pages WHERE id = ?1 AND version = ifnull(?2, version)";
    connection
        .prepare_cached(sql)?
        .query_row(params![id, version], |row| row.get(0))
        .optional()
}

pub(crate) fn write_page(
    connection: &Connection,
    project_id: &ProjectId,
    draft: &PageDraft,
    origin: &Origin,
    at: i64,
) -> Result<(), StoreError> {
    let PageDraft {
        id,
        folder,
        title,
        text,
        version,
    } = draft;
    let sql = "SELECT project_id, version, folder = ?2 AND title = ?3 AND text = ?4, title <> ?3,
            owner
        FROM memory_pages WHERE id = ?1";
    let current: Option<(ProjectId, u32, bool, bool, Option<PersonId>)> = connection
        .query_row(sql, params![id, folder, title, text], |row| row.try_into())
        .optional()?;
    // A page stays whose it was; a new one is of whom the conversation it came from is.
    let owner = match &current {
        Some((.., owner)) => owner.clone(),
        None => written_for(connection, origin)?,
    };
    // The old title is gone, and a kept text may hold it.
    let renamed = matches!(current, Some((.., true, _)));
    let next = match current {
        None if *version == 0 => 1,
        None => return Err(StoreError::NotFound("page")),
        Some((of, ..)) if of != *project_id => return Err(StoreError::NotFound("page")),
        Some((_, _, true, ..)) => return Ok(()),
        Some((_, current, ..)) if current != *version => return Err(StoreError::Changed),
        Some((_, current, ..)) => {
            let sql = "INSERT INTO memory_versions
                SELECT id, version, folder, title, text, agent_id, changed_at
                FROM memory_pages WHERE id = ?1";
            connection.execute(sql, [id])?;
            let sql = "DELETE FROM memory_versions WHERE page_id = ?1 AND version <= ?2";
            connection.execute(sql, params![id, current.saturating_sub(KEPT_VERSIONS)])?;
            current + 1
        }
    };
    let sql = "INSERT INTO memory_pages (id, project_id, folder, title, title_key, text, version,
            agent_id, conversation_id, changed_at, owner)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
        ON CONFLICT (id) DO UPDATE SET folder = ?3, title = ?4, title_key = ?5, text = ?6,
            version = ?7, agent_id = ?8, conversation_id = coalesce(?9, conversation_id),
            changed_at = ?10";
    connection.execute(
        sql,
        params![
            id,
            project_id,
            folder,
            title,
            stored_key(title, owner.as_ref()),
            text,
            next,
            origin.agent_id,
            origin.conversation_id,
            at,
            owner
        ],
    )?;
    if renamed {
        briefing::forget(connection, Whose::Project(project_id.as_str()))?;
    }
    connection.execute("DELETE FROM memory_links WHERE page_id = ?1", [id])?;
    let sql = "INSERT OR IGNORE INTO memory_links VALUES (?1, ?2)";
    let mut link = connection.prepare_cached(sql)?;
    for target in links(text) {
        link.execute(params![id, title_key(target)])?;
    }
    Ok(())
}

/// The title as links name it.
pub(crate) fn title_key(title: &str) -> String {
    title.trim().to_lowercase()
}

/// The title as pages are told apart by it: a person's own pages are apart from those of the same
/// name that are not theirs, so that a name taken never tells of a page one may not see.
fn stored_key(title: &str, owner: Option<&PersonId>) -> String {
    match owner {
        Some(owner) => format!("{owner}\u{1f}{}", title_key(title)),
        None => title_key(title),
    }
}

/// Whom a new page is of.
pub(crate) fn written_for(
    connection: &Connection,
    origin: &Origin,
) -> rusqlite::Result<Option<PersonId>> {
    let Some(conversation_id) = &origin.conversation_id else {
        return match &origin.person {
            Some(person) => owner_of_new(connection, person),
            None => Ok(None),
        };
    };
    let sql = "SELECT owner FROM conversations WHERE id = ?1";
    Ok(connection
        .query_row(sql, [conversation_id], |row| row.get(0))
        .optional()?
        .flatten())
}

/// The id, version and folder of the page of a title that `person` sees, their own first.
pub(crate) fn named(
    connection: &Connection,
    project_id: &ProjectId,
    title: &str,
    person: Option<&PersonId>,
) -> rusqlite::Result<Option<(PageId, u32, String)>> {
    let sql = "SELECT id, version, folder FROM memory_pages
        WHERE project_id = ?1 AND title_key IN (?2, ?3) ORDER BY owner IS NULL";
    connection
        .prepare_cached(sql)?
        .query_row(
            params![project_id, stored_key(title, person), title_key(title)],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()
}

/// The titles a text mentions as `[[Title]]`.
fn links(text: &str) -> impl Iterator<Item = &str> {
    text.split("[[").skip(1).filter_map(|rest| {
        let (target, _) = rest.split_once("]]")?;
        (!target.trim().is_empty() && !target.contains(['[', '\n'])).then_some(target)
    })
}

fn select_page(
    connection: &Connection,
    project_id: &ProjectId,
    filter: &str,
    value: &dyn rusqlite::ToSql,
) -> rusqlite::Result<Option<MemoryPage>> {
    let sql = format!(
        "SELECT p.id, p.folder, p.title, p.text, p.version, p.agent_id, p.changed_at,
            c.id, c.title, p.owner, p.source_taken
        FROM memory_pages p LEFT JOIN conversations c ON c.id = p.conversation_id
        WHERE p.project_id = ?1 AND {filter}"
    );
    let found = connection
        .prepare_cached(&sql)?
        .query_row(params![project_id, value], |row| {
            Ok((read_page(row)?, row.get::<_, Option<PersonId>>(9)?))
        })
        .optional()?;
    let Some((mut page, owner)) = found else {
        return Ok(None);
    };
    // Only those whoever sees this page sees too.
    let seen = seen("p", 4);
    let sql = format!(
        "SELECT p.id, p.title FROM memory_links l JOIN memory_pages p ON p.id = l.page_id
        WHERE l.target_key = ?1 AND p.project_id = ?2 AND p.id != ?3 AND {seen}
        ORDER BY p.title COLLATE NOCASE"
    );
    let mut statement = connection.prepare_cached(&sql)?;
    let key = title_key(&page.title);
    let mentions = statement.query_map(params![key, project_id, page.id, owner], |row| {
        Ok(PageName {
            id: row.get(0)?,
            title: row.get(1)?,
        })
    })?;
    page.mentions = mentions.collect::<Result<_, _>>()?;
    Ok(Some(page))
}

fn read_page(row: &Row<'_>) -> rusqlite::Result<MemoryPage> {
    let source: Option<ConversationId> = row.get(7)?;
    Ok(MemoryPage {
        id: row.get(0)?,
        folder: row.get(1)?,
        title: row.get(2)?,
        text: row.get(3)?,
        version: row.get(4)?,
        agent_id: row.get(5)?,
        at: row.get(6)?,
        conversation: match source {
            Some(id) => Some(Source {
                id,
                title: row.get(8)?,
            }),
            None => None,
        },
        source_taken: row.get(10)?,
        mentions: Vec::new(),
    })
}

fn read_version(row: &Row<'_>) -> rusqlite::Result<PageVersion> {
    Ok(PageVersion {
        version: row.get(0)?,
        folder: row.get(1)?,
        title: row.get(2)?,
        text: row.get(3)?,
        agent_id: row.get(4)?,
        at: row.get(5)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_whole_names_between_two_brackets_are_links() {
        let text = "veja [[Regras do código]] e [[ Pix ]], não [[a\nb]] nem [[]] nem [isto]";

        assert_eq!(
            links(text).collect::<Vec<_>>(),
            ["Regras do código", " Pix "]
        );
    }
}
