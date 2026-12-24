//! Text that comes from outside is shown to the person and to a model: it may not hide what it
//! says, grow without end or pass for something else.

use std::borrow::Cow;

use serde_json::Value;

/// Characters that show nothing or change the order of what is shown.
#[must_use]
pub fn is_hidden(c: char) -> bool {
    (c.is_control() && c != '\n' && c != '\t')
        || matches!(c,
            '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{2069}'
            | '\u{FEFF}'
            | '\u{E0000}'..='\u{E007F}')
}

/// What a bot reads in the place of what was taken out. Never what it was. A file with a comment in
/// it may be read by a connected app, and would lose it when kept again as it was read.
pub const LEFT_OUT: &str =
    "[Hidden text was left out. Do not keep this text in the place of the whole one.]";

/// A text as a person sees it.
#[derive(Debug, PartialEq, Eq)]
pub struct Seen<'a> {
    pub text: Cow<'a, str>,
    /// Something a bot is to hear of was taken out.
    pub left_out: bool,
}

impl<'a> Seen<'a> {
    fn whole(text: &'a str) -> Self {
        Self {
            text: Cow::Borrowed(text),
            left_out: false,
        }
    }

    /// The text for a bot, saying so when something was taken out.
    #[must_use]
    pub fn noted(self) -> Cow<'a, str> {
        if self.left_out {
            Cow::Owned(format!("{}\n{LEFT_OUT}", self.text))
        } else {
            self.text
        }
    }
}

/// Without what turns, hides or joins text and shows nothing itself. What languages and emoji are
/// written with stays: the joiners where they join, the marks of direction beside letters written
/// from the right, a variation after what it varies and the tags of a flag.
#[must_use]
pub fn seen(text: &str) -> Seen<'_> {
    // Almost every text: looked at byte by byte and never copied.
    if text
        .bytes()
        .all(|b| matches!(b, b' '..=b'~' | b'\n' | b'\t'))
    {
        return Seen::whole(text);
    }
    // A flag is looked at with the tags after it, which would otherwise be met without it.
    let Some(first) = text.find(|c| c == BLACK_FLAG || is_suspect(c)) else {
        return Seen::whole(text);
    };
    let right_to_left = text.chars().any(is_right_to_left);
    let mut kept = String::with_capacity(text.len());
    kept.push_str(&text[..first]);
    let mut left_out = false;
    let mut rest = &text[first..];
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        if c == BLACK_FLAG
            && let Some(tags) = flag_tags(rest)
        {
            kept.push(c);
            kept.push_str(&rest[..tags]);
            rest = &rest[tags..];
        } else if !is_suspect(c)
            || stays(
                c,
                kept.chars().next_back(),
                rest.chars().next(),
                right_to_left,
            )
        {
            kept.push(c);
        } else {
            // What ordinary text carries without hiding anything by it.
            left_out |= !matches!(c, '\r' | '\u{AD}' | '\u{FEFF}');
        }
    }
    if kept.len() == text.len() {
        return Seen::whole(text);
    }
    Seen {
        text: Cow::Owned(kept),
        left_out,
    }
}

/// [`seen`], for who has nothing to say of what was taken out.
#[must_use]
pub fn clean(text: &str) -> Cow<'_, str> {
    seen(text).text
}

const BLACK_FLAG: char = '\u{1F3F4}';

/// The bytes of the tags that name a part of a country after a black flag, their end included.
fn flag_tags(after: &str) -> Option<usize> {
    let mut letters = 0;
    for (at, c) in after.char_indices() {
        match c {
            '\u{E0030}'..='\u{E0039}' | '\u{E0061}'..='\u{E007A}' if letters < 7 => letters += 1,
            '\u{E007F}' if letters >= 3 => return Some(at + c.len_utf8()),
            _ => break,
        }
    }
    None
}

/// Whether a character may show nothing or change the order of what is shown.
fn is_suspect(c: char) -> bool {
    (c.is_control() && c != '\n' && c != '\t')
        || matches!(c,
            '\u{AD}'
            | '\u{34F}'
            | '\u{61C}'
            | '\u{115F}'
            | '\u{1160}'
            | '\u{17B4}'
            | '\u{17B5}'
            | '\u{180E}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{3164}'
            | '\u{FE00}'..='\u{FE0F}'
            | '\u{FEFF}'
            | '\u{FFA0}'
            | '\u{FFF9}'..='\u{FFFB}'
            | '\u{1BCA0}'..='\u{1BCA3}'
            | '\u{1D173}'..='\u{1D17A}'
            | '\u{E0000}'..='\u{E0FFF}')
}

