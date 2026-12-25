//! Which of the notes and pages a person keeps go with a message: by how many of its words each
//! has, and how much each word tells apart. Nothing is better than a poor match.

use std::{
    cmp::Ordering,
    collections::{HashMap, HashSet},
};

use anarchy_store::{Having, KeptRow, Looked, Searcher, Store, StoreError};
use jiff::civil::Date;

use super::{names, rarity, words};
use crate::prompt::{cut_line, fitting, one_line};

/// Bytes of the lines of memory that go with a message.
const ROOM: usize = 800;
const MOST: usize = 4;
/// Characters of a note, and of a page, that go with a message.
const NOTE: usize = 300;
const PAGE: usize = 200;
/// Matches whose text is read, to be told or left out for being known already.
const JUDGED: usize = 12;
/// Notes read for one word to learn the names they give.
const NAMING: usize = 20;

/// How much a word counts that names a day, is a number, or was written the time before.
const LESSER: f64 = 0.5;
/// How much a word nothing has counts against what has the others.
const ABSENT: f64 = 0.6;
/// How much of a word counts for what has only one that goes with it.
const NEARLY: f64 = 0.6;
/// A word in the title of a page counts for more than one in its text.
const TITLED: f64 = 0.5;
/// Less than this is a word too usual to bring anything.
const LEAST: f64 = 0.45;
/// How much of what the words tell apart a match has to have, with one word and with more.
const WITH_ONE: f64 = 0.46;
const WITH_MORE: f64 = 0.3;
/// A match this far below the best one is not brought beside it.
const BESIDE: f64 = 0.55;

/// What a message is looked for with.
#[derive(Debug, Clone, Copy)]
pub struct Look<'a> {
    pub said: &'a str,
    /// What the person wrote the time before, for a message that goes on from it.
    pub before: Option<&'a str>,
    pub today: Date,
}

/// What the bot already has, and is not given again.
#[derive(Debug, Clone, Copy)]
pub struct Known<'a> {
    /// The keys of what was put before it in this conversation.
    pub given: &'a HashSet<String>,
    /// What it was told when the conversation began, or since.
    pub told: &'a str,
}

/// A note or a page that goes with a message.
#[derive(Debug, Clone)]
pub struct Brought {
    /// Tells it apart, and its latest change from those before.
    pub key: String,
    pub id: String,
    /// A page of the memory, and not a note, which being given counts as used.
    pub page: bool,
    /// The words of a note, the title of a page.
    pub name: String,
    pub score: f64,
    pub(super) line: String,
    pub(super) supposed: bool,
}

/// A word of the message with what it counts for.
struct Term {
    word: words::Word,
    weight: f64,
    /// Written now, not the time before.
    own: bool,
}

/// What one match has of the words.
#[derive(Default)]
struct Match {
    score: f64,
    words: usize,
    /// It has a word of this message that may bring something by itself.
    own: bool,
    titled: bool,
}

/// The words of the message, and of the one before when this one says too little by itself.
fn terms(look: Look<'_>) -> Vec<Term> {
    let said = words::of(look.said, look.today);
    let about = said.iter().filter(|word| !word.day).count();
    let mut terms: Vec<Term> = said
        .into_iter()
        .map(|word| {
            let number = word.typed.chars().all(char::is_numeric);
            let lesser = number || word.day && about > 0;
            let weight = if lesser { LESSER } else { 1.0 };
            Term {
                word,
                weight,
                own: true,
            }
        })
        .collect();
    if about <= 1
        && let Some(before) = look.before
    {
        for word in words::of(before, look.today) {
            if !word.day && terms.iter().all(|term| term.word.typed != word.typed) {
                terms.push(Term {
                    word,
                    weight: LESSER,
                    own: false,
                });
            }
        }
    }
    terms
}

fn nothing(having: &Having) -> bool {
    having.notes.is_empty() && having.pages.is_empty()
}

/// How many notes and pages have each word.
fn spread(looked: &Looked) -> Vec<(usize, usize)> {
    let counted = |having: &Having| (having.notes.len(), having.pages.len());
    looked.words.iter().map(counted).collect()
}

