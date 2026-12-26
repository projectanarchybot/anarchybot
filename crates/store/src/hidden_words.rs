//! What is not to be read back: the words people want hidden, the passwords and keys they keep and
//! whatever is made as a key is. What is kept stays as it was written: all of it is taken out of
//! what is read to be shown, sent or told to a bot.

use std::{
    borrow::Cow,
    collections::{BTreeSet, HashSet},
    ops::Range,
    sync::{Arc, PoisonError, RwLock},
};

use rusqlite::{Connection, params};

use crate::{
    Card, Fact, Line, Message, PersonId, StartedTurn, Store, StoreError, kept_values::KeptValues,
    said, shapes,
};

/// What stands where a hidden word was.
pub const HIDDEN_WORD: &str = "••••";
/// What stands where a password or a key was: not the mark of a word, so that each is put back
/// by its own rule.
pub const SECRET_MARK: &str = "●●●●●●";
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

/// What is taken out, of everybody of the house: what one hides or keeps shows to nobody.
#[derive(Default)]
pub struct Mask {
    /// The passwords and keys kept that are taken out wherever they are written.
    kept: Arc<KeptValues>,
    /// In order, so that whether one begins so is found at once, at every piece of a stream.
    words: BTreeSet<String>,
    /// The characters of the longest, so that longer runs are passed over at once.
    longest: usize,
}

impl std::fmt::Debug for Mask {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Mask(..)")
    }
}

impl Mask {
    #[must_use]
    pub fn new(words: impl IntoIterator<Item = String>) -> Self {
        let words: BTreeSet<String> = words.into_iter().map(|word| word.to_lowercase()).collect();
        let longest = words.iter().map(|word| word.chars().count()).max();
        Self {
            kept: Arc::default(),
            longest: longest.unwrap_or_default(),
            words,
        }
    }

    /// The same, taking out these kept values too: those of them that no list holds. The others
    /// are covered only where they are said to be passwords, kept or not.
    #[must_use]
    pub fn keeping(mut self, kept: Vec<String>) -> Self {
        self.kept = Arc::new(KeptValues::new(kept));
        self
    }

