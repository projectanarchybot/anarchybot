//! Takes secret values out of text on its way to a model, also when they come back encoded: with
//! percent or JSON escapes, any of them or only some, and in base64.

use std::fmt;

use base64::{Engine as _, engine::general_purpose};
use zeroize::Zeroizing;

use crate::text::clean;

/// What stands where a value was.
const HIDDEN: &str = "[secret]";
/// Shorter pieces of base64 are too common to tell anything.
const SHORTEST_PIECE: usize = 8;

/// Knows the values to take out. Wiped from memory when dropped.
pub struct Scrubber(Vec<Zeroizing<Vec<u8>>>);

impl fmt::Debug for Scrubber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Scrubber(..)")
    }
}

impl Scrubber {
    pub fn new<'a>(values: impl IntoIterator<Item = &'a str>) -> Self {
        let mut needles = Vec::new();
        for value in values {
            if value.is_empty() {
                continue;
            }
            needles.push(Zeroizing::new(value.as_bytes().to_vec()));
            // As it reads once cleaned, which is how answers are searched.
            let cleaned = clean(value);
            if cleaned != value && !cleaned.is_empty() {
                needles.push(Zeroizing::new(cleaned.as_bytes().to_vec()));
            }
            push_base64(&mut needles, value.as_bytes());
        }
        Self(needles)
    }

    #[must_use]
    pub fn scrub(&self, text: &str) -> String {
        let bytes = text.as_bytes();
        let mut spans: Vec<(usize, usize)> = Vec::new();
        for start in 0..bytes.len() {
            let end = self
                .0
                .iter()
                .filter_map(|needle| matched(bytes, start, needle))
                .max();
            let Some(end) = end else { continue };
            match spans.last_mut() {
                Some(last) if start <= last.1 => last.1 = last.1.max(end),
                _ => spans.push((start, end)),
            }
        }
        let mut scrubbed = String::with_capacity(text.len());
        let mut kept = 0;
        for (start, end) in spans {
            scrubbed.push_str(&text[kept..start]);
            scrubbed.push_str(HIDDEN);
            kept = end;
        }
        scrubbed.push_str(&text[kept..]);
        scrubbed
    }
}

/// The encoding of the value, whole, and the part of it that does not depend on what comes before
/// or after when it is encoded together with more, for each of the three ways they can line up.
fn push_base64(needles: &mut Vec<Zeroizing<Vec<u8>>>, value: &[u8]) {
    for engine in [
        general_purpose::STANDARD_NO_PAD,
        general_purpose::URL_SAFE_NO_PAD,
    ] {
        for before in 0..3 {
            let mut bytes = Zeroizing::new(vec![0; before]);
            bytes.extend_from_slice(value);
            let encoded = Zeroizing::new(engine.encode(&bytes));
            let start = (before * 8).div_ceil(6);
            let end = bytes.len() * 8 / 6;
            if end >= start + SHORTEST_PIECE {
                needles.push(Zeroizing::new(encoded.as_bytes()[start..end].to_vec()));
            }
        }
        let mut whole = engine.encode(value);
        if whole.len() >= SHORTEST_PIECE {
            whole.push_str(&"=".repeat((4 - whole.len() % 4) % 4));
            needles.push(Zeroizing::new(whole.into_bytes()));
        }
    }
}

/// Where the needle ends when the text from `start` says it, each byte as it is or escaped.
fn matched(text: &[u8], start: usize, needle: &[u8]) -> Option<usize> {
    let mut at = start;
    let mut left = needle;
    while let Some(&wanted) = left.first() {
        let here = *text.get(at)?;
        if let Some((decoded, length)) = escaped(&text[at..])
            && left.starts_with(decoded.as_bytes())
        {
            left = &left[decoded.as_bytes().len()..];
            at += length;
        } else if here == wanted || (here == b'+' && wanted == b' ') {
            left = &left[1..];
            at += 1;
        } else {
            return None;
        }
    }
    Some(at)
}

