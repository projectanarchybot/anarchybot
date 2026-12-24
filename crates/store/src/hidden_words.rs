//! The words people want hidden. What is kept stays as it was written: the words are taken out of
//! what is read to be shown, sent or told to a bot.

use std::{
    borrow::Cow,
    collections::BTreeSet,
    sync::{Arc, PoisonError, RwLock},
};

use rusqlite::{Connection, params};

use crate::{Line, Message, PersonId, StartedTurn, Store, StoreError};

/// What stands where a hidden word was.
pub const HIDDEN_WORD: &str = "••••";
/// Shorter words are too common to hide.
pub const SHORTEST_HIDDEN: usize = 4;
/// Longer ones are no word.
pub const LONGEST_HIDDEN: usize = 40;
/// The words one person may keep.
pub const MOST_HIDDEN: usize = 100;

/// Whether it can be hidden: one whole word, neither too short nor too long.
#[must_use]
pub fn can_hide(word: &str) -> bool {
    let length = word.chars().count();
    (SHORTEST_HIDDEN..=LONGEST_HIDDEN).contains(&length) && word.chars().all(char::is_alphanumeric)
}

/// The words hidden, of everybody of the house: what one hides shows to nobody.
#[derive(Debug, Default)]
pub struct Mask {
    /// In order, so that whether one begins so is found at once, at every piece of a stream.
    words: BTreeSet<String>,
    /// The characters of the longest, so that longer runs are passed over at once.
    longest: usize,
}

impl Mask {
    #[must_use]
    pub fn new(words: impl IntoIterator<Item = String>) -> Self {
        let words: BTreeSet<String> = words.into_iter().map(|word| word.to_lowercase()).collect();
        let longest = words.iter().map(|word| word.chars().count()).max();
        Self {
            longest: longest.unwrap_or_default(),
            words,
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// The text with each hidden word, whole and in any case, replaced.
    #[must_use]
    pub fn apply<'a>(&self, text: &'a str) -> Cow<'a, str> {
        if self.is_empty() {
            return Cow::Borrowed(text);
        }
        let mut hidden = String::new();
        let mut kept = 0;
        let mut lower = String::new();
        let mut start = None;
        let ends = text.char_indices().chain([(text.len(), ' ')]);
        let mut length = 0;
        for (at, c) in ends {
            if c.is_alphanumeric() {
                if start.is_none() {
                    start = Some(at);
                    length = 0;
                }
                length += 1;
                continue;
            }
            let Some(from) = start.take() else { continue };
            if length >= SHORTEST_HIDDEN && length <= self.longest {
                lower.clear();
                lower.extend(text[from..at].chars().flat_map(char::to_lowercase));
                if self.words.contains(&lower) {
                    hidden.push_str(&text[kept..from]);
                    hidden.push_str(HIDDEN_WORD);
                    kept = at;
                }
            }
        }
        if kept == 0 {
            return Cow::Borrowed(text);
        }
        hidden.push_str(&text[kept..]);
        Cow::Owned(hidden)
    }

    /// As [`Mask::apply`], in place.
    pub fn hide(&self, text: &mut String) {
        if let Cow::Owned(hidden) = self.apply(text) {
            *text = hidden;
        }
    }

    /// Takes the words out of what a bot said in a message, of its steps and of what is quoted.
    pub fn message(&self, message: &mut Message) {
        if self.is_empty() {
            return;
        }
        if message.agent_id.is_some() {
            self.hide(&mut message.text);
            if let Some(next) = &mut message.next {
                self.hide(next);
            }
        }
        for step in &mut message.steps {
            self.hide(&mut step.target);
        }
        for quote in &mut message.quotes {
            self.hide(&mut quote.piece);
        }
    }

    /// What the person wrote stays as it is: a bot is only kept from the words of the others.
    pub fn lines(&self, lines: &mut [Line]) {
        for line in lines.iter_mut().filter(|line| !line.by_person) {
            self.hide(&mut line.text);
        }
    }

    /// The same, of all that a turn is told of what other bots said.
    pub fn turn(&self, turn: &mut StartedTurn) {
        if self.is_empty() {
            return;
        }
        self.lines(&mut turn.news);
        // What a teammate asks of it, in the words of that bot.
        if let Some(errand) = turn
            .errand
            .as_mut()
            .filter(|errand| !errand.own && !errand.outside)
        {
            self.hide(&mut errand.task);
        }
        if let Some(step) = &mut turn.step {
            for (author, text) in &mut step.delivered {
                if author.is_some() {
                    self.hide(text);
                }
            }
        }
        if let Some((_, said)) = turn
            .meeting
            .as_mut()
            .and_then(|meeting| meeting.colleague.as_mut())
        {
            self.hide(said);
        }
        turn.joined.iter_mut().for_each(|joined| self.turn(joined));
    }

    /// Whether the start of a word may still turn out to be a hidden one.
    fn may_begin(&self, start: &str) -> bool {
        let lower = start.to_lowercase();
        let mut from = self.words.range::<str, _>(lower.as_str()..);
        from.next().is_some_and(|word| word.starts_with(&lower))
    }
}

/// A text that arrives in pieces: the end of a piece that may be half of a hidden word waits for
/// the rest of it.
#[derive(Debug, Default)]
pub struct Stream {
    held: String,
    /// The last character given out was part of a word, so what follows is more of it.
    inside: bool,
}

