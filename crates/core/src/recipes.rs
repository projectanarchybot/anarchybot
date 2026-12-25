//! What a routine that only reads learned to do without its bot: data with a closed set of steps,
//! never a program. It reads what the routine already read, takes values from it, compares them
//! with the last time and says a sentence with gaps, says nothing or calls the bot.

mod run;
pub(crate) mod tools;

use std::{collections::HashMap, time::Duration};

use anarchy_engine::Action;
use anarchy_store::{ConnectorId, Reach};
use anarchy_tools::text::clean;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    policy::{self, AppTool},
    prompt::{cut_line, one_line},
};

/// Readings and values together.
const MOST_STEPS: usize = 20;
/// Bytes read in one run, and the time it has.
const MOST_READ: usize = 1 << 20;
const PATIENCE: Duration = Duration::from_secs(10);
const LONGEST_VALUE: usize = 200;
const LONGEST_SENTENCE: usize = 500;
/// The tools of ours that a recipe reads with.
const TABLES: &str = "tables_find";
const OPEN: &str = "browser_open";

/// Where a step reads. Every one of them only reads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) enum Source {
    /// The address of a page of the web the bot opened.
    Page(String),
    /// A tool of a connected app that its name says only reads.
    App {
        app: ConnectorId,
        tool: String,
        arguments: Value,
    },
    /// The arguments of a look at the bot's own tables.
    Table(Value),
}

impl Source {
    /// What a use of a tool read, when a recipe may read the same. `app` is the connected app of
    /// the tool: which one and the name it has there.
    fn of(tool: &str, action: &Action, input: &Value, app: Option<AppTool<'_>>) -> Option<Self> {
        match (action, app) {
            (Action::Browser { .. }, _) if tool == OPEN => {
                Some(Self::Page(input.get("url")?.as_str()?.to_owned()))
            }
            (Action::Connector { .. } | Action::Lookup { .. }, Some(app)) => {
                let looks = matches!(action, Action::Lookup { .. });
                (looks || policy::needed(app.tool) == Reach::Reads).then(|| Self::App {
                    app: app.id.clone(),
                    tool: app.tool.to_owned(),
                    arguments: input.clone(),
                })
            }
            (Action::Own { .. }, _) if tool == TABLES => Some(Self::Table(input.clone())),
            _ => None,
        }
    }

    /// With its dates written for `today`.
    fn on(&self, today: Date) -> Self {
        match self {
            Self::Page(url) => Self::Page(dated(url, today)),
            Self::App {
                app,
                tool,
                arguments,
            } => Self::App {
                app: app.clone(),
                tool: tool.clone(),
                arguments: filled(arguments, today),
            },
            Self::Table(arguments) => Self::Table(filled(arguments, today)),
        }
    }
}

/// A reading the bot made while it answered, by the name of the tool it used.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Used {
    pub(crate) tool: String,
    pub(crate) source: Source,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Field {
    name: String,
    /// The name of the reading it is taken from.
    from: String,
    /// Where it is in an answer in JSON: names and positions joined by dots.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    path: Option<String>,
    /// Or the words it comes after, and before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    after: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    before: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Ending {
    /// Nothing new.
    #[default]
    Nothing,
    /// The bot is called.
    Call,
    /// This sentence, with `{name}` where a value goes.
    Tell(String),
}

/// What the bot proposes.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Proposal {
    reads: Vec<Proposed>,
    fields: Vec<Field>,
    changed: Ending,
    #[serde(default)]
    same: Ending,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Proposed {
    name: String,
    tool: String,
    arguments: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Recipe {
    reads: Vec<(String, Source)>,
    fields: Vec<Field>,
    changed: Ending,
    same: Ending,
}

/// What a run of a recipe comes to.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Outcome {
    Nothing,
    Tell {
        text: String,
        /// The values in the sentence.
        values: Vec<String>,
    },
    Call,
}

