//! What is said to be a password: the value written right after "senha:" and the like. The table is
//! read by the screen too, which warns before one is sent, so that both tell the same. It is told by
//! the words alone, so that covering it says nothing of what anybody keeps.

use std::{ops::Range, sync::LazyLock};

use serde::Deserialize;

use crate::shapes::Pairs;

#[derive(Default, Deserialize)]
struct Table {
    /// The words that say what comes, in small letters.
    labels: Vec<String>,
    marks: Vec<String>,
    /// Those that are marks too, with a space before them.
    verbs: Vec<String>,
    /// How many words may stand between the label and the mark.
    words: usize,
}

static TABLE: LazyLock<Table> =
    LazyLock::new(|| serde_json::from_str(include_str!("said.json")).unwrap_or_default());

/// The first two characters of each label, in either case.
static OPENINGS: LazyLock<Pairs> = LazyLock::new(|| {
    let cases = |byte: u8| [byte, byte.to_ascii_uppercase()];
    let labels = TABLE.labels.iter();
    let starts = labels.filter_map(|label| label.as_bytes().first_chunk::<2>());
    Pairs::new(starts.flat_map(|&[first, second]| {
        cases(first)
            .into_iter()
            .flat_map(move |first| cases(second).map(move |second| [first, second]))
    }))
});

/// Whether what comes before `at` lets a word begin there.
fn starts_a_word(text: &str, at: usize) -> bool {
    !text[..at].ends_with(char::is_alphabetic)
}

/// Where the label that begins at `at` ends, when one does.
fn label_at(text: &str, at: usize) -> Option<usize> {
    let rest = &text.as_bytes()[at..];
    TABLE.labels.iter().find_map(|label| {
        let end = at + label.len();
        let written = rest.get(..label.len())?;
        let whole = written.eq_ignore_ascii_case(label.as_bytes())
            && !text[end..].starts_with(char::is_alphabetic);
        whole.then_some(end)
    })
}

fn spaces(text: &str, from: usize) -> usize {
    text.len() - from - text[from..].trim_start_matches([' ', '\t']).len()
}

/// Where the mark that stands at `at` ends, and whether it is a sign rather than a word.
fn mark_at(text: &str, at: usize) -> Option<(usize, bool)> {
    let rest = &text[at..];
    if let Some(mark) = TABLE.marks.iter().find(|mark| rest.starts_with(*mark)) {
        return Some((at + mark.len(), true));
    }
    if !text[..at].ends_with([' ', '\t']) {
        return None;
    }
    TABLE.verbs.iter().find_map(|verb| {
        let written: String = rest.chars().take(verb.chars().count()).collect();
        let end = at + written.len();
        let whole =
            written.to_lowercase() == *verb && !text[end..].starts_with(char::is_alphabetic);
        whole.then_some((end, false))
    })
}

/// What a password is made of and a word of a sentence is not.
fn looks_made(value: &str) -> bool {
    let lower = value.to_lowercase();
    if value.chars().count() < 4 || lower.starts_with("http://") || lower.starts_with("https://") {
        return false;
    }
    let digits = value.chars().filter(char::is_ascii_digit).count();
    let odd = |c: char| !(c.is_alphanumeric() || "-/'’.".contains(c));
    let humped = value
        .chars()
        .zip(value.chars().skip(1))
        .any(|(one, next)| one.is_lowercase() && next.is_uppercase());
    digits >= 4
        || (digits > 0 && value.chars().any(char::is_alphabetic))
        || value.chars().any(odd)
        || humped
}

/// What stands for a password, as `<yours>` does, and is none.
fn stands_for_one(value: &str) -> bool {
    value.starts_with(['[', '<', '●'])
}

/// The value written from `from` on: where what was read ends, and the password, when it is one.
fn value_at(text: &str, from: usize, sign: bool) -> Option<(usize, Option<Range<usize>>)> {
    let from = from + spaces(text, from);
    let rest = &text[from..];
    let closing = match rest.chars().next()? {
        '"' => Some('"'),
        '\'' => Some('\''),
        '“' => Some('”'),
        _ => None,
    };
    if let Some(closing) = closing {
        let open = rest.chars().next().map_or(0, char::len_utf8);
        let line = rest[open..].split('\n').next().unwrap_or_default();
        if let Some(length) = line.find(closing) {
            let inner = &line[..length];
            if inner.chars().count() >= 3 {
                let start = from + open;
                let secret = (!stands_for_one(inner)).then_some(start..start + length);
                return Some((start + length + closing.len_utf8(), secret));
            }
        }
    }
    let end = from + rest.find(char::is_whitespace).unwrap_or(rest.len());
    if end == from {
        return None;
    }
    let value = text[from..end].trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']']);
    let to = from + value.len();
    // Alone to the end of its line, after a sign, even a plain word is what was asked.
    let after = &text[to..];
    let after = after.strip_prefix(['.', '!']).unwrap_or(after);
    let after = after.trim_start_matches([' ', '\t']);
    let alone = sign && value.chars().count() >= 4 && (after.is_empty() || after.starts_with('\n'));
    let secret = !stands_for_one(value) && (alone || looks_made(value));
    Some((end, secret.then_some(from..to)))
}