impl Stream {
    /// What of the text so far can be shown.
    pub fn push(&mut self, mask: &Mask, piece: &str) -> String {
        if mask.is_empty() && self.held.is_empty() {
            self.inside = piece.ends_with(char::is_alphanumeric);
            return piece.to_owned();
        }
        let mut text = std::mem::take(&mut self.held);
        text.push_str(piece);
        // Where the word that may go on begins.
        let tail = text
            .char_indices()
            .rev()
            .take_while(|(_, c)| c.is_alphanumeric())
            .last()
            .map_or(text.len(), |(at, _)| at);
        // A tail that begins the text may be the rest of a word already shown.
        let more_of_one = tail == 0 && self.inside;
        if tail < text.len() && !more_of_one && mask.may_begin(&text[tail..]) {
            self.held = text.split_off(tail);
        }
        self.give(mask, text)
    }

    /// The text has ended: what waited is whole.
    pub fn end(&mut self, mask: &Mask) -> String {
        let held = std::mem::take(&mut self.held);
        let shown = self.give(mask, held);
        self.inside = false;
        shown
    }

    fn give(&mut self, mask: &Mask, mut text: String) -> String {
        if text.is_empty() {
            return text;
        }
        // The rest of a word already shown is no whole word.
        let rest = if self.inside {
            text.find(|c: char| !c.is_alphanumeric())
                .unwrap_or(text.len())
        } else {
            0
        };
        self.inside = text.ends_with(char::is_alphanumeric);
        let after = text.split_off(rest);
        text.push_str(&mask.apply(&after));
        text
    }
}

/// The mask in use, replaced when a list changes.
#[derive(Debug, Default, Clone)]
pub(crate) struct Hidden(Arc<RwLock<Arc<Mask>>>);

impl Hidden {
    pub(crate) fn now(&self) -> Arc<Mask> {
        // What is kept under this lock is whole at every moment.
        Arc::clone(&self.0.read().unwrap_or_else(PoisonError::into_inner))
    }

    pub(crate) fn set(&self, mask: Mask) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(mask);
    }

    /// Reads every list again.
    pub(crate) fn read(&self, connection: &Connection) -> rusqlite::Result<()> {
        let mut query = connection.prepare_cached("SELECT word FROM hidden_words")?;
        let words = query
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<Vec<String>>>()?;
        self.set(Mask::new(words));
        Ok(())
    }
}

impl Store {
    /// The mask of the words hidden now.
    #[must_use]
    pub fn mask(&self) -> Arc<Mask> {
        self.hidden.now()
    }

    /// The words a person hides, in the order they were added.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn hidden_words(&self, owner: PersonId) -> Result<Vec<String>, StoreError> {
        self.read(move |connection| {
            let sql = "SELECT word FROM hidden_words WHERE owner = ?1 ORDER BY added_at, word";
            let mut query = connection.prepare_cached(sql)?;
            let words = query.query_map([&owner], |row| row.get(0))?;
            Ok(words.collect::<rusqlite::Result<_>>()?)
        })
        .await
    }

    /// Hides a word, in small letters, or shows it again.
    ///
    /// # Errors
    ///
    /// Fails when the person already hides as many as may be, or the database cannot be written.
    pub async fn set_hidden_word(
        &self,
        owner: PersonId,
        word: String,
        hide: bool,
        at: i64,
    ) -> Result<(), StoreError> {
        let hidden = self.hidden.clone();
        let change = move |connection: &Connection| {
            if hide {
                let sql = "SELECT count(*) >= ?3 FROM hidden_words
                    WHERE owner = ?1 AND word <> ?2";
                let most = i64::try_from(MOST_HIDDEN).unwrap_or(i64::MAX);
                let full: bool =
                    connection.query_row(sql, params![owner, word, most], |row| row.get(0))?;
                if full {
                    return Err(StoreError::NoRoom("hidden words"));
                }
                let sql = "INSERT OR IGNORE INTO hidden_words (owner, word, added_at)
                    VALUES (?1, ?2, ?3)";
                connection.execute(sql, params![owner, word, at])?;
            } else {
                let sql = "DELETE FROM hidden_words WHERE owner = ?1 AND word = ?2";
                connection.execute(sql, params![owner, word])?;
            }
            hidden.read(connection)?;
            Ok(())
        };
        self.writer.write(change).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mask() -> Mask {
        Mask::new(["Banana", "maçã", "cofre"].map(str::to_owned))
    }

    #[test]
    fn whole_words_of_four_letters_or_more_are_hidden_in_any_case() {
        assert!(can_hide("maçã") && can_hide("cofre2"));
        for other in ["ovo", "duas palavras", "a-b-c-d", ""] {
            assert!(!can_hide(other), "{other}");
        }
        let mask = mask();
        assert_eq!(mask.apply("BANANA, Maçã e cofre."), "••••, •••• e ••••.");
        for other in ["bananada e abanana", "um cofrezinho", "maçãs"] {
            assert!(matches!(mask.apply(other), Cow::Borrowed(_)), "{other}");
        }
    }

    #[test]
    fn a_word_split_over_two_pieces_is_hidden_however_it_is_cut() {
        let mask = mask();
        for text in [
            "a maçã no cofre",
            "banana",
            "uma bananada",
            "abanana e cofre2 e o cofre",
        ] {
            let whole = mask.apply(text);
            let cuts = text.char_indices().map(|(at, _)| at).chain([text.len()]);
            for cut in cuts {
                let mut stream = Stream::default();
                let mut shown = stream.push(&mask, &text[..cut]);
                shown.push_str(&stream.push(&mask, &text[cut..]));
                shown.push_str(&stream.end(&mask));
                assert_eq!(shown, whole, "{text:?} cut at {cut}");
            }
            let mut stream = Stream::default();
            let mut shown: String = text
                .chars()
                .map(|c| stream.push(&mask, c.encode_utf8(&mut [0; 4])))
                .collect();
            shown.push_str(&stream.end(&mask));
            assert_eq!(shown, whole, "{text:?} a letter at a time");
        }
    }
}