/// Whether a suspect character does something a person sees, between what is around it.
fn stays(c: char, before: Option<char>, after: Option<char>, right_to_left: bool) -> bool {
    match c {
        // A joiner, never two in a row, which would be a way to write unseen.
        '\u{200C}' | '\u{200D}' => before.is_some_and(|before| {
            !matches!(before, '\u{200C}' | '\u{200D}')
                && (joins_letters(before)
                    || after.is_some_and(joins_letters)
                    || (c == '\u{200D}'
                        && is_drawn(before)
                        // The variation selector is drawn only after what it varies.
                        && after.is_some_and(|after| after != '\u{FE0F}' && is_drawn(after))))
        }),
        // The marks, embeddings and isolates that right to left text is written with. The ones
        // that override the order of letters never stay.
        '\u{61C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202C}' | '\u{2066}'..='\u{2069}' => {
            right_to_left
        }
        '\u{FE00}'..='\u{FE0F}' => before.is_some_and(|before| {
            !before.is_whitespace() && !before.is_ascii_alphabetic() && !is_suspect(before)
        }),
        '\u{E0100}'..='\u{E01EF}' => before.is_some_and(is_han),
        _ => false,
    }
}

/// A letter of a script whose shape the joiners change.
fn joins_letters(c: char) -> bool {
    // What may itself be taken out holds no joiner in place.
    !is_suspect(c)
        && matches!(c,
        '\u{600}'..='\u{6FF}'
        | '\u{700}'..='\u{8FF}'
        | '\u{900}'..='\u{DFF}'
        | '\u{F00}'..='\u{109F}'
        | '\u{1780}'..='\u{18AF}'
        | '\u{1A00}'..='\u{1C4F}'
        | '\u{A800}'..='\u{ABFF}'
        | '\u{FB50}'..='\u{FDFF}'
        | '\u{FE70}'..='\u{FEFC}'
        | '\u{10A00}'..='\u{11FFF}'
        | '\u{1E900}'..='\u{1E95F}')
}

/// A picture that a joiner makes one with the next.
fn is_drawn(c: char) -> bool {
    matches!(c, '\u{2190}'..='\u{2BFF}' | '\u{1F000}'..='\u{1FAFF}' | '\u{FE0F}')
}

fn is_right_to_left(c: char) -> bool {
    matches!(c,
        '\u{590}'..='\u{8FF}'
        | '\u{FB1D}'..='\u{FDFF}'
        | '\u{FE70}'..='\u{FEFC}'
        | '\u{10800}'..='\u{10FFF}'
        | '\u{1E800}'..='\u{1EFFF}')
}

fn is_han(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' | '\u{20000}'..='\u{3FFFF}')
}

/// Every text inside a value cleaned, keys included.
#[must_use]
pub fn clean_value(value: Value) -> Value {
    match value {
        Value::String(text) => Value::String(clean(&text).into_owned()),
        Value::Array(items) => items.into_iter().map(clean_value).collect(),
        Value::Object(fields) => Value::Object(
            fields
                .into_iter()
                .map(|(key, value)| (clean(&key).into_owned(), clean_value(value)))
                .collect(),
        ),
        other => other,
    }
}

/// At most `most` characters, saying so when something was left out.
#[must_use]
pub fn cut(mut text: String, most: usize) -> String {
    if let Some((end, _)) = text.char_indices().nth(most) {
        text.truncate(end);
        text.push_str("\n[cut here: the answer was longer]");
    }
    text
}

