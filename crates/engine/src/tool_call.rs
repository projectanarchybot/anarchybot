//! What a tool is about to do, in the same words for both engines.

use serde_json::Value;

/// One use of a tool.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolCall {
    /// Tells this use from the others of the turn.
    pub id: String,
    /// The name of the tool in its engine.
    pub tool: String,
    /// What it was given, without what only describes it. Keys are in order, so two uses that do
    /// the same have the same text.
    pub input: Value,
    pub action: Action,
    /// Why the engine says it wants to.
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Read {
        path: String,
    },
    /// Looks for names or text under `path`, maybe only in the files a `pattern` picks.
    Search {
        path: String,
        pattern: Option<String>,
    },
    /// Creates, changes or removes files.
    Write {
        paths: Vec<String>,
    },
    Command {
        command: String,
        /// Where it runs. Absent: where the agent works.
        cwd: Option<String>,
        /// Asks for more than the sandbox it would run in.
        escalated: bool,
    },
    Fetch {
        url: String,
    },
    WebSearch {
        query: String,
    },
    /// A tool of a connector, offered by us.
    Connector {
        connector: String,
        tool: String,
    },
    /// A web request of ours with secrets of the person put in.
    SecretRequest {
        /// The method and the address.
        line: String,
        /// The whole request, with no value in it.
        written: String,
    },
    /// A tool of ours that reads or proposes what the team keeps: its memory or its skills.
    Own {
        /// What it was asked about: the words, the title, the note or the name.
        about: String,
    },
    /// A tool of ours that asks a teammate to do a part of the work.
    Ask {
        name: String,
    },
    /// Anything not known here.
    Other,
}

/// What a tool did to the lines of a file, when the engine says.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LineChanges {
    pub added: u32,
    pub removed: u32,
}

impl LineChanges {
    /// Counts the lines of a unified diff, leaving out the names of the files.
    pub(crate) fn count<'a>(&mut self, lines: impl Iterator<Item = &'a str>) {
        for line in lines {
            if line.starts_with('+') && !line.starts_with("+++ ") {
                self.added = self.added.saturating_add(1);
            } else if line.starts_with('-') && !line.starts_with("--- ") {
                self.removed = self.removed.saturating_add(1);
            }
        }
    }
}

/// The answer to a request for permission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Allow,
    /// The reason is told to the agent, by the engines that can carry one.
    Deny(String),
}
