//! The uses of tools, as Codex tells and asks about them.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::{Action, LineChanges, ToolCall, event::fingerprint};

/// The shells Codex wraps a command in. Anything else is shown and judged whole.
const SHELLS: [&str; 6] = [
    "/bin/bash",
    "/usr/bin/bash",
    "/bin/zsh",
    "/usr/bin/zsh",
    "/bin/sh",
    "/usr/bin/sh",
];

/// Something a thread did or is doing.
#[derive(Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(super) enum Item {
    CommandExecution {
        id: String,
        command: String,
        cwd: String,
        status: String,
        #[serde(default, rename = "aggregatedOutput")]
        output: Option<String>,
        #[serde(default)]
        exit_code: Option<i32>,
    },
    FileChange {
        id: String,
        changes: Vec<FileChange>,
        status: String,
    },
    WebSearch {
        id: String,
        #[serde(default)]
        query: String,
    },
    McpToolCall {
        id: String,
        tool: String,
        status: String,
        #[serde(default)]
        arguments: Value,
        #[serde(default)]
        result: Value,
        #[serde(default)]
        error: Value,
    },
    DynamicToolCall {
        id: String,
        tool: String,
        status: String,
        #[serde(default)]
        arguments: Value,
        #[serde(default, rename = "contentItems")]
        content: Value,
    },
    /// A message of ours that became part of the turn. Only the ones said during it carry our
    /// id.
    UserMessage {
        #[serde(default, rename = "clientId")]
        client_id: Option<String>,
    },
    /// The thread is being summarized to make room.
    ContextCompaction {},
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct FileChange {
    path: String,
    kind: ChangeKind,
    diff: String,
}

#[derive(Debug, Clone, Deserialize)]
struct ChangeKind {
    #[serde(rename = "type")]
    name: String,
    #[serde(default)]
    move_path: Option<String>,
}

impl Item {
    pub(super) fn started(&self) -> Option<ToolCall> {
        match self {
            Self::CommandExecution {
                id, command, cwd, ..
            } => Some(command_call(id.clone(), command, cwd, false, None)),
            Self::FileChange { id, changes, .. } => Some(change_call(id.clone(), changes, None)),
            Self::WebSearch { id, query } => Some(ToolCall {
                id: id.clone(),
                tool: "web_search".to_owned(),
                input: json!({"query": query}),
                action: Action::WebSearch {
                    query: query.clone(),
                },
                reason: None,
            }),
            Self::McpToolCall { id, tool, .. } => {
                Some(other_call(id.clone(), tool, Value::Null, None))
            }
            Self::DynamicToolCall {
                id,
                tool,
                arguments,
                ..
            } => Some(other_call(id.clone(), tool, arguments.clone(), None)),
            Self::UserMessage { .. } | Self::ContextCompaction {} | Self::Other => None,
        }
    }

    /// The mark of what came back. A call of ours comes with nothing of what it was asked until
    /// it ends, so that is part of it.
    pub(super) fn result(&self) -> Option<u64> {
        let came = match self {
            Self::CommandExecution {
                output, exit_code, ..
            } => format!("{exit_code:?} {output:?}"),
            Self::McpToolCall {
                arguments,
                result,
                error,
                ..
            } => format!("{arguments} {result} {error}"),
            Self::DynamicToolCall { content, .. } => content.to_string(),
            Self::FileChange { changes, .. } => format!("{changes:?}"),
            // Codex does not tell what a search found.
            _ => return None,
        };
        Some(fingerprint(&came))
    }

    /// The words that came back, of a use that reads.
    pub(super) fn text(&self) -> Option<String> {
        match self {
            Self::McpToolCall { result, .. } => Some(result.to_string()),
            Self::DynamicToolCall { content, .. } => Some(content.to_string()),
            _ => None,
        }
    }

    /// Its id, whether it worked and the lines it changed.
    pub(super) fn ended(&self) -> Option<(String, bool, Option<LineChanges>)> {
        let (id, status, changes) = match self {
            Self::CommandExecution { id, status, .. }
            | Self::McpToolCall { id, status, .. }
            | Self::DynamicToolCall { id, status, .. } => (id, status.as_str(), None),
            Self::FileChange {
                id,
                status,
                changes,
            } => (id, status.as_str(), Some(lines_of(changes))),
            Self::WebSearch { id, .. } => (id, "completed", None),
            Self::UserMessage { .. } | Self::ContextCompaction {} | Self::Other => return None,
        };
        let ok = status == "completed";
        Some((id.clone(), ok, changes.filter(|_| ok)))
    }
}

/// A request to run a command, or to go on writing to one.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CommandAsk {
    item_id: String,
    #[serde(default)]
    kind: Option<String>,
    #[serde(default)]
    command: Option<String>,
    #[serde(default)]
    cwd: Option<String>,
    #[serde(default)]
    reason: Option<String>,
    /// Given when the same command is asked about again, to run it outside the sandbox.
    #[serde(default)]
    approval_id: Option<Value>,
    #[serde(default)]
    network_approval_context: Option<Value>,
    #[serde(default)]
    additional_permissions: Option<Value>,
}