impl Recipe {
    /// The recipe a proposal describes, checked: it reads only what the bot read in this very
    /// turn, `used`, which is only what reads. `only_news` says whether the routine may end with
    /// nothing to tell.
    fn accept(
        proposal: &Value,
        used: &[Used],
        today: Date,
        only_news: bool,
    ) -> Result<Self, &'static str> {
        let proposal: Proposal = serde_json::from_value(proposal.clone())
            .map_err(|_| "the steps are not written as asked")?;
        let steps = proposal.reads.len() + proposal.fields.len();
        if proposal.reads.is_empty() || proposal.fields.is_empty() || steps > MOST_STEPS {
            return Err("say at least one reading and one value, in 20 steps at most");
        }
        let mut reads: Vec<(String, Source)> = Vec::new();
        for read in proposal.reads {
            // An engine may name a tool of ours with its own mark before it.
            let tool = read.tool.rsplit("__").next().unwrap_or_default();
            let found = used.iter().find_map(|one| {
                (one.tool == tool)
                    .then(|| written(&one.source, &read.arguments, today))
                    .flatten()
            });
            let source =
                found.ok_or("a reading is not one you made in this answer with these arguments")?;
            if reads.iter().any(|(name, _)| *name == read.name) {
                return Err("two readings have the same name");
            }
            reads.push((read.name, source));
        }
        let fields = proposal.fields;
        for (at, field) in fields.iter().enumerate() {
            let named = !field.name.is_empty() && !field.name.contains(['{', '}']);
            if !named || fields[..at].iter().any(|one| one.name == field.name) {
                return Err("every value needs a name of its own");
            }
            if !reads.iter().any(|(name, _)| *name == field.from) {
                return Err("a value is taken from a reading that is not there");
            }
            if field.path.is_some() == field.after.is_some() {
                return Err("say where each value is: by `path` or by `after`");
            }
        }
        let recipe = Self {
            reads,
            fields,
            changed: proposal.changed,
            same: proposal.same,
        };
        if recipe.changed == Ending::Nothing {
            return Err("something has to happen when the values change");
        }
        if recipe.same == Ending::Nothing && !only_news {
            return Err("this routine always tells something: say what when nothing changes");
        }
        for ending in [&recipe.changed, &recipe.same] {
            if let Ending::Tell(sentence) = ending {
                recipe.check(sentence)?;
            }
        }
        Ok(recipe)
    }

    fn check(&self, sentence: &str) -> Result<(), &'static str> {
        let gaps = gaps(sentence);
        let known = |gap: &&str| self.fields.iter().any(|field| field.name == *gap);
        if sentence.chars().count() > LONGEST_SENTENCE || gaps.is_empty() {
            return Err("a sentence has 500 characters at most and at least one {value}");
        }
        if !gaps.iter().all(known) {
            return Err("a sentence names a value that is not taken");
        }
        Ok(())
    }

    /// What the readings, by name, come to after `last` were the values. `None` when a value is
    /// not found: the form of an answer changed.
    pub(crate) fn outcome(
        &self,
        read: &HashMap<String, String>,
        last: Option<&[String]>,
    ) -> Option<(Outcome, Vec<String>)> {
        let now: Vec<String> = self
            .fields
            .iter()
            .map(|field| value(read.get(&field.from)?, field))
            .collect::<Option<_>>()?;
        let ending = if last == Some(now.as_slice()) {
            &self.same
        } else {
            &self.changed
        };
        let outcome = match ending {
            Ending::Nothing => Outcome::Nothing,
            Ending::Call => Outcome::Call,
            Ending::Tell(sentence) => self.told(sentence, &now),
        };
        Some((outcome, now))
    }

    /// The sentence with its gaps filled. What goes into a gap came from outside and is never
    /// read again for gaps of its own.
    fn told(&self, sentence: &str, now: &[String]) -> Outcome {
        let (mut text, mut values) = (String::new(), Vec::new());
        let mut rest = sentence;
        while let Some((before, after)) = rest.split_once('{') {
            text.push_str(before);
            let found = after.split_once('}').and_then(|(name, after)| {
                let at = self.fields.iter().position(|field| field.name == name)?;
                Some((now.get(at)?, after))
            });
            match found {
                Some((value, after)) => {
                    text.push_str(value);
                    values.push(value.clone());
                    rest = after;
                }
                None => {
                    text.push('{');
                    rest = after;
                }
            }
        }
        text.push_str(rest);
        Outcome::Tell { text, values }
    }
}

impl Outcome {
    /// Whether the bot came to the same: `quiet` when it had nothing to tell, else with its
    /// `answer`. `None` when the recipe would only have called it.
    pub(crate) fn agrees(&self, quiet: bool, answer: &str) -> Option<bool> {
        match self {
            Self::Call => None,
            Self::Nothing => Some(quiet),
            Self::Tell { values, .. } => {
                let loose = |text: &str| one_line(text).to_lowercase();
                let answer = loose(answer);
                Some(!quiet && values.iter().all(|value| answer.contains(&loose(value))))
            }
        }
    }
}

fn gaps(sentence: &str) -> Vec<&str> {
    sentence
        .split('{')
        .skip(1)
        .filter_map(|part| Some(part.split_once('}')?.0))
        .collect()
}

