//! Passwords and keys told by how they are made. The table is read by the screen too, which warns
//! before one is sent, so that both tell the same.

use std::{ops::Range, sync::LazyLock};

use serde::Deserialize;

#[derive(Deserialize)]
struct Shape {
    prefix: String,
    /// Characters after the prefix.
    least: usize,
    most: Option<usize>,
    chars: Chars,
    /// Words joined by dashes begin so too: a key has a digit among them.
    #[serde(default)]
    digit: bool,
    #[serde(default)]
    dots: usize,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Chars {
    Upper,
    Alnum,
    Word,
    Url,
    Dotted,
}

impl Chars {
    fn holds(self, byte: u8) -> bool {
        match self {
            Self::Upper => byte.is_ascii_uppercase() || byte.is_ascii_digit(),
            Self::Alnum => byte.is_ascii_alphanumeric(),
            Self::Word => byte.is_ascii_alphanumeric() || byte == b'_',
            Self::Url => byte.is_ascii_alphanumeric() || b"_-".contains(&byte),
            Self::Dotted => byte.is_ascii_alphanumeric() || b"_-.".contains(&byte),
        }
    }
}

static SHAPES: LazyLock<Vec<Shape>> =
    LazyLock::new(|| serde_json::from_str(include_str!("shapes.json")).unwrap_or_default());

/// The pairs of bytes that something looked for may begin with, a bit each: a long text is walked
/// byte by byte, and the table stays in the nearest cache.
pub(crate) struct Pairs([u64; 1 << 10]);

impl Pairs {
    pub(crate) fn new(pairs: impl IntoIterator<Item = [u8; 2]>) -> Self {
        let mut bits = [0; 1 << 10];
        for pair in pairs {
            let at = usize::from(u16::from_be_bytes(pair));
            bits[at >> 6] |= 1 << (at & 63);
        }
        Self(bits)
    }

    pub(crate) fn has(&self, first: u8, second: u8) -> bool {
        let at = usize::from(u16::from_be_bytes([first, second]));
        self.0[at >> 6] & (1 << (at & 63)) != 0
    }
}

/// The two characters something of the table, or the number of a bot, may begin with. All but a
/// few places of a long text are told apart by them alone.
static OPENINGS: LazyLock<Pairs> = LazyLock::new(|| {
    let shapes = SHAPES
        .iter()
        .filter_map(|shape| shape.prefix.as_bytes().first_chunk().copied());
    let numbers = (b'0'..=b'9').flat_map(|first| (b'0'..=b'9').map(move |next| [first, next]));
    Pairs::new(shapes.chain(numbers))
});

/// The key of a bot of Telegram: its number, a colon and these many characters.
const BOT_NUMBER: Range<usize> = 8..11;
const BOT_KEY: usize = 35;
const BEGIN: &str = "-----BEGIN ";
const PRIVATE: &str = "PRIVATE KEY-----";

fn run(bytes: &[u8], from: usize, holds: impl Fn(u8) -> bool) -> usize {
    bytes[from..]
        .iter()
        .position(|&byte| !holds(byte))
        .map_or(bytes.len(), |found| from + found)
}

fn starts_a_token(bytes: &[u8], at: usize) -> bool {
    at == 0 || !bytes[at - 1].is_ascii_alphanumeric()
}

/// Where the key that begins at `at` ends, when one does.
fn key_at(bytes: &[u8], at: usize) -> Option<usize> {
    let rest = &bytes[at..];
    if rest[0].is_ascii_digit() {
        let colon = run(bytes, at, |byte| byte.is_ascii_digit());
        if !BOT_NUMBER.contains(&(colon - at)) || bytes.get(colon) != Some(&b':') {
            return None;
        }
        let end = run(bytes, colon + 1, |byte| Chars::Url.holds(byte));
        return (end - colon - 1 == BOT_KEY).then_some(end);
    }
    SHAPES.iter().find_map(|shape| {
        if !rest.starts_with(shape.prefix.as_bytes()) {
            return None;
        }
        let from = at + shape.prefix.len();
        let mut end = run(bytes, from, |byte| shape.chars.holds(byte));
        // The full stop of the sentence is not of the key.
        while end > from && bytes[end - 1] == b'.' {
            end -= 1;
        }
        let tail = &bytes[from..end];
        let holds = tail.len() >= shape.least
            && shape.most.is_none_or(|most| tail.len() <= most)
            && (!shape.digit || tail.iter().any(u8::is_ascii_digit))
            && tail.iter().filter(|&&byte| byte == b'.').count() >= shape.dots;
        holds.then_some(end)
    })
}

/// A private key written whole, or from its first line on while its last is not there.
fn private_keys(text: &str, found: &mut Vec<Range<usize>>) {
    let mut from = 0;
    while let Some(at) = text[from..].find(BEGIN).map(|at| from + at) {
        let line = text[at..].find('\n').map_or(text.len(), |end| at + end);
        from = at + BEGIN.len();
        if !text[at..line].contains(PRIVATE) {
            continue;
        }
        let end = text[line..]
            .find(PRIVATE)
            .map_or(text.len(), |end| line + end + PRIVATE.len());
        found.push(at..end);
        from = end;
    }
}

/// The password written inside an address, as in `scheme://name:password@host`.
fn in_addresses(text: &str, found: &mut Vec<Range<usize>>) {
    for (at, mark) in text.match_indices("://") {
        let from = at + mark.len();
        let authority = text[from..]
            .find(|c: char| c.is_whitespace() || "/?#\"'<>".contains(c))
            .map_or(&text[from..], |end| &text[from..from + end]);
        let Some((who, _)) = authority.rsplit_once('@') else {
            continue;
        };
        if let Some((name, password)) = who.split_once(':')
            && !password.is_empty()
        {
            let start = from + name.len() + 1;
            found.push(start..start + password.len());
        }
    }
}

/// Where a password or a key stands in a text.
pub(crate) fn find(text: &str) -> Vec<Range<usize>> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let openings = &*OPENINGS;
    let mut past = 0;
    for (at, two) in bytes.windows(2).enumerate() {
        if openings.has(two[0], two[1])
            && at >= past
            && starts_a_token(bytes, at)
            && let Some(end) = key_at(bytes, at)
        {
            found.push(at..end);
            past = end;
        }
    }
    // Told by one byte first: a search is set up anew at every piece of a stream.
    if bytes.contains(&b'-') && text.contains(BEGIN) {
        private_keys(text, &mut found);
    }
    if bytes.contains(&b':') && text.contains("://") {
        in_addresses(text, &mut found);
    }
    found
}

