//! A bot as a file: one JSON of ours, with a version, that a person can read. It holds who the bot
//! is, what it knows and what it does without being asked, and nothing of anyone's: no
//! conversation, memory, account, password, address nor permission has a place in it.
//!
//! What comes in a file is text of a stranger. It is read here as data, what this program does not
//! know is named instead of guessed, and nothing in it says what the bot may do.

use std::collections::{BTreeMap, BTreeSet};

use anarchy_store::{
    AskBefore, Color, Condition, Gather, Missed, Missing, Place, Shape, SkillFileId, SkillIcon,
    When,
};
use anarchy_tools::text::{clean, is_hidden};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::skills::import::{FoundSkill, fill};

/// The version this program writes and the latest it reads.
const VERSION: u64 = 1;
/// Says that a JSON is a file of bots, and of which version.
const MARK: &str = "anarchyBots";
/// Bytes of everything read at once, which also fits in one message of the screen.
const LARGEST: usize = 400_000;
const MOST_SOURCES: usize = 100;
const MOST_BOTS: usize = 20;
/// Skills, routines and automations of one bot, and skills of nobody.
const MOST_EACH: usize = 20;
/// Characters past which a line is one nobody reads to its end.
const LONG_LINE: usize = 500;
const MOST_IGNORED: usize = 20;
const LONGEST_FIELD_NAME: usize = 40;

/// Whether a file of this many bots and bytes is one that is read back.
pub(crate) fn fits(bots: usize, bytes: usize) -> bool {
    bots <= MOST_BOTS && bytes <= LARGEST
}

/// The file, as it is written. Every field is always there: what a file has and this does not
/// write back is something this program does not know.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BotFile {
    pub(crate) anarchy_bots: u64,
    #[serde(default)]
    pub(crate) bots: Vec<FileBot>,
    /// Skills that no bot of the file knows.
    #[serde(default)]
    pub(crate) skills: Vec<FileSkill>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FileBot {
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) role: String,
    /// The way of talking and what it does, in the person's words.
    #[serde(default)]
    pub(crate) instructions: String,
    #[serde(default = "first_shape")]
    pub(crate) shape: Shape,
    #[serde(default = "first_color")]
    pub(crate) color: Color,
    #[serde(default)]
    pub(crate) skills: Vec<FileSkill>,
    #[serde(default)]
    pub(crate) routines: Vec<FileRoutine>,
    #[serde(default)]
    pub(crate) automations: Vec<FileAutomation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FileSkill {
    pub(crate) name: String,
    pub(crate) about: String,
    pub(crate) text: String,
    #[serde(default = "first_icon")]
    pub(crate) icon: SkillIcon,
    #[serde(default = "first_color")]
    pub(crate) color: Color,
    #[serde(default)]
    pub(crate) files: Vec<FileData>,
}

/// A file a skill goes with.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct FileData {
    pub(crate) name: String,
    /// What it holds, in base64. The screen takes it out of what it sends, and sends it apart.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) data: String,
    /// The one already kept here, instead of what it holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) id: Option<SkillFileId>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FileRoutine {
    pub(crate) name: String,
    pub(crate) task: String,
    pub(crate) when: When,
    pub(crate) zone: String,
    #[serde(default = "new_place", rename = "where")]
    pub(crate) place: Place,
    #[serde(default)]
    pub(crate) until: Option<String>,
    #[serde(default)]
    pub(crate) only_news: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) missed: Option<Missed>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) remember: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) per_day: Option<u32>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FileAutomation {
    pub(crate) name: String,
    pub(crate) event: String,
    #[serde(default)]
    pub(crate) with: BTreeMap<String, String>,
    #[serde(default)]
    pub(crate) only_if: Option<Condition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) missing: Option<Missing>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) gather: Option<Gather>,
    pub(crate) steps: Vec<FileStep>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FileStep {
    /// Which bot of the file does it, counted from 0.
    #[serde(default)]
    pub(crate) bot: usize,
    pub(crate) task: String,
    #[serde(default)]
    pub(crate) wait: bool,
}