impl CommandAsk {
    pub(super) fn call(self) -> ToolCall {
        let escalated = self.reason.is_some()
            || self.approval_id.is_some()
            || self.network_approval_context.is_some()
            || self.additional_permissions.is_some();
        let is_command = self.kind.as_deref().is_none_or(|kind| kind == "command");
        match (self.command, self.cwd) {
            (Some(command), Some(cwd)) if is_command => {
                command_call(self.item_id, &command, &cwd, escalated, self.reason)
            }
            (command, _) => {
                let input = json!({"kind": self.kind, "command": command});
                other_call(self.item_id, "stdin", input, self.reason)
            }
        }
    }
}

/// A use of one of our tools.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CallAsk {
    call_id: String,
    tool: String,
    #[serde(default)]
    arguments: Value,
}

impl CallAsk {
    pub(super) fn call(self) -> ToolCall {
        other_call(self.call_id, &self.tool, self.arguments, None)
    }
}

/// A request to change files. The changes themselves came with the item.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ChangeAsk {
    pub(super) item_id: String,
    #[serde(default)]
    reason: Option<String>,
    #[serde(default)]
    grant_root: Option<String>,
}

impl ChangeAsk {
    pub(super) fn call(self, changes: Option<&[FileChange]>) -> ToolCall {
        match (changes, self.grant_root) {
            (Some(changes), None) => change_call(self.item_id, changes, self.reason),
            // Asks for more than these changes, or about changes never told: the person decides.
            (_, root) => {
                let input = json!({"grantRoot": root});
                other_call(self.item_id, "patch", input, self.reason)
            }
        }
    }
}

fn command_call(
    id: String,
    command: &str,
    cwd: &str,
    escalated: bool,
    reason: Option<String>,
) -> ToolCall {
    let command = unwrap_shell(command);
    let mut input = json!({"command": command, "cwd": cwd});
    if escalated {
        input["escalated"] = true.into();
    }
    ToolCall {
        id,
        tool: "command".to_owned(),
        input,
        action: Action::Command {
            command: command.to_owned(),
            cwd: Some(cwd.to_owned()),
            escalated,
        },
        reason,
    }
}

fn change_call(id: String, changes: &[FileChange], reason: Option<String>) -> ToolCall {
    let paths = changes
        .iter()
        .flat_map(|change| [Some(&change.path), change.kind.move_path.as_ref()])
        .flatten()
        .cloned()
        .collect();
    let listed: Vec<_> = changes
        .iter()
        .map(|change| {
            json!({
                "path": change.path,
                "kind": change.kind.name,
                "movePath": change.kind.move_path,
                "diff": change.diff,
            })
        })
        .collect();
    ToolCall {
        id,
        tool: "patch".to_owned(),
        input: json!({"changes": listed}),
        action: Action::Write { paths },
        reason,
    }
}

fn other_call(id: String, tool: &str, input: Value, reason: Option<String>) -> ToolCall {
    ToolCall {
        id,
        tool: tool.to_owned(),
        input,
        action: Action::Other,
        reason,
    }
}

/// The script inside `shell -lc '…'`, when it can be taken out without reading shell quoting.
fn unwrap_shell(command: &str) -> &str {
    let script = command
        .split_once(' ')
        .filter(|(shell, _)| SHELLS.contains(shell))
        .and_then(|(_, rest)| {
            rest.strip_prefix("-lc ")
                .or_else(|| rest.strip_prefix("-c "))
        });
    let Some(script) = script else {
        return command;
    };
    let quoted = script
        .strip_prefix('\'')
        .and_then(|script| script.strip_suffix('\''));
    match quoted {
        Some(inner) if !inner.contains('\'') => inner,
        None if !script.contains([' ', '\'', '"', '\\']) => script,
        _ => command,
    }
}

/// A new or a removed file comes whole, without the marks of a diff.
fn lines_of(changes: &[FileChange]) -> LineChanges {
    let mut lines = LineChanges::default();
    for change in changes {
        let whole = u32::try_from(change.diff.lines().count()).unwrap_or(u32::MAX);
        match change.kind.name.as_str() {
            "add" => lines.added = lines.added.saturating_add(whole),
            "delete" => lines.removed = lines.removed.saturating_add(whole),
            _ => lines.count(change.diff.lines()),
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_a_command_out_of_its_shell_only_when_it_is_plain_to_do() {
        for (wrapped, script) in [
            ("/usr/bin/zsh -lc 'git status'", "git status"),
            ("/bin/bash -c ls", "ls"),
        ] {
            assert_eq!(unwrap_shell(wrapped), script);
        }
        for kept in [
            "/tmp/zsh -lc ls",
            "/bin/sh -c 'a' 'b'",
            r#"/bin/sh -c "echo it's""#,
            "/bin/sh -x ls",
            "ls",
        ] {
            assert_eq!(unwrap_shell(kept), kept);
        }
    }

    #[test]
    fn a_retry_outside_the_sandbox_is_another_command() {
        let ask = |extra: &str| {
            let json = format!(r#"{{"itemId":"c","command":"/bin/sh -c ls","cwd":"/w"{extra}}}"#);
            serde_json::from_str::<CommandAsk>(&json).map(CommandAsk::call)
        };
        let plain = ask("").ok();
        let retry = ask(r#","approvalId":"a""#).ok();

        assert_ne!(
            plain.as_ref().map(|call| call.input.to_string()),
            retry.as_ref().map(|call| call.input.to_string())
        );
        assert!(matches!(
            retry.map(|call| call.action),
            Some(Action::Command {
                escalated: true,
                ..
            })
        ));
    }
}
