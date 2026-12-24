//! What a connected app says of a tool costing something, in its own words: never in the words of
//! a bot.

use serde_json::Value;

use crate::text::{clean, cut};

/// What of what it says is shown to the person.
const LONGEST_COST: usize = 80;
/// Said before "credits" by one that charges and names no number.
const CHARGES: [&str; 6] = ["costs", "uses", "consumes", "spends", "charges", "consome"];

/// What using a tool costs, as its app tells it: `None` when it says nothing of costing, and
/// empty when it says it costs and not how much.
pub(crate) fn told(meta: &Value, description: &str) -> Option<String> {
    let named = ["cost", "credits"].iter().find_map(|key| match &meta[key] {
        Value::Number(number) => Some(number.to_string()),
        Value::String(words) => Some(cut(clean(words).into_owned(), LONGEST_COST)),
        _ => None,
    });
    named.or_else(|| described(description))
}

fn described(description: &str) -> Option<String> {
    let words: Vec<&str> = description.split_whitespace().collect();
    let bare = |word: &str| {
        word.trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase()
    };
    for (at, word) in words.iter().enumerate() {
        if !matches!(
            bare(word).as_str(),
            "credit" | "credits" | "crédito" | "créditos"
        ) {
            continue;
        }
        let Some(before) = at.checked_sub(1).map(|at| bare(words[at])) else {
            continue;
        };
        if before.starts_with(|c: char| c.is_ascii_digit()) {
            return Some(format!("{before} {}", bare(word)));
        }
        if CHARGES.contains(&before.as_str()) {
            return Some(String::new());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_cost_is_what_the_app_says_and_nothing_is_guessed() {
        let none = Value::Null;
        for (description, cost) in [
            ("Makes a picture. 5 credits each.", Some("5 credits")),
            ("Gera um vídeo (20 créditos).", Some("20 créditos")),
            ("This uses credits of your plan.", Some("")),
            ("Shows the credits you have left.", None),
            ("Credits of a film.", None),
        ] {
            assert_eq!(told(&none, description).as_deref(), cost, "{description}");
        }
        assert_eq!(told(&json!({"credits": 3}), "").as_deref(), Some("3"));
        assert_eq!(
            told(&json!({"cost": "R$ 0,50"}), "5 credits").as_deref(),
            Some("R$ 0,50")
        );
    }
}
