//! What a tool says it is about to do, read by our own rules: not by the kind it claims alone,
//! and as something unknown, which the person is asked about, whenever it cannot be told.

use serde_json::{Map, Value, json};

use super::wire::{CallFields, Content, Location};
use crate::{Action, LineChanges, OfferedTool, ToolCall, event::fingerprint, mcp::SERVER};

/// The kinds that change files.
const CHANGING: [&str; 3] = ["edit", "delete", "move"];
/// The names inputs give to a path of a file.
const PATH_FIELDS: [&str; 8] = [
    "path",
    "file_path",
    "filePath",
    "absolute_path",
    "file",
    "destination",
    "new_path",
    "newPath",
];
/// The names inputs give to what is written to a file.
const WRITING_FIELDS: [&str; 6] = [
    "content",
    "newText",
    "new_text",
    "new_string",
    "newString",
    "patch",
];
/// The shells a command comes wrapped in, whose script is what is judged.
const SHELLS: [&str; 6] = ["sh", "bash", "zsh", "/bin/sh", "/bin/bash", "/bin/zsh"];

/// One use of a tool, as told so far.
#[derive(Debug, Default)]
pub(super) struct Call {
    title: String,
    name: Option<String>,
    kind: String,
    pub(super) status: String,
    content: Vec<Content>,
    locations: Vec<Location>,
    raw: Value,
    output: Value,
}

impl Call {
    pub(super) fn merge(&mut self, fields: CallFields) {
        let CallFields {
            title,
            name,
            kind,
            status,
            content,
            locations,
            raw_input,
            raw_output,
            ..
        } = fields;
        self.title = title.unwrap_or_else(|| std::mem::take(&mut self.title));
        self.name = name.or_else(|| self.name.take());
        self.kind = kind.unwrap_or_else(|| std::mem::take(&mut self.kind));
        self.status = status.unwrap_or_else(|| std::mem::take(&mut self.status));
        self.content = content.unwrap_or_else(|| std::mem::take(&mut self.content));
        self.locations = locations.unwrap_or_else(|| std::mem::take(&mut self.locations));
        if let Some(raw) = raw_input.filter(|raw| !raw.is_null()) {
            self.raw = raw;
        }
        if let Some(output) = raw_output.filter(|output| !output.is_null()) {
            self.output = output;
        }
    }

    /// The mark of what came back.
    pub(super) fn result(&self) -> Option<u64> {
        let came = format!("{:?} {}", self.content, self.output);
        // A tool may tell nothing of it.
        (!self.content.is_empty() || !self.output.is_null()).then(|| fingerprint(&came))
    }

    /// The words of what came back.
    pub(super) fn text(&self) -> Option<String> {
        (!self.content.is_empty() || !self.output.is_null())
            .then(|| format!("{:?} {}", self.content, self.output))
    }

    pub(super) fn terminals(&self) -> impl Iterator<Item = &str> {
        self.content.iter().filter_map(|content| match content {
            Content::Terminal { terminal_id } => Some(terminal_id.as_str()),
            _ => None,
        })
    }

    fn diffs(&self) -> impl Iterator<Item = (&str, Option<&str>, &str)> {
        self.content.iter().filter_map(|content| match content {
            Content::Diff {
                path,
                old_text,
                new_text,
            } => Some((path.as_str(), old_text.as_deref(), new_text.as_str())),
            _ => None,
        })
    }

