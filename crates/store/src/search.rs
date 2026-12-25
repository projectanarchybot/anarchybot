//! Finds messages by their words, and keeps what the other searches share with it.

use rusqlite::{Connection, OptionalExtension, params, types::Null};
use serde::{Deserialize, Serialize};

use crate::{
    AgentId, ConversationId, LONGEST_HIDDEN, Mask, MessageId, ProjectId, Sight, Store, StoreError,
    access::seen,
    fuzzy::{self, Vocabulary},
};

/// Results sent at most.
pub(crate) const MOST: u32 = 30;
/// The newest matches, among which the best are chosen. Ranking all of them would take longer the
/// more that was ever said, and an old match seldom is the one looked for.
pub(crate) const RANKED: u32 = 500;
/// Words around what was found.
pub(crate) const AROUND: u32 = 24;
/// Words of a search that count.
const WORDS: usize = 12;
/// Pieces of what was said that an agent is shown at most.
const SAID: u32 = 8;
/// Messages put in the index at a time, so that other changes never wait long.
const PIECE: u32 = 200;
/// What the index puts around a word it found. Taken out again before anything is sent.
pub(crate) const START: char = '\u{1}';
pub(crate) const END: char = '\u{2}';

/// Characters of a message found by the filters alone.
const SHOWN: usize = 160;

/// What a file that came with a message was. See `messages.carries`.
const IMAGE: i64 = 1;
const DOCUMENT: i64 = 2;

/// What narrows a search, each by one touch.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Filters {
    /// `me`, or the id of a bot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub who: Option<String>,
    /// Said from then on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<FoundKind>,
    /// Only those among the favourites of who searches.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub favourites: bool,
    /// Only those a file came with.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub files: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FoundKind {
    Image,
    Document,
    Link,
}

impl Filters {
    /// Which of `messages.carries` a result must have, or none asked.
    fn carried(&self) -> i64 {
        match self.kind {
            Some(FoundKind::Image) => IMAGE,
            Some(FoundKind::Document) => DOCUMENT,
            _ if self.files => IMAGE | DOCUMENT,
            _ => 0,
        }
    }
}

/// A message that has the words, with the piece of it where they are.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub conversation_id: ConversationId,
    pub project_id: ProjectId,
    pub title: String,
    pub message_id: MessageId,
    /// Absent when the person wrote it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<AgentId>,
    pub at: i64,
    pub before: String,
    #[serde(rename = "match")]
    pub matched: String,
    pub after: String,
}

/// The end of a conversation, as a bot reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transcript {
    pub title: String,
    /// When its last message was written.
    pub at: i64,
    /// Who wrote each, the person having no name, and what, oldest first.
    pub lines: Vec<(Option<String>, String)>,
}

/// Messages of a conversation read at once, and characters of each.
const READ_MESSAGES: u32 = 30;
const READ_OF_EACH: u32 = 1_000;

/// Which conversations a search looks in.
#[derive(Debug, Clone, Default)]
pub struct Within {
    /// Who searches: their conversations and everybody's. `None` finds only everybody's.
    pub sight: Sight,
    pub project_id: Option<ProjectId>,
    pub except: Option<ConversationId>,
    /// Only those this agent took part in.
    pub of: Option<AgentId>,
    pub filters: Filters,
}