/// What an escape at the start of `text` stands for, and how long it is.
fn escaped(text: &[u8]) -> Option<(Decoded, usize)> {
    let byte = |value: u8| Decoded {
        bytes: [value, 0, 0, 0],
        length: 1,
    };
    match text {
        [b'%', high, low, ..] => Some((byte(hex(&[*high, *low])?.try_into().ok()?), 3)),
        [b'\\', b'u', a, b, c, d, ..] => {
            let c = char::from_u32(hex(&[*a, *b, *c, *d])?)?;
            let mut decoded = byte(0);
            decoded.length = c.encode_utf8(&mut decoded.bytes).len();
            Some((decoded, 6))
        }
        [b'\\', escape, ..] => {
            let meant = match escape {
                b'"' | b'\\' | b'/' => *escape,
                b'n' => b'\n',
                b'r' => b'\r',
                b't' => b'\t',
                _ => return None,
            };
            Some((byte(meant), 2))
        }
        _ => None,
    }
}

struct Decoded {
    bytes: [u8; 4],
    length: usize,
}

impl Decoded {
    fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.length]
    }
}

fn hex(digits: &[u8]) -> Option<u32> {
    digits.iter().try_fold(0, |value, &digit| {
        Some(value * 16 + char::from(digit).to_digit(16)?)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALUE: &str = "p@ss w/rd+\"9\\é=x";

    fn percent(text: &str, encode: impl Fn(usize, u8) -> bool) -> String {
        text.bytes()
            .enumerate()
            .map(|(at, byte)| {
                if byte.is_ascii_alphanumeric() || !encode(at, byte) && byte.is_ascii_graphic() {
                    char::from(byte).to_string()
                } else {
                    format!("%{byte:02X}")
                }
            })
            .collect()
    }

    fn assert_gone(scrubber: &Scrubber, text: &str) {
        let scrubbed = scrubber.scrub(text);
        assert!(scrubbed.contains(HIDDEN), "{text} -> {scrubbed}");
        assert!(!scrubbed.contains("p@ss"), "{text} -> {scrubbed}");
        assert!(!scrubbed.contains("w/rd"), "{text} -> {scrubbed}");
    }

    #[test]
    fn takes_a_value_out_however_it_is_escaped() {
        let scrubber = Scrubber::new([VALUE]);
        let json = serde_json::Value::from(VALUE).to_string();

        assert_gone(&scrubber, &format!("is {VALUE}."));
        assert_gone(&scrubber, &percent(VALUE, |_, _| true));
        assert_gone(&scrubber, &percent(VALUE, |_, _| true).to_lowercase());
        // Every other byte, and the space as a form sends it.
        assert_gone(&scrubber, &percent(VALUE, |at, _| at % 2 == 0));
        assert_gone(&scrubber, &VALUE.replace(' ', "+"));
        assert_gone(&scrubber, &json);
        assert_gone(&scrubber, &json.replace('/', "\\/").replace('é', "\\u00e9"));
    }

    #[test]
    fn takes_a_value_out_of_base64_wherever_it_falls() {
        let value = "sk-live-0123456789abcdef";
        let scrubber = Scrubber::new([value]);

        for before in ["", "a", "ab", "abc", "user:"] {
            for after in ["", "z", "zz", "zzz"] {
                let whole = format!("{before}{value}{after}");
                let encoded = general_purpose::STANDARD.encode(&whole);

                let scrubbed = scrubber.scrub(&encoded);

                assert!(scrubbed.contains(HIDDEN), "{before}|{after}: {scrubbed}");
                // Only what belongs to the neighbours may be left, and a character on each edge.
                let left = scrubbed.replace(HIDDEN, "");
                assert!(left.len() <= (before.len() + after.len()) * 2 + 6, "{left}");
            }
        }
    }

    #[test]
    fn overlapping_values_leave_nothing_of_either() {
        let scrubber = Scrubber::new(["abc123", "123xyz", "aaaa"]);

        assert_eq!(scrubber.scrub("<abc123xyz>"), "<[secret]>");
        assert_eq!(scrubber.scrub("aaaaaaa!"), "[secret]!");
        assert_eq!(scrubber.scrub("nada"), "nada");
    }
}
