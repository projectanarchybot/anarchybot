//! The kept values that are taken out wherever they are written: only those nobody would find in a
//! list. Covering one that can be guessed would tell who guesses it that somebody keeps it.

use std::{
    collections::{BTreeSet, HashMap},
    ops::Range,
};

use crate::shapes::Pairs;

/// Whether a value could not be found by trying a list: long, or mixed through and through. A word
/// with its capital, a number or a year and a sign at its end are what lists are made of.
fn is_strong(value: &str) -> bool {
    let kind = |c: char| match c {
        _ if c.is_lowercase() => 0,
        _ if c.is_uppercase() => 1,
        _ if c.is_numeric() => 2,
        _ => 3,
    };
    let kinds: Vec<u8> = value.chars().map(kind).collect();
    let length = kinds.len();
    let distinct = value.chars().collect::<BTreeSet<_>>().len();
    let classes = kinds.iter().collect::<BTreeSet<_>>().len();
    // A capital and the small letters after it are one piece.
    let pieces = 1 + kinds
        .windows(2)
        .filter(|two| two[0] != two[1] && (two[0], two[1]) != (1, 0))
        .count();
    let long = length >= 24 && distinct >= 12;
    let mixed = (length >= 10 && classes >= 3 && pieces >= 6) || (length >= 16 && pieces >= 8);
    long || (distinct >= 8 && mixed)
}

/// Those values, ready to be found all at once: one pass over a text, however many there are.
#[derive(Default)]
pub(crate) struct KeptValues {
    /// In order, so that whether one begins so is found at once, at every piece of a stream.
    sorted: Vec<String>,
    /// The first two bytes of each.
    openings: Option<Box<Pairs>>,
    /// Which begin with these four bytes.
    by_start: HashMap<[u8; 4], Vec<usize>>,
    longest: usize,
}

impl KeptValues {
    pub(crate) fn new(values: Vec<String>) -> Self {
        let mut sorted: Vec<String> = values.into_iter().filter(|one| is_strong(one)).collect();
        sorted.sort_unstable();
        sorted.dedup();
        let mut by_start: HashMap<[u8; 4], Vec<usize>> = HashMap::new();
        for (place, value) in sorted.iter().enumerate() {
            if let Some(&start) = value.as_bytes().first_chunk::<4>() {
                by_start.entry(start).or_default().push(place);
            }
        }
        let longest = sorted.iter().map(String::len).max().unwrap_or_default();
        let starts = by_start.keys().map(|&[first, second, ..]| [first, second]);
        let openings = (!by_start.is_empty()).then(|| Box::new(Pairs::new(starts)));
        Self {
            sorted,
            openings,
            by_start,
            longest,
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.sorted.is_empty()
    }

    /// Where each of them stands in a text.
    pub(crate) fn find(&self, text: &str, found: &mut Vec<Range<usize>>) {
        let Some(openings) = &self.openings else {
            return;
        };
        let bytes = text.as_bytes();
        for (at, four) in bytes.windows(4).enumerate() {
            if !openings.has(four[0], four[1]) {
                continue;
            }
            let start = [four[0], four[1], four[2], four[3]];
            for &place in self.by_start.get(&start).into_iter().flatten() {
                let value = self.sorted[place].as_bytes();
                if bytes[at..].starts_with(value) {
                    found.push(at..at + value.len());
                }
            }
        }
    }

    /// Those written somewhere in a text.
    pub(crate) fn within<'a>(&'a self, text: &'a str) -> impl Iterator<Item = &'a str> {
        let mut found = Vec::new();
        self.find(text, &mut found);
        found.into_iter().map(|range| &text[range])
    }

    /// Where the end of a text that goes on may still turn out to be one of them: from one letter
    /// on, as what is cut right after it would otherwise be shown whole.
    pub(crate) fn may_begin(&self, text: &str) -> Option<usize> {
        if self.is_empty() {
            return None;
        }
        let places = text.char_indices().map(|(at, _)| at);
        places
            .filter(|&at| text.len() - at < self.longest)
            .find(|&at| {
                let rest = &text[at..];
                let from = self.sorted.partition_point(|value| value.as_str() < rest);
                // The first may be the very text, which the second goes on.
                let mut next = self.sorted[from..].iter().take(2);
                next.any(|value| value.len() > rest.len() && value.starts_with(rest))
            })
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Result, ensure};

    use super::*;

    /// Catches a password of a list taken for a strong one, which would tell who keeps it.
    #[test]
    fn only_what_no_list_holds_is_strong() -> Result<()> {
        for weak in [
            "12345678",
            "futebol10",
            "Futebol123",
            "Girassol#2026",
            "Senha-Forte-93",
            "1234567890123456",
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "password",
            "Qwerty@123456",
        ] {
            ensure!(!is_strong(weak), "{weak}");
        }
        for strong in [
            "k7Q!zp2Lm#9x",
            "tr0ub4dor&3x",
            "cavalo correto bateria grampo",
            "9f8a2c41d7b3e605a1c9f4d2",
            "Xk3_pQ9-vT2!mR7#wL4$",
        ] {
            ensure!(is_strong(strong), "{strong}");
        }
        Ok(())
    }
}