impl Store {
    /// The messages with all the words of `text`, the last one by how it begins: the best of the
    /// newest, the newest first. With few of those, also the ones with words close to them. Of one
    /// project, or of all.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn search(
        &self,
        text: &str,
        project_id: Option<ProjectId>,
        sight: Sight,
    ) -> Result<Vec<Found>, StoreError> {
        let within = Within {
            sight,
            project_id,
            ..Within::default()
        };
        self.search_within(text, within).await
    }

    /// [`Store::search`] in fewer conversations. What keeps nothing is in none.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn search_within(
        &self,
        text: &str,
        within: Within,
    ) -> Result<Vec<Found>, StoreError> {
        let text = text.to_owned();
        let mask = self.mask();
        self.read(move |connection| {
            let mut found = if words(&text).next().is_none() {
                if within.filters == Filters::default() {
                    Vec::new()
                } else {
                    filtered(connection, &within, &mask)?
                }
            } else {
                matching(connection, &text, &within)?
            };
            found.sort_by_key(|one| std::cmp::Reverse(one.at));
            for one in found.iter_mut().filter(|one| one.agent_id.is_some()) {
                for piece in [&mut one.before, &mut one.matched, &mut one.after] {
                    mask.hide(piece);
                }
            }
            Ok(found)
        })
        .await
    }

    /// What has the words among the messages a summary of this agent covers, the newest first,
    /// as who said it and the piece where they are.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn search_said(
        &self,
        conversation_id: ConversationId,
        agent_id: AgentId,
        text: &str,
    ) -> Result<Vec<(Option<String>, String)>, StoreError> {
        let Some(wanted) = query(text) else {
            return Ok(Vec::new());
        };
        self.read(move |connection| {
            let sql = "SELECT a.name, snippet(message_words, 0, '', '', '…', ?4)
                FROM sessions s
                CROSS JOIN message_words
                CROSS JOIN messages m ON m.seq = message_words.rowid
                LEFT JOIN agents a ON a.id = m.agent_id
                WHERE s.conversation_id = ?2 AND s.agent_id = ?3 AND s.summary IS NOT NULL
                    AND message_words MATCH ?1 AND m.conversation_id = ?2
                    AND m.seq <= s.summary_upto
                ORDER BY message_words.rowid DESC LIMIT ?5";
            let mut statement = connection.prepare_cached(sql)?;
            let found = statement
                .query_map(
                    params![wanted, conversation_id, agent_id, AROUND, SAID],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )?
                .collect::<rusqlite::Result<_>>()?;
            Ok(found)
        })
        .await
    }

    /// The last messages of a conversation a search could have found: one of those `within`
    /// reaches. `None` for any other.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn transcript(
        &self,
        conversation_id: ConversationId,
        within: Within,
    ) -> Result<Option<Transcript>, StoreError> {
        self.read(move |connection| {
            let seen = seen("c", 4);
            let sql = format!(
                "SELECT title FROM conversations c
                WHERE id = ?1 AND (?2 IS NULL OR project_id = ?2)
                    AND removed_at IS NULL AND unkept_of IS NULL AND {seen}
                    AND (?3 IS NULL OR EXISTS (SELECT 1 FROM participants
                        WHERE conversation_id = c.id AND agent_id = ?3))"
            );
            let title: Option<String> = connection
                .prepare_cached(&sql)?
                .query_row(
                    params![conversation_id, within.project_id, within.of, within.sight],
                    |row| row.get(0),
                )
                .optional()?;
            let Some(title) = title else {
                return Ok(None);
            };
            let sql = "SELECT a.name, substr(m.text, 1, ?2), m.at
                FROM messages m LEFT JOIN agents a ON a.id = m.agent_id
                WHERE m.conversation_id = ?1 AND m.text <> ''
                ORDER BY m.seq DESC LIMIT ?3";
            let mut statement = connection.prepare_cached(sql)?;
            let mut rows =
                statement.query(params![conversation_id, READ_OF_EACH, READ_MESSAGES])?;
            let mut at = 0;
            let mut lines = Vec::new();
            while let Some(row) = rows.next()? {
                at = at.max(row.get(2)?);
                lines.push((row.get(0)?, row.get(1)?));
            }
            lines.reverse();
            Ok(Some(Transcript { title, at, lines }))
        })
        .await
    }

    /// Puts another piece of the older messages in the index. Returns whether there may be more.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn index_more(&self) -> Result<bool, StoreError> {
        self.writer.write(index_piece).await
    }
}

/// What a result must be to pass the filters, as a condition on `m`. `?2` is the project, `?8`
/// the conversation left out, `?9` the bot that took part, `?10` who searches, `?11` who said it,
/// `?12` since when, `?13` what came with it, `?14` whether it has a link.
fn passes() -> String {
    let seen = seen("c", 10);
    format!(
        "(?2 IS NULL OR c.project_id = ?2)
        AND c.removed_at IS NULL AND c.unkept_of IS NULL AND {seen}
        AND (?8 IS NULL OR c.id <> ?8)
        AND (?9 IS NULL OR EXISTS (SELECT 1 FROM participants
            WHERE conversation_id = c.id AND agent_id = ?9))
        AND (?11 IS NULL OR iif(?11 = 'me', m.agent_id IS NULL
            AND ifnull(m.person_id, 'owner') = ?10, ifnull(m.agent_id = ?11, 0)))
        AND (?12 IS NULL OR m.at >= ?12)
        AND (?13 = 0 OR m.carries & ?13)
        AND (NOT ?14 OR instr(m.text, '://'))"
    )
}

/// Where the rows come from, the table with the fewest messages that can pass leading.
struct Lead {
    from: &'static str,
    /// What the index used by it asks to be said.
    only: &'static str,
    /// What goes from the newest back.
    newest: &'static str,
}