/// What follows a label that ends at `at`: past a few words, the mark and the value.
fn value_after(text: &str, mut at: usize) -> Option<(usize, Option<Range<usize>>)> {
    for _ in 0..=TABLE.words {
        let next = at + spaces(text, at);
        let found = mark_at(text, next).and_then(|(end, sign)| value_at(text, end, sign));
        if found.is_some() {
            return found;
        }
        if next == at {
            return None;
        }
        let rest = &text[next..];
        let word = rest
            .find(|c: char| !(c.is_alphanumeric() || c == '.' || c == '-'))
            .unwrap_or(rest.len());
        let word = rest[..word].find("->").unwrap_or(word);
        if word == 0 {
            return None;
        }
        at = next + word;
    }
    None
}

/// Where a password said to be one stands in a text.
pub(crate) fn find(text: &str, found: &mut Vec<Range<usize>>) {
    let openings = &*OPENINGS;
    let mut past = 0;
    for (at, two) in text.as_bytes().windows(2).enumerate() {
        if !openings.has(two[0], two[1])
            || at < past
            || !text.is_char_boundary(at)
            || !starts_a_word(text, at)
        {
            continue;
        }
        if let Some((end, secret)) = label_at(text, at).and_then(|end| value_after(text, end)) {
            found.extend(secret);
            past = end;
        }
    }
}

/// Whether what follows a label may still change what is said of it: not yet a few words past it,
/// or inside quotes.
fn pending(rest: &str) -> bool {
    rest.split_whitespace().nth(TABLE.words + 3).is_none()
        || rest.matches('"').count() % 2 == 1
        || rest.matches('“').count() > rest.matches('”').count()
}

/// Of a text that goes on arriving, where a label whose value may still be coming begins. `inside`
/// says its first character goes on a word already shown.
pub(crate) fn may_begin(text: &str, inside: bool) -> Option<usize> {
    let line = text.rfind('\n').map_or(0, |at| at + 1);
    let bytes = text.as_bytes();
    let openings = &*OPENINGS;
    // Asked at every piece of a stream: most places are told apart by their first two letters.
    let may_open = |at: usize| match bytes[at..] {
        [first, second, ..] => openings.has(first, second),
        // The last letter of what has come, which may be the first of a label.
        _ => TABLE.labels.iter().any(|label| {
            label.as_bytes().first() == bytes.get(at).map(u8::to_ascii_lowercase).as_ref()
        }),
    };
    (line..bytes.len())
        .filter(|&at| may_open(at) && text.is_char_boundary(at))
        .filter(|&at| starts_a_word(text, at) && !(at == 0 && inside))
        .find(|&at| {
            if let Some(end) = label_at(text, at) {
                return pending(&text[end..]);
            }
            // The label itself cut in two.
            let rest = &text.as_bytes()[at..];
            TABLE.labels.iter().any(|label| {
                let start = label.as_bytes().get(..rest.len());
                start.is_some_and(|start| start.eq_ignore_ascii_case(rest))
            })
        })
}

#[cfg(test)]
mod tests {
    use anyhow::{Result, ensure};

    use super::*;

    #[derive(Deserialize)]
    struct Case {
        text: String,
        value: String,
    }

    fn told(text: &str) -> Vec<&str> {
        let mut found = Vec::new();
        find(text, &mut found);
        found.into_iter().map(|range| &text[range]).collect()
    }

    /// Catches a password said to be one and shown, and the screen and the server telling apart.
    #[test]
    fn what_is_said_to_be_a_password_is_told() -> Result<()> {
        let cases: Vec<Case> = serde_json::from_str(include_str!("said_cases.json"))?;
        ensure!(!cases.is_empty());
        for case in cases {
            let expected: Vec<&str> = [case.value.as_str()]
                .into_iter()
                .filter(|value| !value.is_empty())
                .collect();
            let found = told(&case.text);
            ensure!(found == expected, "{}: {found:?}", case.text);
        }
        Ok(())
    }

    /// Catches an ordinary sentence with a part of it covered.
    #[test]
    fn ordinary_sentences_are_left_as_they_are() -> Result<()> {
        let usual: Vec<String> = serde_json::from_str(include_str!("usual.json"))?;
        assert_eq!(usual.len(), 200);
        let covered: Vec<&String> = usual.iter().filter(|one| !told(one).is_empty()).collect();
        ensure!(covered.is_empty(), "{covered:?}");
        Ok(())
    }
}