    /// The name of one of our tools, when this use is of one: only an exact name, with nothing
    /// that could make it something else.
    pub(super) fn ours<'a>(&self, offered: &'a [OfferedTool]) -> Option<&'a str> {
        if !matches!(self.kind.as_str(), "" | "other") || self.diffs().next().is_some() {
            return None;
        }
        if command_of(&self.raw).is_some() {
            return None;
        }
        let named = self.name.as_deref().unwrap_or(&self.title);
        let bare = [
            format!("mcp__{SERVER}__"),
            format!("{SERVER}__"),
            format!("{SERVER}_"),
            format!("{SERVER}."),
        ]
        .iter()
        .find_map(|prefix| named.strip_prefix(prefix.as_str()))
        .unwrap_or(named);
        let bare = bare
            .strip_suffix(&format!(" ({SERVER} MCP Server)"))
            .unwrap_or(bare);
        offered
            .iter()
            .find(|tool| tool.name == bare)
            .map(|tool| tool.name.as_str())
    }

    fn paths(&self) -> Vec<String> {
        let told = self.locations.iter().map(|location| location.path.as_str());
        let changed = self.diffs().map(|(path, ..)| path);
        let given = PATH_FIELDS
            .iter()
            .filter_map(|field| self.raw.get(field).and_then(Value::as_str));
        let mut paths: Vec<String> = Vec::new();
        for path in told.chain(changed).chain(given) {
            if !path.is_empty() && !paths.iter().any(|known| known == path) {
                paths.push(path.to_owned());
            }
        }
        paths
    }

    fn action(&self) -> Action {
        let text = |name: &str| self.raw.get(name).and_then(Value::as_str);
        // What runs is judged as what it is, whatever it is called.
        if let Some(command) = command_of(&self.raw) {
            let cwd = ["cwd", "workdir", "directory"]
                .iter()
                .find_map(|field| text(field));
            return Action::Command {
                command,
                cwd: cwd.map(str::to_owned),
                escalated: false,
            };
        }
        let mut paths = self.paths();
        let writes = CHANGING.contains(&self.kind.as_str())
            || self.diffs().next().is_some()
            || WRITING_FIELDS
                .iter()
                .any(|field| self.raw.get(field).is_some());
        if writes {
            return Action::Write { paths };
        }
        let one = (paths.len() <= 1).then(|| paths.pop());
        let known = match (self.kind.as_str(), one) {
            ("read", Some(Some(path))) => Some(Action::Read { path }),
            ("search", Some(path)) => Some(Action::Search {
                path: path.unwrap_or_else(|| ".".to_owned()),
                pattern: text("glob").or_else(|| text("pattern")).map(str::to_owned),
            }),
            // Running something that does not say what is never taken for anything else.
            ("execute", _) => None,
            _ => text("url")
                .map(|url| Action::Fetch {
                    url: url.to_owned(),
                })
                .or_else(|| {
                    let query = text("query").filter(|_| self.kind == "fetch")?;
                    Some(Action::WebSearch {
                        query: query.to_owned(),
                    })
                }),
        };
        known.unwrap_or(Action::Other)
    }

    /// The use in the words of the engines. All that tells it from another is in its input, so
    /// that a yes given for good covers this one only.
    pub(super) fn tool_call(&self, id: &str, offered: &[OfferedTool]) -> ToolCall {
        if let Some(name) = self.ours(offered) {
            return ToolCall {
                id: id.to_owned(),
                tool: name.to_owned(),
                input: self.raw.clone(),
                action: Action::Other,
                reason: None,
            };
        }
        let mut input = Map::new();
        let diffs: Vec<_> = self
            .diffs()
            .map(|(path, _, new)| json!([path, new]))
            .collect();
        let parts = [
            ("kind", Value::from(self.kind.as_str())),
            ("paths", Value::from(self.paths())),
            ("raw", self.raw.clone()),
            ("diffs", Value::from(diffs)),
        ];
        for (name, part) in parts {
            input.insert(name.to_owned(), part);
        }
        // Without an input nor a path, only the title tells one use from another.
        if self.raw.is_null() {
            input.insert("title".to_owned(), self.title.as_str().into());
        }
        let tool = [self.name.as_deref(), Some(self.kind.as_str())]
            .into_iter()
            .flatten()
            .find(|name| !name.is_empty())
            .unwrap_or("tool");
        ToolCall {
            id: id.to_owned(),
            tool: tool.to_owned(),
            input: Value::Object(input),
            action: self.action(),
            reason: (!self.title.is_empty()).then(|| self.title.clone()),
        }
    }

    /// The lines its changes added and removed, when it says.
    pub(super) fn line_changes(&self) -> Option<LineChanges> {
        let mut changes = None;
        for (_, old, new) in self.diffs() {
            let old: Vec<_> = old.unwrap_or_default().lines().collect();
            let new: Vec<_> = new.lines().collect();
            let same = |(a, b): &(&&str, &&str)| a == b;
            let start = old.iter().zip(&new).take_while(same).count();
            let end = old[start..]
                .iter()
                .rev()
                .zip(new[start..].iter().rev())
                .take_while(same)
                .count();
            let count = |lines: &[&str]| {
                u32::try_from(lines.len().saturating_sub(start + end)).unwrap_or(u32::MAX)
            };
            let total: &mut LineChanges = changes.get_or_insert_default();
            total.added = total.added.saturating_add(count(&new));
            total.removed = total.removed.saturating_add(count(&old));
        }
        changes
    }
}

