//! What a page is made of: a closed list of kinds, each held to its limits. Text is text and a
//! number is a number; nothing here is ever markup, a style or an address.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::AttachmentId;

const MOST_BLOCKS: usize = 12;
const MOST_BUTTONS: usize = 2;
const MOST_COLUMNS: usize = 6;
const MOST_ROWS: usize = 50;
const MOST_POINTS: usize = 12;
const MOST_NUMBERS: usize = 4;
const MOST_CHECKS: usize = 40;
const MOST_DATES: usize = 12;
const MOST_PARTS: usize = 8;
/// Characters of a title, a label or a cell.
const LINE: usize = 120;
const TEXT: usize = 2_000;
const ASK: usize = 500;
/// Bytes of all the blocks together.
const WEIGHT: usize = 16 * 1024;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Block {
    /// Stays with the block for as long as the page has it.
    pub id: u32,
    pub body: Body,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Body {
    Text {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        text: String,
    },
    Table {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        columns: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    Chart {
        title: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unit: Option<String>,
        points: Vec<(String, f64)>,
    },
    Numbers {
        items: Vec<Number>,
    },
    Checklist {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        items: Vec<CheckLine>,
    },
    /// Asks the bot of the page to do something, after the person says yes to what it does.
    Button {
        label: String,
        does: String,
        ask: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        question: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        minutes: Option<u32>,
        /// `HH:MM`, when the person wants it done every day.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<String>,
    },
    /// Something that left what is usual, with what the bot of it needs from the person.
    Alert {
        title: String,
        text: String,
        /// The name of the bot it is of.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bot: Option<String>,
        /// What the button says, and what it asks the bot.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ask: Option<String>,
    },
    /// What comes, by date.
    Dates {
        title: String,
        items: Vec<Dated>,
    },
    /// How far each of several things got.
    Progress {
        title: String,
        items: Vec<Part>,
    },
    /// A picture the person sent to the conversation.
    Image {
        file: AttachmentId,
        alt: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Number {
    pub label: String,
    pub value: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tone: Option<Tone>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    Good,
    Attention,
    Urgent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dated {
    /// `YYYY-MM-DD`.
    pub day: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub label: String,
    pub done: u32,
    pub of: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CheckLine {
    pub text: String,
    #[serde(default)]
    pub done: bool,
}

/// The title of a page or of what was shown, held to the length of a line.
pub(super) fn title(text: &str) -> Result<String, String> {
    let text = text.trim();
    line("the title", text)?;
    Ok(text.to_owned())
}

/// Refuses a list of blocks that is not as it has to be.
pub(super) fn check(blocks: &[Block]) -> Result<(), String> {
    count("blocks", blocks.len(), MOST_BLOCKS)?;
    let buttons = blocks
        .iter()
        .filter(|block| matches!(block.body, Body::Button { .. }))
        .count();
    if buttons > MOST_BUTTONS {
        return Err(format!("a page has at most {MOST_BUTTONS} buttons"));
    }
    let mut ids = HashSet::new();
    if !blocks.iter().all(|block| ids.insert(block.id)) {
        return Err("two blocks have the same number".to_owned());
    }
    for block in blocks {
        block.body.check()?;
    }
    let weight = serde_json::to_string(blocks).map_or(usize::MAX, |json| json.len());
    if weight > WEIGHT {
        return Err("the page is too long".to_owned());
    }
    Ok(())
}

impl Body {
    /// What the block is called, when it has a name.
    #[must_use]
    pub fn title(&self) -> Option<&str> {
        match self {
            Self::Chart { title, .. }
            | Self::Alert { title, .. }
            | Self::Dates { title, .. }
            | Self::Progress { title, .. } => Some(title),
            Self::Table { title, .. }
            | Self::Checklist { title, .. }
            | Self::Text { title, .. } => title.as_deref(),
            Self::Numbers { .. } | Self::Button { .. } | Self::Image { .. } => None,
        }
    }

    pub(crate) fn check(&self) -> Result<(), String> {
        match self {
            Self::Text { title, text } => {
                optional(title.as_deref())?;
                sized("the text", text, TEXT)
            }
            Self::Table {
                title,
                columns,
                rows,
            } => {
                optional(title.as_deref())?;
                count("columns", columns.len(), MOST_COLUMNS)?;
                count("rows", rows.len(), MOST_ROWS)?;
                for row in rows {
                    if row.len() != columns.len() {
                        return Err("each row has one cell for each column".to_owned());
                    }
                }
                columns
                    .iter()
                    .chain(rows.iter().flatten())
                    .try_for_each(|cell| short("a cell", cell))
            }
            Self::Chart {
                title,
                unit,
                points,
            } => {
                line("the title", title)?;
                optional(unit.as_deref())?;
                count("points", points.len(), MOST_POINTS)?;
                points.iter().try_for_each(|(label, value)| {
                    line("a label", label)?;
                    (value.is_finite() && *value >= 0.0)
                        .then_some(())
                        .ok_or_else(|| "a value of a chart is zero or more".to_owned())
                })
            }
            Self::Numbers { items } => {
                count("numbers", items.len(), MOST_NUMBERS)?;
                items.iter().try_for_each(|number| {
                    line("a label", &number.label)?;
                    line("a value", &number.value)?;
                    optional(number.note.as_deref())
                })
            }
            Self::Checklist { title, items } => {
                optional(title.as_deref())?;
                count("items", items.len(), MOST_CHECKS)?;
                items
                    .iter()
                    .try_for_each(|item| line("an item", &item.text))
            }
            Self::Button {
                label,
                does,
                ask,
                question,
                minutes: _,
                at,
            } => {
                line("the label", label)?;
                line("what it does", does)?;
                sized("what it asks", ask, ASK)?;
                optional(question.as_deref())?;
                match at {
                    Some(at) if !is_time(at) => Err("a time is HH:MM".to_owned()),
                    _ => Ok(()),
                }
            }
            Self::Alert {
                title,
                text,
                bot,
                label,
                ask,
            } => {
                line("the title", title)?;
                sized("the text", text, ASK)?;
                optional(bot.as_deref())?;
                match (label, ask) {
                    (Some(label), Some(ask)) => {
                        line("the label", label)?;
                        sized("what it asks", ask, ASK)
                    }
                    (None, None) => Ok(()),
                    _ => Err("a button of a warning has label and ask".to_owned()),
                }
            }
            Self::Dates { title, items } => {
                line("the title", title)?;
                count("dates", items.len(), MOST_DATES)?;
                items.iter().try_for_each(|item| {
                    if !is_day(&item.day) {
                        return Err("a day is YYYY-MM-DD".to_owned());
                    }
                    line("what happens", &item.title)?;
                    optional(item.note.as_deref())?;
                    optional(item.bot.as_deref())
                })
            }
            Self::Progress { title, items } => {
                line("the title", title)?;
                count("parts", items.len(), MOST_PARTS)?;
                items.iter().try_for_each(|item| {
                    line("a label", &item.label)?;
                    (item.of > 0 && item.done <= item.of)
                        .then_some(())
                        .ok_or_else(|| "a part is done from 0 to all of it".to_owned())
                })
            }
            Self::Image { file: _, alt } => line("what the picture shows", alt),
        }
    }
}

fn count(what: &str, found: usize, most: usize) -> Result<(), String> {
    if found == 0 || found > most {
        return Err(format!("there are 1 to {most} {what}"));
    }
    Ok(())
}

fn line(what: &str, text: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err(format!("{what} is empty"));
    }
    short(what, text)
}

/// A cell may be empty.
fn short(what: &str, text: &str) -> Result<(), String> {
    plain(what, text, LINE, false)
}

fn sized(what: &str, text: &str, most: usize) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err(format!("{what} is empty"));
    }
    plain(what, text, most, true)
}

fn optional(text: Option<&str>) -> Result<(), String> {
    text.map_or(Ok(()), |text| short("a title or note", text))
}

fn plain(what: &str, text: &str, most: usize, lines: bool) -> Result<(), String> {
    if text.chars().count() > most {
        return Err(format!("{what} is longer than {most} characters"));
    }
    let odd = |one: char| one.is_control() && !(lines && one == '\n');
    if text.chars().any(odd) {
        return Err(format!("{what} has characters that are not text"));
    }
    Ok(())
}

fn is_day(day: &str) -> bool {
    let mut parts = day.splitn(3, '-');
    let mut number = |digits: usize| {
        let part = parts.next().filter(|part| part.len() == digits)?;
        part.parse::<u16>().ok()
    };
    matches!(
        (number(4), number(2), number(2)),
        (Some(_), Some(1..=12), Some(1..=31))
    )
}

fn is_time(at: &str) -> bool {
    let number = |part: &str, most: u8| {
        part.len() == 2 && part.parse::<u8>().is_ok_and(|value| value <= most)
    };
    at.split_once(':')
        .is_some_and(|(hour, minute)| number(hour, 23) && number(minute, 59))
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};
    use serde_json::{Value, json};

    use super::*;

    fn read(blocks: Value) -> Result<Vec<Block>> {
        let bodies: Vec<Body> = serde_json::from_value(blocks)?;
        let blocks: Vec<Block> = (1..)
            .zip(bodies)
            .map(|(id, body)| Block { id, body })
            .collect();
        check(&blocks).map_err(anyhow::Error::msg)?;
        Ok(blocks)
    }

    #[test]
    fn what_is_not_of_the_list_is_refused() -> Result<()> {
        for block in [
            json!({"kind": "html", "text": "<b>x</b>"}),
            json!({"kind": "text", "text": "x", "style": "color: red"}),
            json!({"kind": "image", "src": "https://example.com/x.png", "alt": "x"}),
            json!({"kind": "chart", "title": "x", "points": [["a", "1"]]}),
            json!({"kind": "chart", "title": "x", "points": [["a", -1]]}),
            json!({"kind": "table", "columns": ["a", "b"], "rows": [["1"]]}),
            json!({"kind": "text", "text": "\u{1b}[31m"}),
            json!({"kind": "button", "label": "x", "does": "y", "ask": "z", "at": "25:00"}),
        ] {
            assert!(read(json!([block])).is_err(), "{block}");
        }
        Ok(())
    }

    #[test]
    fn too_many_and_too_long_are_refused() -> Result<()> {
        let text = |text: &str| json!({"kind": "text", "text": text});
        assert!(read(json!([])).is_err());
        assert!(read(Value::Array(vec![text("x"); MOST_BLOCKS + 1])).is_err());
        assert!(read(json!([text(&"x".repeat(TEXT + 1))])).is_err());
        assert!(read(Value::Array(vec![text(&"x".repeat(TEXT)); 9])).is_err());
        let button = json!({"kind": "button", "label": "x", "does": "y", "ask": "z"});
        assert!(read(Value::Array(vec![button; MOST_BUTTONS + 1])).is_err());
        Ok(())
    }

    #[test]
    fn markup_is_only_the_text_it_is() -> Result<()> {
        let said = "<script>alert(1)</script> ![x](https://example.com/x.png)";
        let blocks = read(json!([{"kind": "text", "text": said}]))?;
        let first = blocks.first().context("a block")?;
        assert!(matches!(&first.body, Body::Text { text, .. } if text == said));
        Ok(())
    }
}
