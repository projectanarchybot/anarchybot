//! Finds what a mistyped letter hides: when the exact words find little, each word an index does
//! not have is looked for among the close ones it does, and the search is asked again.
//!
//! The words come from views of the indexes (`fts5vocab`), so nothing more is written nor kept.

use rusqlite::{Connection, params};

use crate::{
    StoreError,
    search::{query, words},
};

/// With fewer results than this, close words are looked for too.
const FEW: usize = 3;
/// Shorter words are not guessed at: too many are one letter from each other.
const GUESSED_FROM: usize = 4;
/// A word this long may have two mistakes.
const TWO_FROM: usize = 8;
/// Close words taken for one, the most used first.
const CLOSE: usize = 5;

/// The index whose words are looked among.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Vocabulary {
    Messages,
    Notes,
    Pages,
    Things,
    Documents,
}

impl Vocabulary {
    fn table(self) -> &'static str {
        match self {
            Self::Messages => "message_vocabulary",
            Self::Notes => "memory_note_vocabulary",
            Self::Pages => "memory_page_vocabulary",
            Self::Things => "item_vocabulary",
            Self::Documents => "document_vocabulary",
        }
    }
}

/// What `run` finds for the words typed, and then, with few, for the close ones, without what
/// `same` already found.
pub(crate) fn tolerant<T>(
    connection: &Connection,
    vocabulary: Vocabulary,
    text: &str,
    mut run: impl FnMut(&str) -> rusqlite::Result<Vec<T>>,
    same: impl Fn(&T, &T) -> bool,
) -> Result<Vec<T>, StoreError> {
    let Some(wanted) = query(text) else {
        return Ok(Vec::new());
    };
    let mut found = run(&wanted)?;
    if found.len() < FEW
        && let Some(close) = close_query(connection, vocabulary, text)?
    {
        for one in run(&close)? {
            if !found.iter().any(|had| same(had, &one)) {
                found.push(one);
            }
        }
    }
    Ok(found)
}

/// The search with each unknown word replaced by the close ones. `None` when there are none.
pub(crate) fn close_query(
    connection: &Connection,
    vocabulary: Vocabulary,
    text: &str,
) -> rusqlite::Result<Option<String>> {
    let words: Vec<String> = words(text).map(folded).collect();
    let table = vocabulary.table();
    let mut groups = Vec::with_capacity(words.len());
    let mut changed = false;
    for (index, word) in words.iter().enumerate() {
        // The last one is found by how it begins, as the exact search does.
        let last = index + 1 == words.len();
        let star = if last { "*" } else { "" };
        let close = if known(connection, table, word, last)? {
            Vec::new()
        } else {
            close_words(connection, table, word)?
        };
        changed |= !close.is_empty();
        let choices = if close.is_empty() {
            std::slice::from_ref(word)
        } else {
            close.as_slice()
        };
        let quoted: Vec<String> = choices
            .iter()
            .map(|one| format!("\"{}\"{star}", one.replace('"', "\"\"")))
            .collect();
        groups.push(format!("({})", quoted.join(" OR ")));
    }
    Ok(changed.then(|| groups.join(" AND ")))
}

fn known(
    connection: &Connection,
    table: &str,
    word: &str,
    by_beginning: bool,
) -> rusqlite::Result<bool> {
    // What sorts right after every word that begins so.
    let end = if by_beginning {
        format!("{word}\u{10ffff}")
    } else {
        word.to_owned()
    };
    let sql = format!("SELECT EXISTS (SELECT 1 FROM {table} WHERE term >= ?1 AND term <= ?2)");
    connection
        .prepare_cached(&sql)?
        .query_row(params![word, end], |row| row.get(0))
}

fn close_words(connection: &Connection, table: &str, word: &str) -> rusqlite::Result<Vec<String>> {
    let letters: Vec<char> = word.chars().collect();
    if letters.len() < GUESSED_FROM {
        return Ok(Vec::new());
    }
    let allowed = if letters.len() < TWO_FROM { 1 } else { 2 };
    let sql =
        format!("SELECT term FROM {table} WHERE length(term) BETWEEN ?1 AND ?2 ORDER BY doc DESC");
    let mut statement = connection.prepare_cached(&sql)?;
    let mut rows = statement.query(params![
        (letters.len() - allowed) as u32,
        (letters.len() + allowed) as u32
    ])?;
    let mut close = Vec::new();
    while let Some(row) = rows.next()? {
        let term: &str = row.get_ref(0)?.as_str()?;
        if close_enough(&letters, term, allowed) {
            close.push(term.to_owned());
            if close.len() == CLOSE {
                break;
            }
        }
    }
    Ok(close)
}

/// Whether `term` is at most `allowed` mistakes from the word: a letter wrong, missing, extra, or
/// two swapped.
fn close_enough(word: &[char], term: &str, allowed: usize) -> bool {
    let term: Vec<char> = term.chars().collect();
    // Three rows of the table of distances: the one two back is for swapped letters.
    let mut before: Vec<usize> = Vec::new();
    let mut previous: Vec<usize> = (0..=term.len()).collect();
    for (i, letter) in word.iter().enumerate() {
        let mut row = vec![i + 1; term.len() + 1];
        for (j, other) in term.iter().enumerate() {
            let changed = previous[j] + usize::from(letter != other);
            let mut best = changed.min(previous[j + 1] + 1).min(row[j] + 1);
            if i > 0 && j > 0 && *letter == term[j - 1] && word[i - 1] == *other {
                best = best.min(before[j - 1] + 1);
            }
            row[j + 1] = best;
        }
        if row.iter().all(|distance| *distance > allowed) {
            return false;
        }
        before = std::mem::replace(&mut previous, row);
    }
    previous[term.len()] <= allowed
}

/// A word as the indexes keep it: in small letters and without accents.
fn folded(word: &str) -> String {
    word.chars()
        .filter(|letter| letter.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .map(plain)
        .collect()
}

/// The letter without its accent.
#[must_use]
pub fn plain(letter: char) -> char {
    match letter {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_mistake_is_close_and_two_only_in_a_long_word() {
        let close = |word: &str, term, allowed| {
            close_enough(&word.chars().collect::<Vec<_>>(), term, allowed)
        };
        for typed in ["cobranca", "cobarnca", "cobrnca", "cobrancaa", "cobtanca"] {
            assert!(close(typed, "cobranca", 1), "{typed}");
        }
        assert!(!close("cobtanxa", "cobranca", 1));
        assert!(close("cobtanxa", "cobranca", 2));
        assert!(!close("pix", "cobranca", 2));
        assert_eq!(folded("Cobrança,"), "cobranca");
    }
}