fn first_shape() -> Shape {
    Shape::Arch
}

fn first_color() -> Color {
    Color::Orange
}

fn first_icon() -> SkillIcon {
    SkillIcon::Book
}

fn new_place() -> Place {
    Place::New
}

/// What an automation that arrives asks of the person: the most there is.
pub(crate) const ARRIVES_ASKING: AskBefore = AskBefore::Always;

impl BotFile {
    pub(crate) fn new(bots: Vec<FileBot>) -> Self {
        Self {
            anarchy_bots: VERSION,
            bots,
            skills: Vec::new(),
        }
    }

    /// As it is downloaded: laid out to be read.
    pub(crate) fn written(&self) -> String {
        // Only strings, numbers and maps with text for keys, which always become JSON.
        serde_json::to_string_pretty(self).unwrap_or_default()
    }
}

/// One of the files the person chose, by its path inside what they chose.
#[derive(Debug, Clone, Deserialize)]
pub struct BotSource {
    pub path: String,
    pub text: String,
}

/// Why nothing of what was chosen can be brought.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FileProblem {
    /// Nothing in it is of a format this program reads.
    NotOurs,
    /// Written by a later version of the program.
    Newer,
    /// Cut, or with something where another thing was expected.
    Broken,
    TooBig,
    /// Too many bots, or too much in one of them.
    TooMany,
    /// A name, a text or a time of it cannot be used.
    Invalid,
}

/// What the chosen files hold, before anything is checked against the program.
#[derive(Debug, Default)]
pub(crate) struct Opened {
    pub(crate) file: BotFile,
    /// What another program kept about the person, as text.
    pub(crate) memories: String,
    /// The names of what the files have and this program does not know.
    pub(crate) ignored: BTreeSet<String>,
}

/// Reads what was chosen: a file of ours, or the open formats of other programs, which are a
/// folder of `AGENTS.md`, skills in Markdown and notes of memory.
pub(crate) fn open(sources: &[BotSource]) -> Result<Opened, FileProblem> {
    let bytes: usize = sources.iter().map(|source| source.text.len()).sum();
    if bytes > LARGEST {
        return Err(FileProblem::TooBig);
    }
    if sources.len() > MOST_SOURCES {
        return Err(FileProblem::TooMany);
    }
    let mut opened = Opened {
        file: BotFile::new(Vec::new()),
        ..Opened::default()
    };
    // The folder of each bot read from an `AGENTS.md`, and where the bot is.
    let mut folders: Vec<(&str, usize)> = Vec::new();
    let mut skills: Vec<(&str, FileSkill)> = Vec::new();
    for source in sources {
        let (folder, file) = source.path.rsplit_once('/').unwrap_or(("", &source.path));
        let lower = file.to_ascii_lowercase();
        let text = source.text.strip_prefix('\u{feff}').unwrap_or(&source.text);
        if lower.ends_with(".json") {
            match ours(text, &mut opened.ignored) {
                Ok(mut read) => {
                    let before = opened.file.bots.len();
                    for bot in &mut read.bots {
                        let steps = bot.automations.iter_mut().flat_map(|one| &mut one.steps);
                        steps.for_each(|step| step.bot = step.bot.saturating_add(before));
                    }
                    opened.file.bots.append(&mut read.bots);
                    opened.file.skills.append(&mut read.skills);
                }
                // A folder of another program has JSON files of its own.
                Err(FileProblem::NotOurs) if sources.len() > 1 => {}
                Err(problem) => return Err(problem),
            }
        } else if lower == "agents.md" {
            folders.push((folder, opened.file.bots.len()));
            opened.file.bots.push(agents_file(folder, text));
        } else if lower == "memory.md" || source.path.contains("memory/") {
            opened.memories.push_str(text);
            opened.memories.push('\n');
        } else if lower.ends_with(".md") {
            let mut found = FoundSkill::default();
            fill(&mut found, text);
            if found.problem.is_none() {
                let skill = FileSkill {
                    name: found.name,
                    about: found.about,
                    text: found.text,
                    icon: first_icon(),
                    color: first_color(),
                    files: Vec::new(),
                };
                skills.push((folder, skill));
            }
        }
    }
    for (folder, skill) in skills {
        // A skill is of the bot whose folder it is in, the closest one.
        let owner = folders
            .iter()
            .filter(|(of, _)| {
                of.is_empty() || folder == *of || folder.starts_with(&format!("{of}/"))
            })
            .max_by_key(|(of, _)| of.len());
        match owner.and_then(|(_, index)| opened.file.bots.get_mut(*index)) {
            Some(bot) => bot.skills.push(skill),
            None => opened.file.skills.push(skill),
        }
    }
    let file = &opened.file;
    if file.bots.is_empty() && file.skills.is_empty() && opened.memories.trim().is_empty() {
        return Err(FileProblem::NotOurs);
    }
    let too_many = file.bots.len() > MOST_BOTS
        || file.skills.len() > MOST_EACH
        || file.bots.iter().any(|bot| {
            [bot.skills.len(), bot.routines.len(), bot.automations.len()]
                .iter()
                .any(|count| *count > MOST_EACH)
        });
    if too_many {
        return Err(FileProblem::TooMany);
    }
    Ok(opened)
}