    /// Whether nobody hides a word or keeps a value. What is made as a key is taken out anyway.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.words.is_empty() && self.kept.is_empty()
    }

    /// Whether a text holds a mark that may stand over what is taken out.
    #[must_use]
    pub fn marks(&self, text: &str) -> bool {
        text.contains(SECRET_MARK) || !self.is_empty() && text.contains(HIDDEN_WORD)
    }

    /// Whether a hidden word is in the text.
    #[must_use]
    pub fn hides_word(&self, text: &str) -> bool {
        !self.word_ranges(text).is_empty()
    }

    /// Where the passwords and keys stand in a text, apart from one another and in order.
    fn secret_ranges(&self, text: &str) -> Vec<Range<usize>> {
        let mut found = shapes::find(text);
        said::find(text, &mut found);
        // One that is a hidden word is taken out as the word it is.
        found.retain(|range| !self.words.contains(&text[range.clone()].to_lowercase()));
        self.kept.find(text, &mut found);
        found.sort_unstable_by_key(|range| range.start);
        found.dedup_by(|next, first| {
            let over = next.start < first.end;
            if over {
                first.end = first.end.max(next.end);
            }
            over
        });
        found
    }

    /// The passwords and keys in a text, as they are written there.
    #[must_use]
    pub fn secrets_in<'a>(&self, text: &'a str) -> Vec<&'a str> {
        let found = self.secret_ranges(text);
        found.into_iter().map(|range| &text[range]).collect()
    }

    /// The kept values written in this, of those taken out wherever they are.
    pub fn kept_within<'a>(&'a self, text: &'a str) -> impl Iterator<Item = &'a str> {
        self.kept.within(text)
    }

    /// Where each hidden word stands in a text, whole and in any case.
    fn word_ranges(&self, text: &str) -> Vec<Range<usize>> {
        let mut found = Vec::new();
        if self.words.is_empty() {
            return found;
        }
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
                    found.push(from..at);
                }
            }
        }
        found
    }

    /// The text with each password, key and hidden word replaced.
    #[must_use]
    pub fn apply<'a>(&self, text: &'a str) -> Cow<'a, str> {
        let secrets = self.secret_ranges(text);
        if secrets.is_empty() {
            return self.apply_words(text);
        }
        let mut hidden = String::with_capacity(text.len());
        let mut kept = 0;
        for range in secrets {
            hidden.push_str(&self.apply_words(&text[kept..range.start]));
            hidden.push_str(SECRET_MARK);
            kept = range.end;
        }
        hidden.push_str(&self.apply_words(&text[kept..]));
        Cow::Owned(hidden)
    }

    fn apply_words<'a>(&self, text: &'a str) -> Cow<'a, str> {
        let found = self.word_ranges(text);
        if found.is_empty() {
            return Cow::Borrowed(text);
        }
        let mut hidden = String::with_capacity(text.len());
        let mut kept = 0;
        for range in found {
            hidden.push_str(&text[kept..range.start]);
            hidden.push_str(HIDDEN_WORD);
            kept = range.end;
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

    /// Takes the words out of what a bot put under an answer.
    pub fn card(&self, card: &mut Card) {
        card.steps.iter_mut().for_each(|step| self.hide(step));
        card.paid
            .iter_mut()
            .for_each(|one| self.hide(&mut one.what));
        if let Some(ready) = &mut card.ready {
            self.hide(&mut ready.title);
            self.hide(&mut ready.text);
        }
    }

    /// Takes the words out of a memory, and of what it was before.
    pub fn fact(&self, fact: &mut Fact) {
        self.hide(&mut fact.text);
        if let Some(former) = &mut fact.former {
            self.hide(&mut former.text);
        }
    }

    /// Takes the words out of what a bot said in a message, of its steps and of what is quoted.
    pub fn message(&self, message: &mut Message) {
        if let Some(card) = &mut message.card {
            self.card(card);
        }
        if let Some(origin) = &mut message.origin {
            self.hide(&mut origin.title);
        }
        // What was sent on to a group is a bot's too.
        if message.agent_id.is_some() || message.origin.is_some() {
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
        if let Some(approval) = &mut message.approval {
            for said in &mut approval.explained {
                self.hide(said);
            }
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
        self.lines(&mut turn.news);
        // The answer of a bot, which may carry a word of another person's.
        if let Some(told) = &mut turn.told_before {
            self.hide(told);
        }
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
        let mut from = self.words.range(lower.clone()..);
        from.next().is_some_and(|word| word.starts_with(&lower))
    }
}

/// Characters of its line around a mask that must be as they were for it to be told which it is,
/// and the fewest that count when only one whole side of it is.
const CONTEXT: usize = 8;
const SIDE: usize = 4;

/// A text as it is shown, cut at each mask, and what each mask stands for.
struct Shown<'a> {
    text: String,
    under: Vec<&'a str>,
}

impl<'a> Shown<'a> {
    fn of(mask: &Mask, original: &'a str) -> Self {
        let mut text = String::with_capacity(original.len());
        let mut under = Vec::new();
        let mut kept = 0;
        let end = original.len()..original.len();
        for range in mask.word_ranges(original).into_iter().chain([end]) {
            let plain = &original[kept..range.start];
            // The very mask, written there by someone, stands for itself.
            under.extend(plain.matches(HIDDEN_WORD));
            text.push_str(plain);
            if !range.is_empty() {
                text.push_str(HIDDEN_WORD);
                under.push(&original[range.clone()]);
            }
            kept = range.end;
        }
        Self { text, under }
    }
}

/// What stands on the line of a mask before and after it: the rest of the text says nothing of
/// which one it is.
fn line<'a>(before: &'a str, after: &'a str) -> (&'a str, &'a str) {
    let left = before.rfind('\n').map_or(before, |at| &before[at + 1..]);
    let right = after.find('\n').map_or(after, |at| &after[..at]);
    (left, right)
}

