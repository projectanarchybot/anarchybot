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
/// Ways of writing a word that begin with this many letters alike are read from the index at once.
const ALIKE_FROM: usize = 3;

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
            close_words(connection, table, &[word], "", true)?.concat()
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

/// Those of these ways of writing a word that the index has. Asking a search for one it does not
/// have costs as much as for one it has, and a word has many: those that begin alike are read in
/// one pass.
pub(crate) fn held(
    connection: &Connection,
    vocabulary: Vocabulary,
    forms: &[String],
) -> rusqlite::Result<Vec<String>> {
    let mut sorted: Vec<&str> = forms.iter().map(String::as_str).collect();
    sorted.sort_unstable();
    let table = vocabulary.table();
    let sql = format!("SELECT term FROM {table} WHERE term >= ?1 AND term <= ?2");
    let mut statement = connection.prepare_cached(&sql)?;
    let mut held = Vec::new();
    let begins = |one: &str, other: &str| {
        let other = other.chars().take(ALIKE_FROM);
        one.chars().take(ALIKE_FROM).eq(other)
    };
    for alike in sorted.chunk_by(|one, other| begins(one, other)) {
        let mut rows = statement.query(params![alike[0], alike[alike.len() - 1]])?;
        while let Some(row) = rows.next()? {
            let term: &str = row.get_ref(0)?.as_str()?;
            if alike.binary_search(&term).is_ok() {
                held.push(term.to_owned());
            }
        }
    }
    Ok(held)
}

/// The close words of each of these, and none for one the index has or too short to be guessed
/// at. Only those that begin with the same letter are read: the whole index takes too long for
/// every message, and the first letter is seldom the mistaken one.
pub(crate) fn unknown_close(
    connection: &Connection,
    vocabulary: Vocabulary,
    words: &[String],
) -> rusqlite::Result<Vec<Vec<String>>> {
    let table = vocabulary.table();
    let mut close = Vec::with_capacity(words.len());
    for word in words {
        let initial = word.chars().next().filter(|_| word.len() >= GUESSED_FROM);
        let found = match initial {
            Some(initial) if !known(connection, table, word, false)? => {
                let mut among = [0; 4];
                let among = initial.encode_utf8(&mut among);
                close_words(connection, table, &[word], among, false)?.concat()
            }
            _ => Vec::new(),
        };
        close.push(found);
    }
    Ok(close)
}

/// Those of the index that begin as `begins` and are close to each word, at most [`CLOSE`] of
/// them: the most used first when asked, which costs a sort of all that is read.
fn close_words(
    connection: &Connection,
    table: &str,
    words: &[impl AsRef<str>],
    begins: &str,
    most_used_first: bool,
) -> rusqlite::Result<Vec<Vec<String>>> {
    let mut close = vec![Vec::new(); words.len()];
    let guessed: Vec<(usize, Vec<char>, usize)> = words
        .iter()
        .enumerate()
        .filter_map(|(at, word)| {
            let letters: Vec<char> = word.as_ref().chars().collect();
            (letters.len() >= GUESSED_FROM).then(|| {
                let allowed = allowed(letters.len());
                (at, letters, allowed)
            })
        })
        .collect();
    let shortest = guessed
        .iter()
        .map(|(_, word, allowed)| word.len() - allowed);
    let longest = guessed
        .iter()
        .map(|(_, word, allowed)| word.len() + allowed);
    let (Some(shortest), Some(longest)) = (shortest.min(), longest.max()) else {
        return Ok(close);
    };
    let order = if most_used_first {
        " ORDER BY doc DESC"
    } else {
        ""
    };
    let sql = format!(
        "SELECT term FROM {table}
        WHERE term >= ?3 AND term <= ?4 AND length(term) BETWEEN ?1 AND ?2{order}"
    );
    let mut statement = connection.prepare_cached(&sql)?;
    let end = format!("{begins}\u{10ffff}");
    let mut rows = statement.query(params![shortest as u32, longest as u32, begins, end])?;
    while let Some(row) = rows.next()? {
        let term: &str = row.get_ref(0)?.as_str()?;
        let mut full = 0;
        for (at, word, allowed) in &guessed {
            let found: &mut Vec<String> = &mut close[*at];
            if found.len() < CLOSE && close_enough(word, term, *allowed) {
                found.push(term.to_owned());
            }
            full += usize::from(found.len() == CLOSE);
        }
        if full == guessed.len() {
            break;
        }
    }
    Ok(close)
}

/// Whether `term` may be the word with a mistake of typing.
#[must_use]
pub fn mistyped(word: &str, term: &str) -> bool {
    let letters: Vec<char> = word.chars().collect();
    letters.len() >= GUESSED_FROM && close_enough(&letters, term, allowed(letters.len()))
}

/// The mistakes a word of so many letters may have.
fn allowed(letters: usize) -> usize {
    if letters < TWO_FROM { 1 } else { 2 }
}

/// Whether `term` is at most `allowed` mistakes from the word: a letter wrong, missing, extra, or
/// two swapped.
fn close_enough(word: &[char], term: &str, allowed: usize) -> bool {
    // Each letter more or less is a mistake: most are ruled out before anything is laid out.
    if term.chars().count().abs_diff(word.len()) > allowed {
        return false;
    }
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

    #[test]
    fn only_the_ways_the_index_has_are_asked_for() -> rusqlite::Result<()> {
        let connection = Connection::open_in_memory()?;
        connection.execute_batch(
            "CREATE VIRTUAL TABLE memory_note_words USING fts5(text);
            CREATE VIRTUAL TABLE memory_note_vocabulary
                USING fts5vocab(memory_note_words, 'row');
            INSERT INTO memory_note_words VALUES ('Cobranças do carro, cobra e cobrador');",
        )?;
        let forms = ["veiculo", "cobranca", "carro", "cobrancas", "cobrar", "car"];
        let forms = forms.map(str::to_owned);

        let held = held(&connection, Vocabulary::Notes, &forms)?;

        assert_eq!(held, ["carro", "cobrancas"]);
        Ok(())
    }
}
