//! The page as an agent reads it: its accessible tree with a short mark for what can be acted on,
//! cut to a fixed size, without the value of any field the person types in.

use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    fmt::Write,
};

use anarchy_tools::text::LEFT_OUT;
use serde_json::Value;

use crate::hush::Known;

/// Characters of one part of a page.
pub(crate) const PART: usize = 12_000;
const LONGEST_TEXT: usize = 300;
pub(crate) const MARKED: &[&str] = &[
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
const IN_PIECES: &str = "(The page shows a kept value letter by letter, so it is not read.)\n";

/// The nodes of a tree, from first to last.
fn nodes(tree: &Value) -> &[Value] {
    tree["nodes"].as_array().map_or(&[], Vec::as_slice)
}

fn by_id(nodes: &[Value]) -> HashMap<&str, &Value> {
    nodes
        .iter()
        .filter_map(|node| Some((node["nodeId"].as_str()?, node)))
        .collect()
}

/// The children of a node, the last first, as a stack takes them.
fn children<'a>(
    node: &'a Value,
    by_id: &HashMap<&str, &'a Value>,
) -> impl Iterator<Item = &'a Value> {
    let ids = node["childIds"].as_array().into_iter().flatten().rev();
    ids.filter_map(|id| by_id.get(id.as_str()?).copied())
}

/// Whether the loose texts of the page, put together, still say what was taken out of each.
fn in_pieces(trees: &[Value], known: &Known) -> bool {
    let texts = trees
        .iter()
        .flat_map(nodes)
        .filter(|node| node["role"]["value"] == "StaticText")
        .filter_map(|node| node["name"]["value"].as_str());
    let pieces: String = texts.map(|text| known.scrub(text)).collect();
    known.is_in_pieces(&pieces)
}

/// The nodes that say a value, fields of the person aside, which are hidden as they are. What is
/// inside one of them goes with it. `None` when one cannot be pointed at.
pub(crate) fn holders(trees: &[Value], secrets: &HashSet<i64>, known: &Known) -> Option<Vec<i64>> {
    if in_pieces(trees, known) {
        return None;
    }
    let mut found = Vec::new();
    for tree in trees {
        let nodes = nodes(tree);
        let by_id = by_id(nodes);
        let mut waiting: Vec<&Value> = nodes.first().into_iter().collect();
        while let Some(node) = waiting.pop() {
            let backend = node["backendDOMNodeId"].as_i64();
            if backend.is_some_and(|backend| secrets.contains(&backend)) {
                continue;
            }
            let says = ["name", "value"].into_iter().any(|part| {
                let text = node[part]["value"].as_str();
                text.is_some_and(|text| known.is_in(text))
            });
            // The page as a whole is named by its title, which is not drawn in it.
            if says && node["role"]["value"] != "RootWebArea" {
                found.push(backend?);
                continue;
            }
            waiting.extend(children(node, &by_id));
        }
    }
    Some(found)
}

/// For each node, the texts inside it that nobody sees, which its name may hold too.
fn unseen_words<'a>(nodes: &'a [Value], unseen: &HashSet<i64>) -> HashMap<&'a str, Vec<&'a str>> {
    let mut found: HashMap<&str, Vec<&str>> = HashMap::new();
    if unseen.is_empty() {
        return found;
    }
    let parents: HashMap<&str, &str> = nodes
        .iter()
        .filter_map(|node| Some((node, node["nodeId"].as_str()?)))
        .flat_map(|(node, id)| {
            let children = node["childIds"].as_array().into_iter().flatten();
            children.filter_map(move |child| Some((child.as_str()?, id)))
        })
        .collect();
    for node in nodes {
        let backend = node["backendDOMNodeId"].as_i64();
        let said = node["name"]["value"].as_str().unwrap_or_default().trim();
        if node["role"]["value"] != "StaticText"
            || said.is_empty()
            || !backend.is_some_and(|backend| unseen.contains(&backend))
        {
            continue;
        }
        let mut at = node["nodeId"].as_str();
        while let Some(id) = at {
            found.entry(id).or_default().push(said);
            at = parents.get(id).copied();
        }
    }
    found
}