fn join(into: &mut Vec<i64>, more: Vec<i64>) {
    let had: HashSet<i64> = into.iter().copied().collect();
    into.extend(more.into_iter().filter(|row| !had.contains(row)));
}

/// Looks again for words that gained ways of being written, adding where those are.
async fn widen(
    store: &Store,
    searcher: &Searcher,
    looked: &mut Looked,
    more: Vec<(usize, Vec<String>)>,
) -> Result<(), StoreError> {
    if more.is_empty() {
        return Ok(());
    }
    let (at, forms): (Vec<_>, Vec<_>) = more.into_iter().unzip();
    let common = looked.common;
    let found = store.look_again(searcher.clone(), forms, common).await?;
    for (at, found) in at.into_iter().zip(found) {
        let had = &mut looked.words[at];
        join(&mut had.notes, found.notes);
        join(&mut had.pages, found.pages);
        join(&mut had.titled, found.titled);
    }
    Ok(())
}

/// The words close to those nothing has, which were likely mistyped.
async fn mistaken(
    store: &Store,
    terms: &[Term],
    looked: &Looked,
) -> Result<Vec<(usize, Vec<String>)>, StoreError> {
    let (at, typed): (Vec<_>, Vec<_>) = terms
        .iter()
        .zip(&looked.words)
        .enumerate()
        .filter(|(_, (term, having))| term.own && !term.word.day && nothing(having))
        .map(|(at, (term, _))| (at, term.word.typed.clone()))
        .unzip();
    if at.is_empty() {
        return Ok(Vec::new());
    }
    let close = store.close_in_memory(typed).await?;
    let found = at.into_iter().zip(close);
    Ok(found.filter(|(_, close)| !close.is_empty()).collect())
}

/// What the person's own notes tie to the words: the name of a kind, or the kind of a name.
async fn tied(
    store: &Store,
    searcher: &Searcher,
    terms: &[Term],
    looked: &Looked,
) -> Result<Vec<(usize, Vec<String>)>, StoreError> {
    let rows: HashSet<i64> = looked
        .words
        .iter()
        .flat_map(|having| having.notes.iter().take(NAMING))
        .copied()
        .collect();
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let rows = rows.into_iter().collect();
    let (notes, _) = store.kept_rows(searcher.clone(), rows, Vec::new()).await?;
    let pairs: HashSet<(usize, String)> = notes
        .iter()
        .flat_map(|note| names::given_in(&note.text))
        .collect();
    let mut more = Vec::new();
    for (at, term) in terms.iter().enumerate() {
        let forms = &term.word.forms;
        let mut also = Vec::new();
        for (kind, name) in &pairs {
            if term.word.kind == Some(*kind) && !forms.contains(name) {
                also.push(name.clone());
            } else if forms.contains(name) {
                also.extend(words::alike(*kind));
            }
        }
        if !also.is_empty() {
            more.push((at, also));
        }
    }
    Ok(more)
}

/// Where what goes with each word is, for the words that have something that goes with them.
async fn around(
    store: &Store,
    searcher: &Searcher,
    terms: &[Term],
    common: u32,
) -> Result<Vec<Having>, StoreError> {
    let (at, forms): (Vec<_>, Vec<_>) = terms
        .iter()
        .enumerate()
        .filter(|(_, term)| term.own && !term.word.near.is_empty())
        .map(|(at, term)| (at, term.word.near.clone()))
        .unzip();
    let mut near = vec![Having::default(); terms.len()];
    if !at.is_empty() {
        let found = store.look_again(searcher.clone(), forms, common).await?;
        for (at, found) in at.into_iter().zip(found) {
            near[at] = found;
        }
    }
    Ok(near)
}