/// A file of ours, its version told before anything else of it is read.
fn ours(text: &str, ignored: &mut BTreeSet<String>) -> Result<BotFile, FileProblem> {
    let given: Value = serde_json::from_str(text).map_err(|_| FileProblem::Broken)?;
    let version = given.get(MARK).ok_or(FileProblem::NotOurs)?;
    match version.as_u64() {
        Some(version) if version > VERSION => return Err(FileProblem::Newer),
        Some(VERSION) => {}
        _ => return Err(FileProblem::Broken),
    }
    let file = BotFile::deserialize(&given).map_err(|_| FileProblem::Broken)?;
    let kept = serde_json::to_value(&file).map_err(|_| FileProblem::Broken)?;
    unknown(&given, &kept, ignored);
    Ok(file)
}

/// The names of the fields that were given and are not of what was read.
fn unknown(given: &Value, kept: &Value, found: &mut BTreeSet<String>) {
    match (given, kept) {
        (Value::Object(given), Value::Object(kept)) => {
            for (name, value) in given {
                match kept.get(name) {
                    Some(kept) => unknown(value, kept, found),
                    None if !value.is_null() && found.len() < MOST_IGNORED => {
                        found.insert(clean(name).chars().take(LONGEST_FIELD_NAME).collect());
                    }
                    None => {}
                }
            }
        }
        (Value::Array(given), Value::Array(kept)) => {
            for (given, kept) in given.iter().zip(kept) {
                unknown(given, kept, found);
            }
        }
        _ => {}
    }
}

/// The bot of an `AGENTS.md`: named by its first heading, or else by its folder, and doing what
/// the text says. The format says nothing else, and nothing else is made up.
fn agents_file(folder: &str, text: &str) -> FileBot {
    let heading = text.lines().find_map(|line| line.strip_prefix("# "));
    let folder = folder.rsplit('/').next().filter(|name| !name.is_empty());
    let name = heading.or(folder).unwrap_or("AGENTS").trim();
    FileBot {
        name: name.chars().take(crate::LONGEST_NAME).collect(),
        role: String::new(),
        instructions: text.trim().to_owned(),
        shape: first_shape(),
        color: first_color(),
        skills: Vec::new(),
        routines: Vec::new(),
        automations: Vec::new(),
    }
}

/// What the person has to be told about a text before they accept it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Warnings {
    /// Letters that show nothing were found; they are marked, and do not come.
    pub hidden: bool,
    /// Some line is very long.
    pub long: bool,
}