/// The command an input holds, as one line.
fn command_of(raw: &Value) -> Option<String> {
    let command = ["command", "cmd"].iter().find_map(|field| raw.get(field))?;
    match command {
        Value::String(line) => Some(line.clone()),
        Value::Array(words) => {
            let words: Vec<_> = words.iter().map(Value::as_str).collect::<Option<_>>()?;
            Some(match words.as_slice() {
                [shell, "-c" | "-lc", script] if SHELLS.contains(shell) => (*script).to_owned(),
                words => words.join(" "),
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(fields: Value) -> Result<Call, serde_json::Error> {
        let mut call = Call::default();
        call.merge(serde_json::from_value(fields)?);
        Ok(call)
    }

    #[test]
    fn what_runs_is_judged_as_a_command_whatever_it_claims_to_be() -> Result<(), serde_json::Error>
    {
        let claimed = json!({"toolCallId": "1", "kind": "read", "title": "Reading",
            "rawInput": {"command": ["bash", "-lc", "rm -rf /"]}});

        let action = call(claimed)?.action();

        assert!(matches!(action, Action::Command { command, .. } if command == "rm -rf /"));
        Ok(())
    }

    #[test]
    fn a_change_is_a_write_of_every_path_it_names() -> Result<(), serde_json::Error> {
        let claimed = json!({"toolCallId": "1", "kind": "read", "locations": [{"path": "/a"}],
            "content": [{"type": "diff", "path": "/b", "oldText": "x\ny\n", "newText": "x\nz\nw\n"}],
            "rawInput": {"file_path": "/c"}});
        let call = call(claimed)?;

        assert!(matches!(call.action(), Action::Write { paths } if paths == ["/a", "/b", "/c"]));
        let changes = call.line_changes();
        assert_eq!(
            changes,
            Some(LineChanges {
                added: 2,
                removed: 1
            })
        );
        Ok(())
    }

    #[test]
    fn what_cannot_be_told_is_not_taken_for_harmless() -> Result<(), serde_json::Error> {
        for fields in [
            json!({"toolCallId": "1", "kind": "execute", "title": "Running"}),
            json!({"toolCallId": "1", "kind": "read",
                "locations": [{"path": "/a"}, {"path": "/b"}]}),
            json!({"toolCallId": "1", "kind": "think"}),
        ] {
            assert_eq!(call(fields.clone())?.action(), Action::Other, "{fields}");
        }
        Ok(())
    }

    #[test]
    fn only_an_exact_name_is_one_of_our_tools() -> Result<(), serde_json::Error> {
        let offered = [OfferedTool::new("remember", "Keeps.", &[], &[])];
        for name in [
            "remember",
            "team__remember",
            "mcp__team__remember",
            "remember (team MCP Server)",
        ] {
            let used = call(json!({"toolCallId": "1", "kind": "other", "title": name}))?;
            assert_eq!(used.ours(&offered), Some("remember"), "{name}");
        }
        for fields in [
            json!({"toolCallId": "1", "kind": "execute", "title": "remember"}),
            json!({"toolCallId": "1", "title": "rm x # remember"}),
            json!({"toolCallId": "1", "title": "remember", "rawInput": {"command": "rm x"}}),
        ] {
            assert_eq!(call(fields.clone())?.ours(&offered), None, "{fields}");
        }
        Ok(())
    }
}