/// The matches worth reading, the best first: whether each is a page, its row and its score. How
/// much a word tells apart is judged by `typed`, how many have it as written: a name it stands
/// for may be everywhere without the word saying less.
fn ranked(
    terms: &[Term],
    looked: &Looked,
    near: &[Having],
    typed: &[(usize, usize)],
) -> Vec<(bool, i64, f64)> {
    let mut found: HashMap<(bool, i64), Match> = HashMap::new();
    let mut total = 0.0;
    let most = looked.common as usize;
    let nothing_near = Having::default();
    for (at, ((term, having), typed)) in terms.iter().zip(&looked.words).zip(typed).enumerate() {
        let (mut notes, mut pages) = match typed {
            (0, 0) => (having.notes.len(), having.pages.len()),
            typed => *typed,
        };
        let near = near.get(at).unwrap_or(&nothing_near);
        let usual = near.notes.len() > most || near.pages.len() > most;
        let near = if usual { &nothing_near } else { near };
        // Nothing has it as typed, nor by another name: what goes with it is all there is.
        let weight = if notes + pages == 0 {
            (notes, pages) = (near.notes.len(), near.pages.len());
            term.weight * NEARLY
        } else {
            term.weight
        };
        // Only a word written now counts against.
        if notes + pages == 0 {
            if term.own {
                total += term.weight * ABSENT;
            }
            continue;
        }
        if notes > most || pages > most {
            continue;
        }
        let count = u32::try_from(notes + pages).unwrap_or(u32::MAX);
        let rare = rarity(count, looked.kept);
        total += weight * rare;
        let titled: HashSet<i64> = having.titled.iter().chain(&near.titled).copied().collect();
        let own = term.own && term.weight >= 1.0;
        let mut counted = HashSet::new();
        for (from, share) in [
            (having, term.weight * rare),
            (near, term.weight * NEARLY * rare),
        ] {
            let notes = from.notes.iter().map(|row| (false, *row));
            let pages = from.pages.iter().map(|row| (true, *row));
            for (page, row) in notes.chain(pages) {
                if !counted.insert((page, row)) {
                    continue;
                }
                let one = found.entry((page, row)).or_default();
                one.score += share;
                one.words += 1;
                one.own |= own;
                if page && titled.contains(&row) {
                    one.score += share * TITLED;
                    one.titled = true;
                }
            }
        }
    }
    let mut ranked: Vec<_> = found
        .into_iter()
        .filter(|((page, _), one)| {
            let has = one.score / total;
            let enough = if one.words > 1 { WITH_MORE } else { WITH_ONE };
            let weak_page = *page && !one.titled && one.words < 2;
            one.own && one.score >= LEAST && has >= enough && !weak_page
        })
        .map(|((page, row), one)| (page, row, one.score))
        .collect();
    ranked.sort_by(|one, other| {
        let by_score = other.2.partial_cmp(&one.2).unwrap_or(Ordering::Equal);
        by_score.then_with(|| other.1.cmp(&one.1))
    });
    ranked.truncate(JUDGED);
    ranked
}

fn brought(page: bool, row: &KeptRow, score: f64) -> Brought {
    let kind = if page { "p" } else { "n" };
    let key = format!("{kind}:{}:{}", row.id, row.changed);
    let (name, line) = if page {
        let title = one_line(&row.title);
        let line = format!("Page \"{title}\": {}", cut_line(&row.text, PAGE));
        (title, line)
    } else {
        let mark = if row.confirmed { "" } else { "? " };
        let until = row.until.as_deref();
        let until = until
            .map(|day| format!(" (until {day})"))
            .unwrap_or_default();
        let text = cut_line(&row.text, NOTE);
        (row.text.clone(), format!("{mark}{text}{until}"))
    };
    Brought {
        key,
        id: row.id.clone(),
        page,
        name,
        score,
        line,
        supposed: !page && !row.confirmed,
    }
}

/// Whether the bot has it already: given before, or whole in what it was told.
fn has(known: Known<'_>, page: bool, row: &KeptRow, one: &Brought) -> bool {
    // A page is only named in what a conversation begins with, so its words are still new.
    let told = !page && known.told.contains(&cut_line(&row.text, NOTE));
    told || known.given.contains(&one.key)
}