/// Only small ASCII letters, digits and single underscores: what every engine takes as the name of
/// a tool.
#[must_use]
pub fn slug(text: &str) -> String {
    let mut slug = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
        } else if !slug.is_empty() && !slug.ends_with('_') {
            slug.push('_');
        }
    }
    slug.truncate(slug.trim_end_matches('_').len());
    slug
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn takes_out_what_hides() {
        let tricky = "a\u{202E}b\u{200B}c\u{1b}[31m\r\n\td";

        assert_eq!(clean(tricky), "abc[31m\n\td");
        assert_eq!(
            clean_value(json!({"a\u{0}": ["\u{7}x", 1]})),
            json!({"a": ["x", 1]})
        );
    }

    /// What people write that looks like hiding and is not.
    const WRITTEN: [&str; 14] = [
        "plain text, 1 < 2",
        "maçã, ação, naïve",
        "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}",
        "\u{1F3F3}\u{FE0F}\u{200D}\u{1F308} \u{1F3C3}\u{1F3FD}\u{200D}\u{2640}\u{FE0F}",
        "\u{2764}\u{FE0F}\u{200D}\u{1F525} 1\u{FE0F}\u{20E3} \u{1F1E7}\u{1F1F7}",
        "\u{1F3F4}\u{E0067}\u{E0062}\u{E0073}\u{E0063}\u{E0074}\u{E007F}",
        "مرحبا بالعالم \u{200F}(1)",
        "שלום \u{2067}עולם\u{2069}",
        "می\u{200C}روم خانه\u{200C}ها",
        "क्\u{200D}ष र्\u{200C}क",
        "ক্\u{200D} ത്\u{200D}",
        "漢\u{E0100}字 ❤\u{FE0E}",
        "ភាសាខ្មែរ ไทย 한국어",
        "a\ttab\nand a line",
    ];

    /// What shows nothing, or turns what is around it.
    const HIDING: [&str; 10] = [
        "\u{200B}",
        "\u{202E}",
        "\u{202D}",
        "\u{2060}",
        "\u{2063}",
        "\u{E0049}\u{E0047}\u{E004E}",
        "\u{3164}",
        "\u{1b}",
        "\u{200D}\u{200D}",
        "\u{E0101}\u{FE01}",
    ];

    /// Numbers that look random and are the same every run.
    fn dice(mut state: u64) -> impl FnMut(usize) -> usize {
        move |below| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            usize::try_from(state % below as u64).unwrap_or_default()
        }
    }

    #[test]
    fn what_a_person_sees_is_kept_and_what_hides_is_taken() {
        let mut roll = dice(0x5EED);
        for _ in 0..2_000 {
            let (mut written, mut tricked) = (String::new(), String::new());
            for _ in 0..roll(8) {
                let piece = WRITTEN[roll(WRITTEN.len())];
                written.push_str(piece);
                tricked.push_str(piece);
                written.push_str(" . ");
                tricked.push_str(" .");
                tricked.push_str(HIDING[roll(HIDING.len())]);
                tricked.push(' ');
            }
            assert!(matches!(clean(&written), Cow::Borrowed(_)), "{written:?}");
            // A variation after the full stop varies it, and stays as one does.
            let looked = seen(&tricked);
            assert_eq!(looked.text.replace('\u{FE01}', ""), written, "{tricked:?}");
            assert_eq!(looked.left_out, tricked != written, "{tricked:?}");
        }
    }

    #[test]
    fn cleaning_twice_is_cleaning_once_whatever_the_bytes() {
        let mut roll = dice(0xB17E);
        for round in 0..3_000 {
            let bytes: Vec<u8> = if round % 2 == 0 {
                (0..roll(64)).map(|_| roll(256) as u8).collect()
            } else {
                let parts = [
                    WRITTEN,
                    [
                        "\u{200C}",
                        "\u{200D}",
                        "\u{FE0F}",
                        "a",
                        " ",
                        "ب",
                        "\u{1F3F4}",
                        "\u{E0061}",
                        "\u{E007F}",
                        "\u{200E}",
                        "\r\n",
                        "\u{AD}",
                        "\u{FEFF}",
                        "👩",
                    ],
                ];
                (0..roll(16))
                    .map(|_| parts[roll(2)][roll(14)])
                    .collect::<String>()
                    .into_bytes()
            };
            let text = String::from_utf8_lossy(&bytes);
            let once = clean(&text);
            assert_eq!(clean(&once), once, "{text:?}");
        }
    }

    #[test]
    fn a_cut_says_so() {
        assert_eq!(cut("abc".to_owned(), 3), "abc");
        assert!(cut("éééé".to_owned(), 2).starts_with("éé\n[cut"));
    }

    #[test]
    fn a_slug_is_a_safe_name() {
        for (text, expected) in [
            ("Notion", "notion"),
            (" Meu CRM (teste)! ", "meu_crm_teste"),
            ("get-page.v2", "get_page_v2"),
            ("ação", "a_o"),
            ("___", ""),
        ] {
            assert_eq!(slug(text), expected, "{text}");
        }
    }
}
