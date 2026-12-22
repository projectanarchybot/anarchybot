//! The page as an agent reads it: its accessible tree with a short mark for what can be acted on,
//! cut to a fixed size, without the value of any field the person types in.

use std::{
    collections::{HashMap, HashSet},
    fmt::Write,
};

use serde_json::Value;

/// Characters of one part of a page.
pub(crate) const PART: usize = 12_000;
const LONGEST_TEXT: usize = 300;
const MARKED: &[&str] = &[
    "button",
    "link",
    "textbox",
    "searchbox",
    "combobox",
    "checkbox",
    "radio",
    "switch",
    "slider",
    "spinbutton",
    "menuitem",
    "menuitemcheckbox",
    "menuitemradio",
    "option",
    "tab",
    "treeitem",
    "listbox",
];
/// Said nothing of by themselves.
const PLAIN: &[&str] = &[
    "generic",
    "none",
    "LineBreak",
    "InlineTextBox",
    "RootWebArea",
];
const HIDDEN: &str = "(the person types this; it is not shown)";

/// The trees of the frames of a page, the main one first.
pub(crate) fn outline(trees: &[Value], secrets: &HashSet<i64>) -> String {
    let mut text = String::new();
    for tree in trees {
        let Some(nodes) = tree["nodes"].as_array() else {
            continue;
        };
        let by_id: HashMap<_, _> = nodes
            .iter()
            .filter_map(|node| Some((node["nodeId"].as_str()?, node)))
            .collect();
        // Node, how deep it is shown, and what was already said of what holds it.
        let mut waiting: Vec<(&Value, usize, &str)> = nodes
            .first()
            .map(|root| (root, 0, ""))
            .into_iter()
            .collect();
        while let Some((node, depth, said)) = waiting.pop() {
            let shown = line(node, secrets, said);
            let (depth, said) = match &shown {
                Some(line) => {
                    // Writing to a string never fails.
                    let _ = writeln!(text, "{:depth$}{}", "", line.text, depth = depth.min(12));
                    if line.hides {
                        continue;
                    }
                    (depth + 1, line.name)
                }
                None => (depth, said),
            };
            let children = node["childIds"].as_array().into_iter().flatten();
            let mut children: Vec<_> = children
                .filter_map(|id| by_id.get(id.as_str()?))
                .map(|child| (*child, depth, said))
                .collect();
            children.reverse();
            waiting.extend(children);
        }
    }
    without_card_numbers(&text)
}

/// The part asked for, from 1, saying whether there is more.
pub(crate) fn part(outline: &str, number: usize) -> String {
    let mut parts = Vec::new();
    let mut current = String::new();
    for line in outline.lines() {
        if !current.is_empty() && current.len() + line.len() > PART {
            parts.push(std::mem::take(&mut current));
        }
        current.push_str(line);
        current.push('\n');
    }
    parts.push(current);
    let number = number.clamp(1, parts.len());
    let mut text = parts.swap_remove(number - 1);
    let total = parts.len() + 1;
    if number < total {
        // Writing to a string never fails.
        let _ = writeln!(text, "[cut here: part {number} of {total}]");
    }
    text
}

struct Line<'a> {
    text: String,
    name: &'a str,
    /// What is inside it is not shown.
    hides: bool,
}

fn line<'a>(node: &'a Value, secrets: &HashSet<i64>, said: &str) -> Option<Line<'a>> {
    if node["ignored"] == true {
        return None;
    }
    let role = node["role"]["value"].as_str().unwrap_or_default();
    let name = node["name"]["value"].as_str().unwrap_or_default().trim();
    let backend = node["backendDOMNodeId"].as_i64();
    let secret = backend.is_some_and(|backend| secrets.contains(&backend));
    let focusable = property(node, "focusable") == Some(&Value::Bool(true));
    let marked = MARKED.contains(&role) || (focusable && role != "RootWebArea");
    if !secret && !marked && (PLAIN.contains(&role) && name.is_empty()) {
        return None;
    }
    if role == "InlineTextBox" || role == "RootWebArea" || (role == "StaticText" && name == said) {
        return None;
    }
    if !secret && !marked && name.is_empty() && role != "image" {
        return None;
    }
    let mut text = if role == "StaticText" {
        short(name)
    } else {
        format!("- {role} \"{}\"", short(name))
    };
    if let Some(backend) = backend
        && (marked || secret)
    {
        // Writing to a string never fails.
        let _ = write!(text, " [e{backend}]");
    }
    if secret {
        text.push(' ');
        text.push_str(HIDDEN);
    } else {
        if let Some(value) = node["value"]["value"].as_str()
            && !value.is_empty()
        {
            let _ = write!(text, " value \"{}\"", short(value));
        }
        for state in ["checked", "selected", "expanded", "disabled", "required"] {
            match property(node, state) {
                Some(Value::Bool(true)) => {
                    let _ = write!(text, " ({state})");
                }
                Some(Value::String(value)) if value == "true" || value == "mixed" => {
                    let _ = write!(text, " ({state})");
                }
                _ => {}
            }
        }
        if let Some(Value::Number(level)) = property(node, "level") {
            let _ = write!(text, " (level {level})");
        }
    }
    Some(Line {
        text,
        name,
        hides: secret,
    })
}