/// Characters alike from the start of both, or from their end.
fn alike(one: impl Iterator<Item = char>, other: impl Iterator<Item = char>) -> usize {
    one.zip(other).take_while(|(a, b)| a == b).count()
}

impl Mask {
    /// A text written from one that was read with words hidden, with each word put back where its
    /// mask stayed, so that saving never writes a mask over a word. `originals` are the texts it
    /// may have been read from; with none, nothing is written over.
    pub(crate) fn unmask(&self, originals: &[&str], text: String) -> Result<String, StoreError> {
        let text = self.uncover(originals, text)?;
        if originals.is_empty() || !text.contains('•') {
            return Ok(text);
        }
        let shown: Vec<_> = originals.iter().map(|one| Shown::of(self, one)).collect();
        // As it was read, or as it is kept.
        for (original, shown) in originals.iter().zip(&shown) {
            if text == shown.text || text == *original {
                return Ok((*original).to_owned());
            }
        }
        let parts: Vec<&str> = text.split(HIDDEN_WORD).collect();
        // What is left of a mask taken away by half would be written over its word.
        let broken = parts.iter().any(|part| part.contains("••"))
            || parts
                .windows(2)
                .any(|pair| pair[0].ends_with('•') || pair[1].starts_with('•'));
        if broken && shown.iter().any(|one| !one.under.is_empty()) {
            return Err(StoreError::Masked);
        }
        let around: Vec<Vec<&str>> = shown
            .iter()
            .map(|one| one.text.split(HIDDEN_WORD).collect())
            .collect();
        let mut restored = parts[0].to_owned();
        let mut used = HashSet::new();
        let mut twice = HashSet::new();
        for pair in parts.windows(2) {
            let after = pair[1];
            let (left, right) = line(pair[0], after);
            let mut most = 0;
            let mut best = Vec::new();
            for (which, around) in around.iter().enumerate() {
                for (at, read) in around.windows(2).enumerate() {
                    let (read_left, read_right) = line(read[0], read[1]);
                    let score = alike(read_left.chars().rev(), left.chars().rev())
                        + alike(read_right.chars(), right.chars());
                    let (same_left, same_right) = (read_left == left, read_right == right);
                    let sure = score >= CONTEXT
                        || same_left && (same_right || left.len() >= SIDE)
                        || same_right && right.len() >= SIDE;
                    if !sure || score < most {
                        continue;
                    }
                    if score > most {
                        best.clear();
                        most = score;
                    }
                    best.push((which, at));
                }
            }
            let Some(&first) = best.first() else {
                return Err(StoreError::Masked);
            };
            let word = shown[first.0].under[first.1];
            if best
                .iter()
                .any(|&(which, at)| shown[which].under[at] != word)
            {
                return Err(StoreError::Masked);
            }
            match best.iter().find(|place| !used.contains(*place)) {
                Some(&place) => {
                    used.insert(place);
                }
                None => {
                    twice.insert(first.0);
                }
            }
            restored.push_str(word);
            restored.push_str(after);
        }
        // Two masks read as the same one while another is nowhere: one word would take its place.
        if twice
            .iter()
            .any(|&which| (0..shown[which].under.len()).any(|at| !used.contains(&(which, at))))
        {
            return Err(StoreError::Masked);
        }
        Ok(restored)
    }
}

/// A text that arrives in pieces: the end of a piece that may be half of what is taken out waits
/// for the rest of it.
#[derive(Debug, Default)]
pub struct Stream {
    held: String,
    /// The last character given out was part of a word, so what follows is more of it.
    inside: bool,
}