/// The trees of the frames of a page, the main one first. `unseen` are the nodes nobody sees.
pub(crate) fn outline(
    trees: &[Value],
    secrets: &HashSet<i64>,
    unseen: &HashSet<i64>,
    known: &Known,
) -> String {
    if !known.is_empty() && in_pieces(trees, known) {
        return IN_PIECES.to_owned();
    }
    let mut text = String::new();
    let mut left_out = false;
    for tree in trees {
        let nodes = nodes(tree);
        let by_id = by_id(nodes);
        let words = unseen_words(nodes, unseen);
        left_out |= !words.is_empty();
        // Node, how deep it is shown, and what was already said of what holds it.
        let mut waiting: Vec<(&Value, usize, Cow<'_, str>)> = nodes
            .first()
            .map(|root| (root, 0, Cow::Borrowed("")))
            .into_iter()
            .collect();
        while let Some((node, depth, said)) = waiting.pop() {
            let id = node["nodeId"].as_str().unwrap_or_default();
            let hidden = Unseen {
                itself: node["backendDOMNodeId"]
                    .as_i64()
                    .is_some_and(|backend| unseen.contains(&backend)),
                words: words.get(id).map_or(&[], Vec::as_slice),
            };
            let shown = line(node, secrets, &hidden, known, &said);
            let (depth, said) = match shown {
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
            waiting.extend(children(node, &by_id).map(|child| (child, depth, said.clone())));
        }
    }
    if left_out {
        // Writing to a string never fails.
        let _ = writeln!(text, "{LEFT_OUT}");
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

/// What of a node nobody sees.
struct Unseen<'a> {
    itself: bool,
    /// The texts inside it, or it.
    words: &'a [&'a str],
}

/// The longest name of something to press that is kept though all of it is unseen: what a button
/// of only a picture is called.
const LONGEST_UNSEEN_NAME: usize = 40;

struct Line<'a> {
    text: String,
    name: Cow<'a, str>,
    /// What is inside it is not shown.
    hides: bool,
}

fn line<'a>(
    node: &'a Value,
    secrets: &HashSet<i64>,
    unseen: &Unseen<'_>,
    known: &Known,
    said: &str,
) -> Option<Line<'a>> {
    if node["ignored"] == true {
        return None;
    }
    let role = node["role"]["value"].as_str().unwrap_or_default();
    let mut name = Cow::Borrowed(node["name"]["value"].as_str().unwrap_or_default().trim());
    let backend = node["backendDOMNodeId"].as_i64();
    let secret = backend.is_some_and(|backend| secrets.contains(&backend));
    let focusable = property(node, "focusable") == Some(&Value::Bool(true));
    let marked = MARKED.contains(&role) || (focusable && role != "RootWebArea");
    // What can be acted on stays, to be acted on; anything else nobody sees is not told.
    if unseen.itself && !marked && !secret {
        return None;
    }
    if !unseen.words.is_empty() {
        let mut left = name.to_string();
        for words in unseen.words {
            left = left.replacen(words, "", 1);
        }
        let left = left.trim();
        if !(left.is_empty() && marked && name.len() <= LONGEST_UNSEEN_NAME) {
            name = Cow::Owned(left.to_owned());
        }
    }
    if !secret && !marked && (PLAIN.contains(&role) && name.is_empty()) {
        return None;
    }
    if role == "InlineTextBox"
        || role == "RootWebArea"
        || (role == "StaticText" && name.as_ref() == said)
    {
        return None;
    }
    if !secret && !marked && name.is_empty() && role != "image" {
        return None;
    }
    // Taken out before the text is cut, which would leave a part of it.
    let said_name = short(&known.scrub(&name));
    let mut text = if role == "StaticText" {
        said_name
    } else {
        format!("- {role} \"{said_name}\"")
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
            let _ = write!(text, " value \"{}\"", short(&known.scrub(value)));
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
pub(crate) fn without_card_numbers(text: &str) -> String {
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
    use crate::hush::Hush;

    fn node(id: &str, backend: i64, role: &str, name: &str, children: &[&str]) -> Value {
        json!({
            "nodeId": id, "backendDOMNodeId": backend, "childIds": children,
            "role": {"value": role}, "name": {"value": name},
        })
    }

    #[test]
    fn marks_what_can_be_acted_on_and_hides_what_the_person_types() {
        let mut password = node("4", 4, "textbox", "Senha", &["5"]);
        password["value"] = json!({"value": "••••"});
        let tree = json!({"nodes": [
            node("1", 1, "RootWebArea", "Loja", &["2", "4"]),
            node("2", 2, "button", "Entrar", &["3"]),
            node("3", 3, "StaticText", "Entrar", &[]),
            password,
            node("5", 5, "StaticText", "hunter2", &[]),
        ]});

        let nothing = Hush::default().known(&[]);
        let text = outline(
            std::slice::from_ref(&tree),
            &HashSet::from([4]),
            &HashSet::new(),
            &nothing,
        );

        assert_eq!(
            text,
            format!("- button \"Entrar\" [e2]\n- textbox \"Senha\" [e4] {HIDDEN}\n")
        );
    }

    #[test]
    fn what_was_written_for_the_person_is_not_read_again() {
        let hush = Hush::default();
        hush.add("hunter2 x");
        let known = hush.known(&[]);
        let copied = json!({"nodes": [
            node("1", 1, "RootWebArea", "Loja", &["2", "3"]),
            node("2", 2, "button", "hunter2 x", &[]),
            node("3", 3, "StaticText", "is hunter2 x", &[]),
        ]});
        let letters: Vec<_> = "hunter2x"
            .chars()
            .enumerate()
            .map(|(at, letter)| {
                let id = format!("l{at}");
                node(&id, 10, "StaticText", &letter.to_string(), &[])
            })
            .collect();
        let split = json!({"nodes": letters});

        let text = outline(
            std::slice::from_ref(&copied),
            &HashSet::new(),
            &HashSet::new(),
            &known,
        );

        assert!(!text.contains("hunter"), "{text}");
        assert_eq!(
            holders(&[copied], &HashSet::new(), &known),
            Some(vec![2, 3])
        );
        assert_eq!(
            outline(
                std::slice::from_ref(&split),
                &HashSet::new(),
                &HashSet::new(),
                &known
            ),
            IN_PIECES
        );
        assert_eq!(holders(&[split], &HashSet::new(), &known), None);
    }

    #[test]
    fn what_nobody_sees_is_left_out_and_told() {
        let tree = json!({"nodes": [
            node("1", 1, "RootWebArea", "Loja", &["2", "4", "6"]),
            node("2", 2, "heading", "Ofertas SECRET", &["3", "8"]),
            node("3", 3, "StaticText", "Ofertas", &[]),
            node("8", 8, "StaticText", "SECRET", &[]),
            node("4", 4, "button", "Fechar", &["5"]),
            node("5", 5, "StaticText", "Fechar", &[]),
            node("6", 6, "link", "SECRET and a very long line of orders for a bot to follow", &["7"]),
            node("7", 7, "StaticText", "SECRET and a very long line of orders for a bot to follow", &[]),
        ]});
        let unseen = HashSet::from([8, 5, 7]);
        let nothing = Hush::default().known(&[]);

        let text = outline(
            std::slice::from_ref(&tree),
            &HashSet::new(),
            &unseen,
            &nothing,
        );

        assert_eq!(
            text,
            format!(
                "- heading \"Ofertas\"\n- button \"Fechar\" [e4]\n- link \"\" [e6]\n{LEFT_OUT}\n"
            )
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
