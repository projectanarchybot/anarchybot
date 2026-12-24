//! Where the words of a message are in what a person keeps, and what was already put before a bot
//! in a conversation. Only queries: what of it is worth bringing is judged by who asks.

use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension, Params, params};

use crate::{
    AgentId, ConversationId, PersonId, ProjectId, Sight, Store, StoreError,
    access::seen,
    fuzzy::{self, Vocabulary},
};

/// A word in more than one of so many of what is kept tells nothing apart.
const COMMON_ONE_IN: u32 = 10;
/// However little is kept, a word in this many of it is not yet common.
const FEWEST_COMMON: u32 = 8;
/// However much is kept, a word in this many of it is common, so that reading where it is never
/// takes long.
const MOST_COMMON: u32 = 200;
/// How much kept is counted: past it, what is common does not change.
const MOST_COUNTED: u32 = MOST_COMMON * COMMON_ONE_IN;

/// Whose memory is looked in, and for which bot.
#[derive(Debug, Clone)]
pub struct Searcher {
    pub project_id: ProjectId,
    pub agent_id: AgentId,
    pub sight: Sight,
    /// The day it is for the person, `YYYY-MM-DD`: a note whose last day passed is not brought.
    pub today: String,
}

/// Where one word is: the rows of what has any of the ways it may be written.
#[derive(Debug, Clone, Default)]
pub struct Having {
    pub notes: Vec<i64>,
    pub pages: Vec<i64>,
    /// The pages with it in their title.
    pub titled: Vec<i64>,
}

#[derive(Debug, Clone, Default)]
pub struct Looked {
    /// How many notes and pages the person sees.
    pub kept: u32,
    /// A word in more than these is common, and where it is was not read to the end.
    pub common: u32,
    /// In the order of the words asked.
    pub words: Vec<Having>,
}

/// A note or a page, as it is judged and told.
#[derive(Debug, Clone)]
pub struct KeptRow {
    pub row: i64,
    pub id: String,
    /// Empty for a note.
    pub title: String,
    pub text: String,
    /// The person said or accepted it. A page always is.
    pub confirmed: bool,
    /// The last day it holds, for a note that ends.
    pub until: Option<String>,
    /// When it last changed.
    pub changed: i64,
}

/// The notes a bot reaches: of whoever is looking, its own, everyone's or pinned, neither put
/// away nor past their last day. Bound as `?1` the person, `?2` the bot, `?3` today.
fn reached() -> String {
    let seen = seen("n", 1);
    format!(
        "{seen} AND (n.agent_id = ?2 OR n.everyone OR n.pinned) AND n.archived_at IS NULL
        AND (n.until IS NULL OR n.until >= ?3)"
    )
}

/// The ways of writing a word that the index has, as FTS asks for any of them: they are letters
/// and digits only, and quoted. `None` when it has none, and there is nothing to ask.
fn any_held(
    connection: &Connection,
    vocabulary: Vocabulary,
    forms: &[String],
) -> rusqlite::Result<Option<String>> {
    let quoted: Vec<String> = fuzzy::held(connection, vocabulary, forms)?
        .iter()
        .map(|form| format!("\"{}\"", form.replace('"', "\"\"")))
        .collect();
    Ok((!quoted.is_empty()).then(|| quoted.join(" OR ")))
}

fn rows(connection: &Connection, sql: &str, asked: impl Params) -> rusqlite::Result<Vec<i64>> {
    let mut query = connection.prepare_cached(sql)?;
    let found = query.query_map(asked, |row| row.get(0))?;
    found.collect()
}

/// The rows each word is in, a word being the ways it may be written.
fn found(
    connection: &Connection,
    searcher: &Searcher,
    words: &[Vec<String>],
    common: u32,
) -> rusqlite::Result<Vec<Having>> {
    let Searcher {
        project_id,
        agent_id,
        sight,
        today,
    } = searcher;
    let reached = reached();
    let notes = format!(
        "SELECT n.seq FROM memory_note_words
        CROSS JOIN memory_notes n ON n.seq = memory_note_words.rowid
        WHERE memory_note_words MATCH ?4 AND {reached}
        ORDER BY memory_note_words.rowid DESC LIMIT ?5"
    );
    let theirs = seen("p", 2);
    let pages = format!(
        "SELECT p.seq FROM memory_page_words
        CROSS JOIN memory_pages p ON p.seq = memory_page_words.rowid
        WHERE memory_page_words MATCH ?1 AND {theirs} AND p.project_id = ?3 LIMIT ?4"
    );
    let most = common + 1;
    let mut found = Vec::with_capacity(words.len());
    for forms in words {
        let notes = match any_held(connection, Vocabulary::Notes, forms)? {
            Some(any) => rows(
                connection,
                &notes,
                params![sight, agent_id, today, any, most],
            )?,
            None => Vec::new(),
        };
        let in_pages = |wanted: &str| {
            let asked = params![wanted, sight, project_id, most];
            rows(connection, &pages, asked)
        };
        let any = any_held(connection, Vocabulary::Pages, forms)?;
        let pages = match &any {
            Some(any) => in_pages(any)?,
            None => Vec::new(),
        };
        // Asked only when some page has it at all.
        let titled = match &any {
            Some(any) if !pages.is_empty() => in_pages(&format!("title : ({any})"))?,
            _ => Vec::new(),
        };
        found.push(Having {
            notes,
            pages,
            titled,
        });
    }
    Ok(found)
}

