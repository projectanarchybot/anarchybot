//! The invented people of the measure of what a bot is given without asking: what they keep, and
//! what should come up for each message they write. The files are read by this and nothing else.

use std::collections::HashSet;

use anyhow::{Context, Result, ensure};

const SETS: [&str; 2] = [
    include_str!("../../../recall/pt.txt"),
    include_str!("../../../recall/en.txt"),
];

/// One person, whose memory and skills are apart from the other's.
#[derive(Default)]
pub(crate) struct Set {
    /// Each kept under a key of its own, oldest first.
    pub(crate) notes: Vec<(String, String)>,
    /// Key, title and text.
    pub(crate) pages: Vec<(String, String, String)>,
    /// Key, name, line and text.
    pub(crate) skills: Vec<(String, String, String, String)>,
    pub(crate) messages: Vec<Case>,
}

pub(crate) struct Case {
    /// The keys of what should come up. Empty when nothing should.
    pub(crate) expected: Vec<String>,
    pub(crate) text: String,
    /// What the person wrote just before, when this goes on from it.
    pub(crate) before: Option<String>,
    /// Looked at only to be reported, never to adjust anything.
    pub(crate) apart: bool,
    /// Added to weigh looking by meaning: mostly in other words than what is kept.
    pub(crate) by_meaning: bool,
}

pub(crate) fn sets() -> Result<Vec<Set>> {
    SETS.into_iter().map(read).collect()
}

fn read(written: &str) -> Result<Set> {
    let mut set = Set::default();
    let mut section = "";
    // Every other one of those with something to bring, and of those with nothing.
    let (mut with, mut without) = (0_usize, 0_usize);
    let lines = written.lines().map(str::trim);
    for line in lines.filter(|line| !line.is_empty() && !line.starts_with('#')) {
        if let Some(name) = line.strip_prefix("== ") {
            section = name;
            continue;
        }
        let parts: Vec<String> = line.split(" | ").map(str::to_owned).collect();
        match (section, parts.as_slice()) {
            ("notes", [key, text]) => set.notes.push((key.clone(), text.clone())),
            ("pages", [key, title, text]) => {
                set.pages.push((key.clone(), title.clone(), text.clone()));
            }
            ("skills", [key, name, about, text]) => {
                let skill = (key.clone(), name.clone(), about.clone(), text.clone());
                set.skills.push(skill);
            }
            ("messages" | "messages by meaning", [expected, text, before @ ..]) => {
                let expected: Vec<String> = match expected.as_str() {
                    "-" => Vec::new(),
                    keys => keys.split(',').map(str::to_owned).collect(),
                };
                let count = if expected.is_empty() {
                    &mut without
                } else {
                    &mut with
                };
                let apart = *count % 2 == 1;
                *count += 1;
                set.messages.push(Case {
                    expected,
                    text: text.clone(),
                    before: before.first().cloned(),
                    apart,
                    by_meaning: section != "messages",
                });
            }
            _ => anyhow::bail!("not understood under {section}: {line}"),
        }
    }
    known(&set)?;
    Ok(set)
}

/// A key that names nothing would be a right one that never comes.
fn known(set: &Set) -> Result<()> {
    let notes = set.notes.iter().map(|one| &one.0);
    let pages = set.pages.iter().map(|one| &one.0);
    let skills = set.skills.iter().map(|one| &one.0);
    let mut keys = HashSet::new();
    for key in notes.chain(pages).chain(skills) {
        ensure!(keys.insert(key), "{key} is there twice");
    }
    for case in &set.messages {
        for key in &case.expected {
            keys.get(key).with_context(|| format!("{key} is nothing"))?;
        }
    }
    Ok(())
}