/// With words, the index of the words is in it.
fn lead(filters: &Filters, words: bool) -> Lead {
    let (from, only, newest) = match (words, filters.favourites, filters.carried() != 0) {
        (true, true, _) => (
            "favourites f
            CROSS JOIN message_words ON message_words.rowid = f.message AND f.person = ?10
            CROSS JOIN messages m ON m.seq = message_words.rowid",
            "",
            "f.message",
        ),
        (false, true, _) => (
            "favourites f CROSS JOIN messages m ON m.seq = f.message AND f.person = ?10",
            "",
            "f.message",
        ),
        (true, false, true) => (
            "messages m INDEXED BY messages_that_carry
            CROSS JOIN message_words ON message_words.rowid = m.seq",
            "AND m.carries <> 0",
            "m.seq",
        ),
        (false, false, true) => (
            "messages m INDEXED BY messages_that_carry",
            "AND m.carries <> 0",
            "m.seq",
        ),
        (true, false, false) => (
            "message_words CROSS JOIN messages m ON m.seq = message_words.rowid",
            "",
            "message_words.rowid",
        ),
        (false, false, false) => ("messages m", "", "m.seq"),
    };
    Lead { from, only, newest }
}

/// The messages with the words, the best of the newest.
fn matching(
    connection: &Connection,
    text: &str,
    within: &Within,
) -> Result<Vec<Found>, StoreError> {
    let filters = &within.filters;
    let Lead { from, only, newest } = lead(filters, true);
    let passes = passes();
    // The newest matches are taken in the order of what leads, without sorting.
    let sql = format!(
        "SELECT conversation_id, project_id, title, id, agent_id, at, piece FROM (
            SELECT m.seq, m.conversation_id, c.project_id, c.title, m.id, m.agent_id, m.at,
                snippet(message_words, 0, ?3, ?4, '…', ?5) AS piece,
                bm25(message_words) AS score
            FROM {from}
            CROSS JOIN conversations c ON c.id = m.conversation_id
            WHERE message_words MATCH ?1 AND {passes} {only}
            ORDER BY {newest} DESC LIMIT ?6
        ) ORDER BY score, seq DESC LIMIT ?7"
    );
    let mut statement = connection.prepare_cached(&sql)?;
    let mut run = |wanted: &str| {
        let parameters = params![
            wanted,
            within.project_id,
            START.to_string(),
            END.to_string(),
            AROUND,
            RANKED,
            MOST,
            within.except,
            within.of,
            within.sight,
            filters.who,
            filters.since,
            filters.carried(),
            filters.kind == Some(FoundKind::Link)
        ];
        statement
            .query_map(parameters, |row| {
                let piece: String = row.get(6)?;
                let (before, matched, after) = parts(&piece);
                Ok(Found {
                    conversation_id: row.get(0)?,
                    project_id: row.get(1)?,
                    title: row.get(2)?,
                    message_id: row.get(3)?,
                    agent_id: row.get(4)?,
                    at: row.get(5)?,
                    before,
                    matched,
                    after,
                })
            })?
            .collect()
    };
    fuzzy::tolerant(
        connection,
        Vocabulary::Messages,
        text,
        &mut run,
        |one: &Found, other| one.message_id == other.message_id,
    )
}

