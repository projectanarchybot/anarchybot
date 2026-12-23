//! The pages a team keeps about a project, their versions and who mentions whom.
//!
//! A change says which version it was written from, and one written from an older version is
//! refused: nothing is ever overwritten without being seen.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use crate::{
    AgentId, ConversationId, PageId, ProjectId, Store, StoreError,
    briefing::{self, Whose},
    fuzzy::{self, Vocabulary},
    search::{AROUND, END, MOST, RANKED, START, parts, query},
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
        let change =
            move |connection: &Connection| write_page(connection, &project_id, &draft, &origin, at);
        self.writer.write(change).await
    }

    /// Removes a page with its versions, if it is still there.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_page(&self, project_id: ProjectId, id: PageId) -> Result<(), StoreError> {
        let change = move |connection: &Connection| {
            let sql = "DELETE FROM memory_pages WHERE id = ?1 AND project_id = ?2";
            if connection.execute(sql, params![id, project_id])? > 0 {
                briefing::forget(connection, Whose::Project(project_id.as_str()))?;
            }
            Ok(())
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

    /// The page of a title, however it is written.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn page_named(
        &self,
        project_id: ProjectId,
        title: &str,
    ) -> Result<Option<MemoryPage>, StoreError> {
        let key = title_key(title);
        self.read(move |connection| {
            let filter = "p.title_key = ?2";
            Ok(select_page(connection, &project_id, filter, &key)?)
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

    /// The pages with all the words of `text`, the last one by how it begins, the best first. With
    /// few of those, also the ones with words close to them.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn search_pages(
        &self,
        project_id: ProjectId,
        text: &str,
    ) -> Result<Vec<PageFound>, StoreError> {
        let text = text.to_owned();
        self.read(move |connection| {
            // A word in the title counts for much more than one in the text.
            let sql = "SELECT id, title, piece FROM (
                    SELECT p.id, p.title,
                        snippet(memory_page_words, 1, ?3, ?4, '…', ?5) AS piece,
                        bm25(memory_page_words, 10.0, 1.0) AS score
                    FROM memory_page_words
                    CROSS JOIN memory_pages p ON p.seq = memory_page_words.rowid
                    WHERE memory_page_words MATCH ?1 AND p.project_id = ?2
                    ORDER BY memory_page_words.rowid DESC LIMIT ?6
                ) ORDER BY score, title LIMIT ?7";
            let mut statement = connection.prepare_cached(sql)?;
            let run = |wanted: &str| {
                let parameters = params![
                    wanted,
                    project_id,
                    START.to_string(),
                    END.to_string(),
                    AROUND,
                    RANKED,
                    MOST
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
    let sql = "SELECT project_id, version, folder = ?2 AND title = ?3 AND text = ?4, title <> ?3
        FROM memory_pages WHERE id = ?1";
    let current: Option<(ProjectId, u32, bool, bool)> = connection
        .query_row(sql, params![id, folder, title, text], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })
        .optional()?;
    // The old title is gone, and a kept text may hold it.
    let renamed = matches!(current, Some((.., true)));
    let next = match current {
        None if *version == 0 => 1,
        None => return Err(StoreError::NotFound("page")),
        Some((of, ..)) if of != *project_id => return Err(StoreError::NotFound("page")),
        Some((.., true, _)) => return Ok(()),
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
            agent_id, conversation_id, changed_at)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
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
            title_key(title),
            text,
            next,
            origin.agent_id,
            origin.conversation_id,
            at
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

/// The title as pages are told apart by it.
pub(crate) fn title_key(title: &str) -> String {
    title.trim().to_lowercase()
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
            c.id, c.title, p.title_key
        FROM memory_pages p LEFT JOIN conversations c ON c.id = p.conversation_id
        WHERE p.project_id = ?1 AND {filter}"
    );
    let found = connection
        .prepare_cached(&sql)?
        .query_row(params![project_id, value], |row| {
            Ok((read_page(row)?, row.get::<_, String>(9)?))
        })
        .optional()?;
    let Some((mut page, key)) = found else {
        return Ok(None);
    };
    let sql = "SELECT p.id, p.title FROM memory_links l JOIN memory_pages p ON p.id = l.page_id
        WHERE l.target_key = ?1 AND p.project_id = ?2 AND p.id != ?3 ORDER BY p.title_key";
    let mut statement = connection.prepare_cached(sql)?;
    let mentions = statement.query_map(params![key, project_id, page.id], |row| {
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
