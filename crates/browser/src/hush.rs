//! The values that were written into pages for a person. Whatever a page does with one, copying
//! it elsewhere or showing it, no reading of the page says it again.

use std::{
    borrow::Cow,
    sync::{Mutex, MutexGuard, PoisonError},
};

use anarchy_tools::Scrubber;

/// What stands where a value was, as the scrubber writes it.
const HIDDEN: &str = "[secret]";
/// Shorter values are part of too many other words to be taken out anywhere but alone.
const SHORTEST_ANYWHERE: usize = 6;
/// Shorter values are written in pieces by too many pages to tell anything.
const SHORTEST_IN_PIECES: usize = 4;

/// The values of one browser. Kept in memory, never written anywhere.
#[derive(Default)]
pub(crate) struct Hush(Mutex<Vec<String>>);

impl Hush {
    fn values(&self) -> MutexGuard<'_, Vec<String>> {
        // Nothing done under this lock can panic halfway.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn add(&self, value: &str) {
        let mut values = self.values();
        if !value.is_empty() && !values.iter().any(|kept| kept == value) {
            values.push(value.to_owned());
        }
    }

    /// The values as they are now, ready to be taken out of a text, with those of `more`.
    pub(crate) fn known(&self, more: &[String]) -> Known {
        let mut values = self.values().clone();
        values.extend_from_slice(more);
        Known::new(values)
    }
}

/// Values ready to be taken out of text.
pub(crate) struct Known {
    long: Option<Scrubber>,
    short: Vec<String>,
    /// Without their spaces, to find one written in pieces.
    joined: Vec<String>,
}

impl Known {
    fn new(mut values: Vec<String>) -> Self {
        // As it reads once a page has collapsed its spaces.
        let collapsed: Vec<_> = values
            .iter()
            .map(|value| value.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|one| !one.is_empty() && !values.contains(one))
            .collect();
        values.extend(collapsed);
        let joined = values
            .iter()
            .map(|value| without_spaces(value))
            .filter(|value| value.chars().count() >= SHORTEST_IN_PIECES)
            .collect();
        let (short, long): (Vec<_>, Vec<_>) = values
            .into_iter()
            .partition(|value| value.chars().count() < SHORTEST_ANYWHERE);
        let long = (!long.is_empty()).then(|| Scrubber::new(long.iter().map(String::as_str)));
        Self {
            long,
            short,
            joined,
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.long.is_none() && self.short.is_empty()
    }

    pub(crate) fn scrub<'a>(&self, text: &'a str) -> Cow<'a, str> {
        let mut scrubbed = Cow::Borrowed(text);
        if let Some(long) = &self.long {
            let found = long.scrub(text);
            if found != text {
                scrubbed = Cow::Owned(found);
            }
        }
        for value in &self.short {
            if let Some(found) = without_word(&scrubbed, value) {
                scrubbed = Cow::Owned(found);
            }
        }
        scrubbed
    }

    pub(crate) fn is_in(&self, text: &str) -> bool {
        self.scrub(text) != text
    }

    /// Whether the text of several pieces put together says a value.
    pub(crate) fn is_in_pieces(&self, pieces: &str) -> bool {
        let pieces = without_spaces(pieces);
        self.joined.iter().any(|value| pieces.contains(value))
    }

    /// Whether these bytes, such as a file, hold a value as it is written.
    pub(crate) fn is_in_bytes(&self, bytes: &[u8]) -> bool {
        let text = String::from_utf8_lossy(bytes);
        self.is_in(&text)
    }
}

fn without_spaces(text: &str) -> String {
    text.split_whitespace().collect()
}

/// `text` without `value` where it stands alone, or `None` where it does not.
fn without_word(text: &str, value: &str) -> Option<String> {
    let alone = |beside: Option<char>| !beside.is_some_and(char::is_alphanumeric);
    let mut kept = String::new();
    let mut copied = 0;
    for (start, found) in text.match_indices(value) {
        let end = start + found.len();
        if alone(text[..start].chars().next_back()) && alone(text[end..].chars().next()) {
            kept.push_str(&text[copied..start]);
            kept.push_str(HIDDEN);
            copied = end;
        }
    }
    (copied > 0).then(|| {
        kept.push_str(&text[copied..]);
        kept
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_not_said_again() {
        let hush = Hush::default();
        hush.add("p@ss \"w'rd\"\t9");
        hush.add("123");
        let known = hush.known(&[]);

        for said in [
            "is p@ss \"w'rd\"\t9.",
            "is p@ss \"w'rd\" 9.",
            "?q=p%40ss%20%22w%27rd%22%099",
            r#"{"q":"p@ss \"w'rd\"\t9"}"#,
        ] {
            assert!(!known.scrub(said).contains("w'rd"), "{said}");
            assert!(!known.scrub(said).contains("w%27rd"), "{said}");
        }
        assert_eq!(
            known.scrub("code 123, order 41234"),
            "code [secret], order 41234"
        );
        assert!(known.is_in_pieces("p @ s s \" w ' r d \" 9"));
        assert!(!known.is_in("nothing of it"));
        assert!(Hush::default().known(&[]).is_empty());
    }
}