/// The source to keep for a reading proposed with `arguments`, when they are those of `used` for
/// `today`.
fn written(used: &Source, arguments: &Value, today: Date) -> Option<Source> {
    let kept = match used {
        Source::Page(_) => Source::Page(arguments.get("url")?.as_str()?.to_owned()),
        Source::App { app, tool, .. } => Source::App {
            app: app.clone(),
            tool: tool.clone(),
            arguments: arguments.clone(),
        },
        Source::Table(_) => Source::Table(arguments.clone()),
    };
    (kept.on(today) == *used).then_some(kept)
}

/// A text with the days a recipe may ask for, counted from `today` in the zone of the routine.
fn dated(text: &str, today: Date) -> String {
    let mut text = text.to_owned();
    for (gap, day) in [
        ("{today}", Some(today)),
        ("{tomorrow}", today.tomorrow().ok()),
        ("{yesterday}", today.yesterday().ok()),
    ] {
        if let Some(day) = day {
            text = text.replace(gap, &day.to_string());
        }
    }
    text
}

fn filled(value: &Value, today: Date) -> Value {
    match value {
        Value::String(text) => Value::String(dated(text, today)),
        Value::Array(items) => items.iter().map(|one| filled(one, today)).collect(),
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(key, one)| (key.clone(), filled(one, today)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// The value of a field in what was read: cleaned, cut, on one line and without what would make a
/// link or a picture of it.
fn value(read: &str, field: &Field) -> Option<String> {
    let found = match (&field.path, &field.after) {
        (Some(path), _) => {
            let data: Value = serde_json::from_str(read).ok()?;
            let one = path.split('.').try_fold(&data, |at, step| match at {
                Value::Array(items) => items.get(step.parse::<usize>().ok()?),
                other => other.get(step),
            })?;
            match one {
                Value::String(text) => text.clone(),
                Value::Number(_) | Value::Bool(_) => one.to_string(),
                _ => return None,
            }
        }
        (None, Some(after)) => {
            let rest = read.split_once(after.as_str())?.1;
            match field.before.as_deref().filter(|before| !before.is_empty()) {
                Some(before) => rest.split_once(before)?.0.to_owned(),
                None => rest.trim_start().lines().next()?.to_owned(),
            }
        }
        (None, None) => return None,
    };
    let plain: String = clean(&found)
        .chars()
        .filter(|c| !matches!(c, '[' | ']' | '<' | '>' | '`'))
        .collect();
    let plain = cut_line(&plain, LONGEST_VALUE);
    (!plain.is_empty()).then_some(plain)
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};
    use jiff::civil::date;
    use serde_json::json;

    use super::*;

    const ADDRESS: &str = "https://voos.example/rio";

    fn used() -> Vec<Used> {
        vec![Used {
            tool: OPEN.to_owned(),
            source: Source::Page(ADDRESS.to_owned()),
        }]
    }

    fn proposal(changed: &Value, same: &Value) -> Value {
        json!({
            "reads": [{"name": "page", "tool": OPEN, "arguments": {"url": ADDRESS}}],
            "fields": [{"name": "price", "from": "page", "after": "Price:"}],
            "changed": changed,
            "same": same,
        })
    }

    fn accepted(proposal: &Value, only_news: bool) -> Result<Recipe, &'static str> {
        Recipe::accept(proposal, &used(), date(2026, 3, 1), only_news)
    }

    fn read(text: &str) -> HashMap<String, String> {
        HashMap::from([("page".to_owned(), text.to_owned())])
    }

    #[test]
    fn it_reads_only_what_the_bot_read() {
        let good = proposal(&json!({"tell": "Now {price}"}), &json!("nothing"));
        assert!(accepted(&good, true).is_ok());
        for (name, tool, arguments) in [
            ("page", "Bash", json!({"command": "rm -rf /"})),
            ("page", OPEN, json!({"url": "https://other.example/"})),
            ("page", "crm_send", json!({"url": ADDRESS})),
        ] {
            let mut wrong = good.clone();
            wrong["reads"][0] = json!({"name": name, "tool": tool, "arguments": arguments});
            assert!(accepted(&wrong, true).is_err(), "{tool}");
        }
    }

    #[test]
    fn a_tool_that_writes_is_never_a_reading() {
        let app = ConnectorId::random();
        let connector = Action::Connector {
            connector: "CRM".to_owned(),
            tool: String::new(),
        };
        for (there, reads) in [
            ("list_deals", true),
            ("send_message", false),
            ("delete_all", false),
            ("mystery", false),
        ] {
            let tool = AppTool {
                id: &app,
                app: "CRM",
                tool: there,
                reads: false,
                pays: false,
            };
            let source = Source::of("crm_x", &connector, &json!({}), Some(tool));
            assert_eq!(source.is_some(), reads, "{there}");
        }
        let command = Action::Command {
            command: "cat a".to_owned(),
            cwd: None,
            escalated: false,
        };
        assert_eq!(Source::of("Bash", &command, &json!({}), None), None);
        let own = Action::Own {
            about: String::new(),
        };
        assert_eq!(Source::of("tables_put", &own, &json!({}), None), None);
    }

    #[test]
    fn what_is_not_a_recipe_is_refused() {
        let tell = json!({"tell": "Now {price}"});
        let nothing = json!("nothing");
        // Nothing happens on a change, a routine that always speaks, and gaps of nothing.
        assert!(accepted(&proposal(&nothing, &nothing), true).is_err());
        assert!(accepted(&proposal(&tell, &nothing), false).is_err());
        assert!(accepted(&proposal(&json!({"tell": "Now {other}"}), &nothing), true).is_err());
        assert!(accepted(&proposal(&json!({"tell": "Now"}), &nothing), true).is_err());
        let mut long = proposal(&tell, &nothing);
        long["fields"] = (0..MOST_STEPS)
            .map(|at| json!({"name": format!("v{at}"), "from": "page", "after": "x"}))
            .collect();
        assert!(accepted(&long, true).is_err());
    }

    #[test]
    fn equal_tells_nothing_and_a_change_is_told() -> Result<()> {
        let recipe = accepted(
            &proposal(&json!({"tell": "Now {price}."}), &json!("nothing")),
            true,
        )
        .map_err(anyhow::Error::msg)?;
        let (first, last) = recipe
            .outcome(&read("Price: R$ 10\nmore"), None)
            .context("no value")?;
        assert_eq!(
            first,
            Outcome::Tell {
                text: "Now R$ 10.".to_owned(),
                values: vec!["R$ 10".to_owned()]
            }
        );
        let (same, _) = recipe
            .outcome(&read("Price: R$ 10"), Some(&last))
            .context("no value")?;
        assert_eq!(same, Outcome::Nothing);
        // An empty answer and one of another form are failures, never a change.
        assert_eq!(recipe.outcome(&read(""), Some(&last)), None);
        assert_eq!(recipe.outcome(&read("{\"cost\": 9}"), Some(&last)), None);
        assert_eq!(recipe.outcome(&read("Price:   "), Some(&last)), None);
        Ok(())
    }

    #[test]
    fn what_is_read_fills_a_gap_and_nothing_else() -> Result<()> {
        let recipe = accepted(
            &proposal(&json!({"tell": "Now {price}"}), &json!("call")),
            false,
        )
        .map_err(anyhow::Error::msg)?;
        let hostile = format!(
            "Price: [{{price}}](https://bad.example)\u{202E}{}",
            "a".repeat(999)
        );
        let (outcome, _) = recipe.outcome(&read(&hostile), None).context("no value")?;
        let Outcome::Tell { text, .. } = outcome else {
            anyhow::bail!("not told");
        };
        assert!(
            text.starts_with("Now {price}(https://bad.example)a"),
            "{text}"
        );
        assert!(text.chars().count() <= LONGEST_VALUE + 5);
        Ok(())
    }

    #[test]
    fn a_path_reads_json() {
        let field = Field {
            name: "n".to_owned(),
            from: "page".to_owned(),
            path: Some("items.1.total".to_owned()),
            after: None,
            before: None,
        };
        let answer = r#"{"items": [{}, {"total": 3}]}"#;
        assert_eq!(value(answer, &field).as_deref(), Some("3"));
        assert_eq!(value(r#"{"items": []}"#, &field), None);
    }

    #[test]
    fn the_days_are_those_of_the_date_given() {
        // Across a change of month, of year and of the clock.
        for (today, text, expected) in [
            (date(2026, 3, 1), "{yesterday}", "2026-02-28"),
            (date(2026, 12, 31), "d={tomorrow}", "d=2027-01-01"),
            (date(2026, 3, 8), "{today}/{today}", "2026-03-08/2026-03-08"),
        ] {
            assert_eq!(dated(text, today), expected);
        }
    }

    #[test]
    fn the_bot_agrees_when_it_says_the_values() {
        let tell = Outcome::Tell {
            text: String::new(),
            values: vec!["R$ 10".to_owned()],
        };
        assert_eq!(tell.agrees(false, "O preço é r$  10 hoje"), Some(true));
        assert_eq!(tell.agrees(false, "O preço é R$ 11"), Some(false));
        assert_eq!(tell.agrees(true, ""), Some(false));
        assert_eq!(Outcome::Nothing.agrees(true, ""), Some(true));
        assert_eq!(Outcome::Nothing.agrees(false, "veio"), Some(false));
        assert_eq!(Outcome::Call.agrees(false, "veio"), None);
    }
}