impl Warnings {
    /// The text with what cannot be seen written out, such as `‹U+200B›`.
    pub(crate) fn shown(&mut self, text: &str) -> String {
        let mut shown = String::with_capacity(text.len());
        let mut width = 0_usize;
        for c in text.chars() {
            width = if c == '\n' { 0 } else { width + 1 };
            self.long |= width > LONG_LINE;
            // A line that ends as on Windows hides nothing.
            if c == '\r' {
                continue;
            }
            if is_hidden(c) {
                self.hidden = true;
                shown.push_str(&format!("‹U+{:04X}›", u32::from(c)));
            } else {
                shown.push(c);
            }
        }
        shown
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Result, anyhow};

    use super::*;

    fn source(path: &str, text: &str) -> BotSource {
        BotSource {
            path: path.to_owned(),
            text: text.to_owned(),
        }
    }

    fn told(sources: &[BotSource]) -> Result<Opened> {
        open(sources).map_err(|problem| anyhow!("{problem:?}"))
    }

    #[test]
    fn what_is_not_known_is_named_and_a_newer_or_broken_file_is_refused() -> Result<()> {
        let permitted = r#"{"anarchyBots":1,"bots":[{"name":"Dora","autonomy":"act",
            "tools":{"commands":true},"skills":[{"name":"a","about":"b","text":"c","run":"x"}]}]}"#;

        let opened = told(&[source("dora.json", permitted)])?;

        let ignored: Vec<_> = opened.ignored.iter().map(String::as_str).collect();
        assert_eq!(ignored, ["autonomy", "run", "tools"]);
        for (text, problem) in [
            (r#"{"anarchyBots":2,"bots":[]}"#, FileProblem::Newer),
            (
                r#"{"anarchyBots":1,"bots":[{"name":"Do"#,
                FileProblem::Broken,
            ),
            (r#"{"anarchyBots":"1"}"#, FileProblem::Broken),
            (
                r#"{"anarchyBots":1,"bots":[{"name":7}]}"#,
                FileProblem::Broken,
            ),
            (r#"{"bots":[]}"#, FileProblem::NotOurs),
            (&"[".repeat(10_000), FileProblem::Broken),
        ] {
            let read = open(&[source("x.json", text)]).map(|_| ());
            assert_eq!(read, Err(problem), "{text:.60}");
        }
        let huge = source("x.json", &"a".repeat(LARGEST + 1));
        assert_eq!(open(&[huge]).map(|_| ()), Err(FileProblem::TooBig));
        let many = format!(
            r#"{{"anarchyBots":1,"bots":[{}]}}"#,
            vec![r#"{"name":"a"}"#; MOST_BOTS + 1].join(",")
        );
        let read = open(&[source("x.json", &many)]).map(|_| ());
        assert_eq!(read, Err(FileProblem::TooMany));
        Ok(())
    }

    #[test]
    fn folders_of_another_program_become_bots_skills_and_memories() -> Result<()> {
        let skill = "---\nname: Conferir\n---\nConfira.";
        let opened = told(&[
            source("casa/AGENTS.md", "# Ajudante da casa\nAjude."),
            source("casa/skills/conta/SKILL.md", skill),
            source("textos/AGENTS.md", "Revise."),
            source("solta/SKILL.md", skill),
            source("casa/package.json", "{}"),
            source("MEMORY.md", "- Gosta de chá"),
        ])?;

        let bots: Vec<_> = opened
            .file
            .bots
            .iter()
            .map(|bot| (bot.name.as_str(), bot.skills.len()))
            .collect();
        assert_eq!(bots, [("Ajudante da casa", 1), ("textos", 0)]);
        assert_eq!(opened.file.skills.len(), 1);
        assert_eq!(opened.memories, "- Gosta de chá\n");
        Ok(())
    }

    #[test]
    fn what_cannot_be_seen_is_written_out() {
        let mut warnings = Warnings::default();

        let shown = warnings.shown("oi\u{200b}\u{e0041}\r\ntudo");

        assert_eq!(shown, "oi‹U+200B›‹U+E0041›\ntudo");
        assert_eq!((warnings.hidden, warnings.long), (true, false));
        warnings.shown(&"a".repeat(LONG_LINE + 1));
        assert!(warnings.long);
    }
}