fn property<'a>(node: &'a Value, name: &str) -> Option<&'a Value> {
    let properties = node["properties"].as_array()?;
    let found = properties
        .iter()
        .find(|property| property["name"] == name)?;
    Some(&found["value"]["value"])
}

fn short(text: &str) -> String {
    let mut short = String::new();
    for word in text.split_whitespace() {
        if short.len() >= LONGEST_TEXT {
            short.push('…');
            break;
        }
        if !short.is_empty() {
            short.push(' ');
        }
        short.push_str(word);
    }
    short
}

/// Takes out what reads as the number of a card, wherever it is written.
fn without_card_numbers(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut kept = String::with_capacity(text.len());
    let mut copied = 0;
    let mut at = 0;
    while at < bytes.len() {
        if !bytes[at].is_ascii_digit() {
            at += 1;
            continue;
        }
        let start = at;
        let mut end = at;
        while at < bytes.len()
            && (bytes[at].is_ascii_digit()
                || (matches!(bytes[at], b' ' | b'-')
                    && bytes.get(at + 1).is_some_and(u8::is_ascii_digit)))
        {
            at += 1;
            end = at;
        }
        let digits: Vec<_> = bytes[start..end]
            .iter()
            .filter(|byte| byte.is_ascii_digit())
            .map(|byte| u32::from(byte - b'0'))
            .collect();
        if (13..=19).contains(&digits.len()) && is_card(&digits) {
            kept.push_str(&text[copied..start]);
            kept.push_str("••••");
            copied = end;
        }
    }
    kept.push_str(&text[copied..]);
    kept
}

/// The sum every number of a card passes.
fn is_card(digits: &[u32]) -> bool {
    let sum: u32 = digits
        .iter()
        .rev()
        .enumerate()
        .map(|(place, &digit)| {
            if place % 2 == 1 {
                (digit * 2 / 10) + (digit * 2 % 10)
            } else {
                digit
            }
        })
        .sum();
    sum.is_multiple_of(10)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn marks_what_can_be_acted_on_and_hides_what_the_person_types() {
        let node = |id: &str, backend: i64, role: &str, name: &str, children: &[&str]| {
            json!({
                "nodeId": id, "backendDOMNodeId": backend, "childIds": children,
                "role": {"value": role}, "name": {"value": name},
            })
        };
        let mut password = node("4", 4, "textbox", "Senha", &["5"]);
        password["value"] = json!({"value": "••••"});
        let tree = json!({"nodes": [
            node("1", 1, "RootWebArea", "Loja", &["2", "4"]),
            node("2", 2, "button", "Entrar", &["3"]),
            node("3", 3, "StaticText", "Entrar", &[]),
            password,
            node("5", 5, "StaticText", "hunter2", &[]),
        ]});

        let text = outline(&[tree], &HashSet::from([4]));

        assert_eq!(
            text,
            format!("- button \"Entrar\" [e2]\n- textbox \"Senha\" [e4] {HIDDEN}\n")
        );
    }

    #[test]
    fn a_long_page_comes_in_parts() {
        let line = "x".repeat(PART / 2);
        let outline = format!("{line}\n{line}\n{line}\n");

        let first = part(&outline, 1);
        assert!(first.ends_with("[cut here: part 1 of 3]\n"), "{first}");
        assert_eq!(part(&outline, 9), format!("{line}\n"));
        assert_eq!(part("short\n", 1), "short\n");
    }

    #[test]
    fn a_card_number_is_never_read() {
        let text = "card 4242 4242 4242 4242, order 1234567890123, 4000-0000-0000-0002!";

        assert_eq!(
            without_card_numbers(text),
            "card ••••, order 1234567890123, ••••!"
        );
    }
}
