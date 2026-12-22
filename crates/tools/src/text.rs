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

/// Without the characters of [`is_hidden`].
#[must_use]
pub fn clean(text: &str) -> Cow<'_, str> {
    if text.contains(is_hidden) {
        Cow::Owned(text.chars().filter(|c| !is_hidden(*c)).collect())
    } else {
        Cow::Borrowed(text)
    }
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