impl Mask {
    /// A text with the passwords and keys of the one it was read from put back where their marks
    /// are. Refused when which is which cannot be told, so that a mark is never saved over one.
    fn uncover(&self, originals: &[&str], text: String) -> Result<String, StoreError> {
        let marks = text.matches(SECRET_MARK).count();
        if marks == 0 {
            return Ok(text);
        }
        let under: Vec<_> = originals.iter().map(|one| self.secrets_in(one)).collect();
        let Some(secrets) = under.iter().find(|secrets| secrets.len() == marks) else {
            return match under.iter().all(Vec::is_empty) {
                true => Ok(text),
                false => Err(StoreError::Masked),
            };
        };
        let mut parts = text.split(SECRET_MARK);
        let mut restored = parts.next().unwrap_or_default().to_owned();
        for (secret, part) in secrets.iter().zip(parts) {
            restored.push_str(secret);
            restored.push_str(part);
        }
        Ok(restored)
    }
}

impl Stream {
    /// What of the text so far can be shown.
    pub fn push(&mut self, mask: &Mask, piece: &str) -> String {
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
        let word =
            (tail < text.len() && !more_of_one && mask.may_begin(&text[tail..])).then_some(tail);
        let held = [
            word,
            shapes::may_begin(&text, self.inside),
            mask.kept.may_begin(&text),
            said::may_begin(&text, self.inside),
        ];
        if let Some(at) = held.into_iter().flatten().min() {
            self.held = text.split_off(at);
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

    fn cover(&self, kept: Vec<String>) {
        let mut mask = self.0.write().unwrap_or_else(PoisonError::into_inner);
        let words = mask.words.iter().cloned();
        *mask = Arc::new(Mask::new(words).keeping(kept));
    }

    /// Reads every list again.
    pub(crate) fn read(&self, connection: &Connection) -> rusqlite::Result<()> {
        let mut query = connection.prepare_cached("SELECT word FROM hidden_words")?;
        let words = query
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<Vec<String>>>()?;
        let mut mask = Mask::new(words);
        mask.kept = Arc::clone(&self.now().kept);
        self.set(mask);
        Ok(())
    }
}

impl Store {
    /// The mask of the words hidden now.
    #[must_use]
    pub fn mask(&self) -> Arc<Mask> {
        self.hidden.now()
    }

    /// Takes these kept values, opened, out of all that is shown from now on.
    pub fn cover(&self, kept: Vec<String>) {
        self.hidden.cover(kept);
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

    /// What is shown of a text that arrives in two pieces.
    fn told_in_two(mask: &Mask, text: &str, cut: usize) -> String {
        let mut stream = Stream::default();
        let mut told = stream.push(mask, &text[..cut]);
        told.push_str(&stream.push(mask, &text[cut..]));
        told.push_str(&stream.end(mask));
        told
    }

    /// Catches a key or a kept password shown, whole or cut in two pieces.
    #[test]
    fn keys_and_kept_passwords_are_hidden_however_they_arrive() {
        let kept = "Zu9! kq-Rm4#xW";
        let mask = Mask::default().keeping(vec![kept.to_owned()]);
        let key = ["sk-ant-api03-", "Ab3dEf6hIj9kLm2nOp5qRs8t"].concat();
        let text = format!("entra com {kept} e a chave {key}, a senha do wifi é casa1234 e só");
        let shown = format!(
            "entra com {SECRET_MARK} e a chave {SECRET_MARK}, a senha do wifi é {SECRET_MARK} e só"
        );
        assert_eq!(mask.apply(&text), shown);
        let cuts = text.char_indices().map(|(at, _)| at).chain([text.len()]);
        for cut in cuts {
            assert_eq!(told_in_two(&mask, &text, cut), shown, "cut at {cut}");
        }
        assert_eq!(letter_by_letter(&mask, &text), shown);
    }

    /// Catches what is shown telling that somebody keeps a password that can be guessed.
    #[test]
    fn a_password_that_can_be_guessed_changes_nothing_of_what_is_shown() {
        let keeping = Mask::default().keeping(vec!["futebol10".to_owned(), "12345678".to_owned()]);
        let empty = Mask::default();
        let text = "tente futebol10, 12345678 ou abc123; a senha: futebol10 e o time de futebol";
        assert_eq!(keeping.apply(text), empty.apply(text));
        let cuts = text.char_indices().map(|(at, _)| at).chain([text.len()]);
        for cut in cuts {
            assert_eq!(
                told_in_two(&keeping, text, cut),
                told_in_two(&empty, text, cut),
                "cut at {cut}"
            );
        }
        assert_eq!(
            letter_by_letter(&keeping, text),
            letter_by_letter(&empty, text)
        );
    }

    /// What is shown of a text that arrives a letter at a time.
    fn letter_by_letter(mask: &Mask, text: &str) -> String {
        let mut stream = Stream::default();
        let mut shown: String = text
            .chars()
            .map(|c| stream.push(mask, c.encode_utf8(&mut [0; 4])))
            .collect();
        shown.push_str(&stream.end(mask));
        shown
    }

    /// Catches a mark saved over the key it stands for.
    #[test]
    fn a_text_saved_as_it_was_read_keeps_its_keys() -> Result<(), StoreError> {
        let mask = Mask::default().keeping(vec!["Zu9!kq-Rm4#xW".to_owned()]);
        let original = "senha Zu9!kq-Rm4#xW do mercado";
        let read = mask.apply(original).into_owned();
        assert_eq!(mask.unmask(&[original], read.clone())?, original);
        let edited = format!("{read} novo");
        assert_eq!(
            mask.unmask(&[original], edited)?,
            format!("{original} novo")
        );
        let twice = format!("{read} {SECRET_MARK}");
        assert!(matches!(
            mask.unmask(&[original], twice),
            Err(StoreError::Masked)
        ));
        Ok(())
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
                assert_eq!(
                    told_in_two(&mask, text, cut),
                    whole,
                    "{text:?} cut at {cut}"
                );
            }
            let shown = letter_by_letter(&mask, text);
            assert_eq!(shown, whole, "{text:?} a letter at a time");
        }
    }

    const KEPT: &str = "Senha do banco: cofre.\nSenha do email: banana.\nOutra linha.";

    fn unmasked(text: &str) -> Result<String, StoreError> {
        mask().unmask(&[KEPT], text.to_owned())
    }

    #[test]
    fn saving_what_was_read_puts_each_word_back_where_its_mask_stayed() -> anyhow::Result<()> {
        let read = mask().apply(KEPT).into_owned();
        assert_eq!(unmasked(&read)?, KEPT);
        let edited = read.replace("Outra linha.", "Mais uma, nova.");
        assert_eq!(
            unmasked(&edited)?,
            KEPT.replace("Outra linha.", "Mais uma, nova.")
        );
        // The words follow their lines, and a line taken away takes its word.
        let swapped = "Senha do email: ••••.\nSenha do banco: ••••.\nOutra linha.";
        assert_eq!(
            unmasked(swapped)?,
            "Senha do email: banana.\nSenha do banco: cofre.\nOutra linha."
        );
        assert_eq!(
            unmasked("Senha do email: ••••.\nOutra linha.")?,
            "Senha do email: banana.\nOutra linha."
        );
        assert_eq!(unmasked("Nada escondido.")?, "Nada escondido.");
        Ok(())
    }

    #[test]
    fn what_cannot_be_told_for_certain_is_not_saved() {
        for text in [
            "Outra coisa •••• aqui",
            "Senha do banco: •••.\nOutra linha.",
            "Senha do banco: ••••.\nSenha do banco: ••••.\nOutra linha.",
        ] {
            assert!(
                matches!(unmasked(text), Err(StoreError::Masked)),
                "{text:?}"
            );
        }
        let twins = "Senha: cofre\nSenha: banana\n";
        let one_left = mask().unmask(&[twins], "Senha: ••••\n".to_owned());
        assert!(matches!(one_left, Err(StoreError::Masked)));
    }
}