impl Store {
    /// Where each word is, and how much there is for it to be told apart from.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn look_for(
        &self,
        searcher: Searcher,
        words: Vec<Vec<String>>,
    ) -> Result<Looked, StoreError> {
        self.read(move |connection| {
            let reached = reached();
            let theirs = seen("p", 1);
            let sql = format!(
                "SELECT (SELECT count(*) FROM (
                        SELECT 1 FROM memory_notes n WHERE {reached} LIMIT ?5))
                    + (SELECT count(*) FROM memory_pages p WHERE project_id = ?4 AND {theirs})"
            );
            let asked = params![
                searcher.sight,
                searcher.agent_id,
                searcher.today,
                searcher.project_id,
                MOST_COUNTED
            ];
            let kept: u32 = connection
                .prepare_cached(&sql)?
                .query_row(asked, |row| row.get(0))?;
            let common = (kept / COMMON_ONE_IN).clamp(FEWEST_COMMON, MOST_COMMON);
            Ok(Looked {
                kept,
                common,
                words: found(connection, &searcher, &words, common)?,
            })
        })
        .await
    }

    /// Where more ways of writing words are, when the rest is known already.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn look_again(
        &self,
        searcher: Searcher,
        words: Vec<Vec<String>>,
        common: u32,
    ) -> Result<Vec<Having>, StoreError> {
        self.read(move |connection| Ok(found(connection, &searcher, &words, common)?))
            .await
    }

    /// The notes and the pages of these rows that the person sees, each list in no order.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn kept_rows(
        &self,
        searcher: Searcher,
        notes: Vec<i64>,
        pages: Vec<i64>,
    ) -> Result<(Vec<KeptRow>, Vec<KeptRow>), StoreError> {
        self.read(move |connection| {
            let reached = reached();
            let sql = format!(
                "SELECT n.seq, n.id, '', n.text, n.confirmed, n.until, n.at FROM memory_notes n
                WHERE n.seq IN (SELECT value FROM json_each(?4)) AND {reached}"
            );
            let asked = params![
                searcher.sight,
                searcher.agent_id,
                searcher.today,
                numbers(&notes)
            ];
            let notes = kept(connection, &sql, asked)?;
            let theirs = seen("p", 1);
            let sql = format!(
                "SELECT p.seq, p.id, p.title, p.text, 1, NULL, p.changed_at FROM memory_pages p
                WHERE p.seq IN (SELECT value FROM json_each(?3)) AND p.project_id = ?2
                    AND {theirs}"
            );
            let asked = params![searcher.sight, searcher.project_id, numbers(&pages)];
            Ok((notes, kept(connection, &sql, asked)?))
        })
        .await
    }

    /// The words the memory has that are close to each of these, for those it does not have. Empty
    /// for one it has.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn close_in_memory(
        &self,
        words: Vec<String>,
    ) -> Result<Vec<Vec<String>>, StoreError> {
        self.read(move |connection| {
            let mut close = vec![Vec::new(); words.len()];
            for vocabulary in [Vocabulary::Notes, Vocabulary::Pages] {
                for (found, more) in close
                    .iter_mut()
                    .zip(fuzzy::unknown_close(connection, vocabulary, &words)?)
                {
                    found.extend(more);
                }
            }
            Ok(close)
        })
        .await
    }

    /// What was already put before this bot in this conversation.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn given(
        &self,
        conversation_id: ConversationId,
        agent_id: AgentId,
    ) -> Result<HashSet<String>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT item FROM given WHERE conversation_id = ?1 AND agent_id = ?2";
            let mut query = connection.prepare_cached(sql)?;
            let found = query.query_map(params![conversation_id, agent_id], |row| row.get(0))?;
            Ok(found.collect::<Result<_, _>>()?)
        })
        .await
    }

    /// Notes what was put before a bot, `anew` when its session begins and holds nothing of
    /// before. Nobody waits for it.
    pub fn note_given(
        &self,
        conversation_id: ConversationId,
        agent_id: AgentId,
        items: Vec<String>,
        anew: bool,
    ) {
        self.writer.write_later(move |connection| {
            if anew {
                let sql = "DELETE FROM given WHERE conversation_id = ?1 AND agent_id = ?2";
                connection
                    .prepare_cached(sql)?
                    .execute(params![conversation_id, agent_id])?;
            }
            let sql = "INSERT OR IGNORE INTO given VALUES (?1, ?2, ?3)";
            let mut insert = connection.prepare_cached(sql)?;
            for item in items {
                insert.execute(params![conversation_id, agent_id, item])?;
            }
            Ok(())
        });
    }

    /// What a person wrote in a conversation before their last `skip` messages.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn said_before(
        &self,
        conversation_id: ConversationId,
        person: PersonId,
        skip: u32,
    ) -> Result<Option<String>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT text FROM messages
                WHERE conversation_id = ?1 AND agent_id IS NULL AND app IS NULL
                    AND ifnull(person_id, 'owner') = ?2
                ORDER BY seq DESC LIMIT 1 OFFSET ?3";
            Ok(connection
                .prepare_cached(sql)?
                .query_row(params![conversation_id, person, skip], |row| row.get(0))
                .optional()?)
        })
        .await
    }
}

/// A list of numbers as `json_each` reads it, so that one statement serves lists of any length.
fn numbers(of: &[i64]) -> String {
    let written: Vec<String> = of.iter().map(i64::to_string).collect();
    format!("[{}]", written.join(","))
}

fn kept(connection: &Connection, sql: &str, asked: impl Params) -> rusqlite::Result<Vec<KeptRow>> {
    let mut query = connection.prepare_cached(sql)?;
    let found = query.query_map(asked, |row| {
        Ok(KeptRow {
            row: row.get(0)?,
            id: row.get(1)?,
            title: row.get(2)?,
            text: row.get(3)?,
            confirmed: row.get(4)?,
            until: row.get(5)?,
            changed: row.get(6)?,
        })
    })?;
    found.collect()
}