/// The notes and pages that go with a message, the best first. Empty when none matches well.
///
/// # Errors
///
/// Fails when the database cannot be read.
pub async fn memories(
    store: &Store,
    searcher: Searcher,
    look: Look<'_>,
    known: Known<'_>,
) -> Result<Vec<Brought>, StoreError> {
    let mut terms = terms(look);
    if terms.is_empty() {
        return Ok(Vec::new());
    }
    let forms = terms.iter().map(|term| term.word.forms.clone()).collect();
    let mut looked = store.look_for(searcher.clone(), forms).await?;
    let close = mistaken(store, &terms, &looked).await?;
    for (at, close) in &close {
        terms[*at].word.forms.extend(close.iter().cloned());
    }
    widen(store, &searcher, &mut looked, close).await?;
    let typed = spread(&looked);
    let also = tied(store, &searcher, &terms, &looked).await?;
    widen(store, &searcher, &mut looked, also).await?;

    let mut best = ranked(&terms, &looked, &[], &typed);
    // What only goes with a word is asked for when the words themselves bring nothing.
    let last_resort = best.is_empty();
    if last_resort {
        let near = around(store, &searcher, &terms, looked.common).await?;
        best = ranked(&terms, &looked, &near, &typed);
    }
    let ranked = best;
    if ranked.is_empty() {
        return Ok(Vec::new());
    }
    let of = |wanted: bool| {
        let rows = ranked.iter().filter(|(page, ..)| *page == wanted);
        rows.map(|(_, row, _)| *row).collect::<Vec<_>>()
    };
    let (notes, pages) = store.kept_rows(searcher, of(false), of(true)).await?;
    let mut found = Vec::new();
    for (page, row, score) in ranked {
        let rows = if page { &pages } else { &notes };
        let Some(row) = rows.iter().find(|one| one.row == row) else {
            continue;
        };
        let one = brought(page, row, score);
        if !has(known, page, row, &one) {
            found.push(one);
        }
    }
    let best = found.first().map_or(0.0, |one| one.score);
    found.retain(|one| one.score >= best * BESIDE);
    found.truncate(MOST);
    let mut room = ROOM;
    let fit = fitting(found.iter().map(|one| one.line.clone()), &mut room).len();
    found.truncate(fit);
    Ok(found)
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn having(notes: &[i64]) -> Having {
        Having {
            notes: notes.to_vec(),
            ..Having::default()
        }
    }

    fn looked(words: Vec<Having>) -> Looked {
        Looked {
            kept: 100,
            common: 8,
            words,
        }
    }

    fn asked(said: &str) -> Vec<Term> {
        terms(Look {
            said,
            before: None,
            today: date(2026, 12, 23),
        })
    }

    #[test]
    fn a_common_word_brings_nothing_and_a_rare_one_does() {
        let terms = asked("reuniao dentista");
        let many: Vec<i64> = (0..9).collect();

        let looked = looked(vec![having(&many), having(&[20])]);
        let found = ranked(&terms, &looked, &[], &spread(&looked));

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].1, 20);
    }

    #[test]
    fn one_word_among_many_that_nothing_has_is_a_poor_match() {
        let terms = asked("trocar fritadeira sanduicheira");
        let nothing = || having(&[]);

        let looked = looked(vec![having(&[1]), nothing(), nothing()]);
        let found = ranked(&terms, &looked, &[], &spread(&looked));

        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn a_short_message_takes_the_words_of_the_one_before_which_bring_nothing_by_themselves() {
        let terms = terms(Look {
            said: "e o do Caio?",
            before: Some("quando é o aniversário da Lia?"),
            today: date(2026, 12, 23),
        });
        let typed: Vec<_> = terms.iter().map(|term| term.word.typed.as_str()).collect();
        assert_eq!(typed, ["caio", "aniversario", "lia"]);

        // The second note has only the words of before.
        let looked = looked(vec![having(&[1]), having(&[1, 2]), having(&[2])]);
        let found = ranked(&terms, &looked, &[], &spread(&looked));

        assert_eq!(found.iter().map(|one| one.1).collect::<Vec<_>>(), [1]);
    }
}