/// The newest messages the filters alone let through, each shown from its start.
fn filtered(
    connection: &Connection,
    within: &Within,
    mask: &Mask,
) -> Result<Vec<Found>, StoreError> {
    let filters = &within.filters;
    let Lead { from, only, newest } = lead(filters, false);
    let passes = passes();
    let sql = format!(
        "SELECT m.conversation_id, c.project_id, c.title, m.id, m.agent_id, m.at,
            substr(m.text, 1, ?1)
        FROM {from} CROSS JOIN conversations c ON c.id = m.conversation_id
        WHERE m.text <> '' AND {passes} {only}
        ORDER BY {newest} DESC LIMIT ?7"
    );
    let shown = SHOWN + LONGEST_HIDDEN;
    let parameters = params![
        i64::try_from(shown).unwrap_or(i64::MAX),
        within.project_id,
        Null,
        Null,
        Null,
        Null,
        MOST,
        within.except,
        within.of,
        within.sight,
        filters.who,
        filters.since,
        filters.carried(),
        filters.kind == Some(FoundKind::Link)
    ];
    let found = connection
        .prepare_cached(&sql)?
        .query_map(parameters, |row| {
            let agent_id: Option<AgentId> = row.get(4)?;
            let mut text: String = row.get(6)?;
            // Hidden before it is cut, so that no hidden word is left in half.
            if agent_id.is_some() {
                mask.hide(&mut text);
            }
            Ok(Found {
                conversation_id: row.get(0)?,
                project_id: row.get(1)?,
                title: row.get(2)?,
                message_id: row.get(3)?,
                agent_id,
                at: row.get(5)?,
                before: text.chars().take(SHOWN).collect(),
                matched: String::new(),
                after: String::new(),
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(found)
}

fn index_piece(connection: &Connection) -> Result<bool, StoreError> {
    let sql = "SELECT max(seq) FROM (
            SELECT seq FROM messages, search_fill WHERE seq > done AND seq <= last
            ORDER BY seq LIMIT ?1)";
    let upto: Option<i64> = connection
        .prepare_cached(sql)?
        .query_row([PIECE], |row| row.get(0))?;
    if let Some(upto) = upto {
        let sql = "INSERT INTO message_words (rowid, text)
            SELECT seq, text FROM messages, search_fill WHERE seq > done AND seq <= ?1";
        connection.prepare_cached(sql)?.execute([upto])?;
    }
    let sql = "UPDATE search_fill SET done = ifnull(?1, last)";
    connection.prepare_cached(sql)?.execute([upto])?;
    Ok(upto.is_some())
}

/// The words of a search that count.
pub(crate) fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split_whitespace()
        .filter(|word| word.chars().any(char::is_alphanumeric))
        .take(WORDS)
}

/// What is asked of the index for what the person typed. Each word is quoted, so that nothing typed
/// is read as an instruction to it.
pub(crate) fn query(text: &str) -> Option<String> {
    let words: Vec<String> = words(text)
        .map(|word| format!("\"{}\"", word.replace('"', "\"\"")))
        .collect();
    (!words.is_empty()).then(|| format!("{}*", words.join(" ")))
}

/// A piece of a message around the first word found in it.
pub(crate) fn parts(piece: &str) -> (String, String, String) {
    let (before, rest) = piece.split_once(START).unwrap_or((piece, ""));
    let (matched, after) = rest.split_once(END).unwrap_or((rest, ""));
    let after = after.replace([START, END], "");
    (before.to_owned(), matched.to_owned(), after)
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;
    use crate::schema;

    #[test]
    fn what_is_typed_is_only_words() {
        assert_eq!(query("pix em").as_deref(), Some(r#""pix" "em"*"#));
        assert_eq!(query(r#" a"b OR - "#).as_deref(), Some(r#""a""b" "OR"*"#));
        assert_eq!(query(" - * \" "), None);
    }

    fn found(connection: &Connection, word: &str) -> rusqlite::Result<u32> {
        let sql = "SELECT count(*) FROM message_words WHERE message_words MATCH ?1";
        connection.query_row(sql, [word], |row| row.get(0))
    }

    #[test]
    fn what_was_written_before_the_index_is_put_in_it_in_pieces() -> Result<()> {
        let mut connection = Connection::open_in_memory()?;
        schema::migrate_to(&mut connection, 6)?;
        let many = PIECE * 2 + 1;
        connection.execute_batch(&format!(
            "INSERT INTO projects VALUES ('p', 'p', '/p', 1, 0);
            INSERT INTO conversations VALUES ('c', 'p', 't', 1);
            WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < {many})
            INSERT INTO messages (id, conversation_id, at, text) SELECT i, 'c', i, 'antiga' FROM n;"
        ))?;
        schema::migrate(&mut connection)?;

        // Changed or deleted before its turn, a message is not forgotten by an index without it.
        connection.execute_batch(
            "UPDATE messages SET text = 'mudada' WHERE seq = 1;
            DELETE FROM messages WHERE seq = 2;
            INSERT INTO messages (id, conversation_id, at, text) VALUES ('n', 'c', 9, 'nova');",
        )?;
        assert_eq!(found(&connection, "nova")?, 1);
        assert_eq!(found(&connection, "antiga")?, 0);

        let mut pieces = 0;
        while index_piece(&connection).context("filling")? {
            pieces += 1;
        }

        assert_eq!(pieces, 2);
        assert_eq!(found(&connection, "antiga")?, many - 2);
        assert_eq!(found(&connection, "mudada")?, 1);
        connection.execute_batch("UPDATE messages SET text = 'outra' WHERE seq = 3;")?;
        assert_eq!(found(&connection, "antiga")?, many - 3);
        connection.execute_batch(
            "INSERT INTO message_words (message_words, rank) VALUES ('integrity-check', 1);",
        )?;
        Ok(())
    }
}