/// Of a text that goes on arriving, where what may still turn out to be a key begins. `inside`
/// says its first character goes on a word already shown.
pub(crate) fn may_begin(text: &str, inside: bool) -> Option<usize> {
    let bytes = text.as_bytes();
    // A private key waits for its last line, over as many as it takes.
    if bytes.contains(&b'-')
        && let Some(at) = text.rfind(BEGIN)
    {
        let ended = text[at + BEGIN.len()..].matches("-----").count() >= 3;
        if !ended
            && !text[at..]
                .lines()
                .next()
                .is_some_and(|line| line.contains("PUBLIC"))
        {
            return Some(at);
        }
    }
    let last = text
        .char_indices()
        .rev()
        .find(|(_, c)| c.is_whitespace())
        .map_or(0, |(at, c)| at + c.len_utf8());
    // An address may carry a password before its host, which ends at the first slash.
    if bytes[last..].contains(&b':')
        && let Some(at) = text[last..].find("://").map(|at| last + at)
        && !text[at + 3..].contains('/')
    {
        return Some(at + 3);
    }
    let openings = &*OPENINGS;
    (last..bytes.len())
        // The last character is asked of the table whole: one is no pair.
        .filter(|&at| {
            bytes
                .get(at + 1)
                .is_none_or(|&next| openings.has(bytes[at], next))
        })
        .filter(|&at| starts_a_token(bytes, at) && !(at == 0 && inside))
        .find(|&at| {
            let rest = &bytes[at..];
            if rest[0].is_ascii_digit() {
                let colon = run(bytes, at, |byte| byte.is_ascii_digit());
                return colon - at < BOT_NUMBER.end
                    && (colon == bytes.len()
                        || bytes[colon] == b':'
                            && run(bytes, colon + 1, |byte| Chars::Url.holds(byte))
                                == bytes.len());
            }
            SHAPES.iter().any(|shape| {
                let prefix = shape.prefix.as_bytes();
                match rest.strip_prefix(prefix) {
                    Some(tail) => tail.iter().all(|&byte| shape.chars.holds(byte)),
                    None => prefix.starts_with(rest),
                }
            })
        })
}

#[cfg(test)]
mod tests {
    use anyhow::{Result, ensure};

    use super::*;

    #[derive(Deserialize)]
    struct Case {
        before: String,
        key: Vec<String>,
        after: String,
    }

    /// Catches a key shown, and words taken for one.
    #[test]
    fn keys_are_told_from_words_that_begin_alike() -> Result<()> {
        let cases: Vec<Case> = serde_json::from_str(include_str!("shapes_cases.json"))?;
        ensure!(!SHAPES.is_empty());
        for case in cases {
            let key = case.key.concat();
            let text = format!("{}{key}{}", case.before, case.after);
            let found: Vec<&str> = find(&text).into_iter().map(|range| &text[range]).collect();
            let expected: Vec<&str> = [key.as_str()]
                .into_iter()
                .filter(|k| !k.is_empty())
                .collect();
            ensure!(found == expected, "{text}: {found:?}");
        }
        Ok(())
    }
}
