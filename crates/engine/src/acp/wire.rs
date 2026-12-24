//! The messages of the Agent Client Protocol that are used here, written from the public
//! specification of its version 1: https://agentclientprotocol.com/protocol/v1.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Value, value::RawValue};

/// The version of the protocol spoken here.
pub(super) const VERSION: u64 = 1;
/// What a tool answers when it wants to be signed in first.
pub const AUTH_REQUIRED: i64 = -32000;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Initialize {
    pub(super) protocol_version: u64,
    pub(super) client_capabilities: ClientCapabilities,
    pub(super) client_info: ClientInfo,
}

#[derive(Serialize)]
pub(super) struct ClientCapabilities {
    pub(super) fs: FileSystem,
    pub(super) terminal: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct FileSystem {
    pub(super) read_text_file: bool,
    pub(super) write_text_file: bool,
}

#[derive(Serialize)]
pub(super) struct ClientInfo {
    pub(super) name: &'static str,
    pub(super) version: &'static str,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Initialized {
    pub(super) protocol_version: u64,
    pub(super) agent_capabilities: AgentCapabilities,
    pub(super) agent_info: Option<AgentInfo>,
    pub(super) auth_methods: Vec<AuthMethod>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct AgentCapabilities {
    pub(super) load_session: bool,
    pub(super) session_capabilities: SessionCapabilities,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct SessionCapabilities {
    pub(super) resume: Option<Value>,
    pub(super) system_prompt: Option<Value>,
}

#[derive(Debug, Deserialize)]
pub(super) struct AgentInfo {
    #[serde(default)]
    pub(super) version: String,
}

/// A way to sign in the tool says it has.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct AuthMethod {
    /// `terminal` for one the person does in a terminal, with these words after those that
    /// start the tool.
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SessionSetup<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) session_id: Option<&'a str>,
    pub(super) cwd: &'a str,
    pub(super) mcp_servers: Vec<McpServer<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) system_prompt: Option<SystemPrompt<'a>>,
}

#[derive(Serialize)]
pub(super) struct McpServer<'a> {
    pub(super) name: &'static str,
    pub(super) command: &'a str,
    pub(super) args: [&'static str; 1],
    pub(super) env: Vec<EnvVariable>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(super) struct EnvVariable {
    pub(super) name: String,
    pub(super) value: String,
}

#[derive(Serialize)]
pub(super) struct SystemPrompt<'a> {
    pub(super) mode: &'static str,
    pub(super) content: [Text<'a>; 1],
}

#[derive(Serialize)]
pub(super) struct Text<'a> {
    #[serde(rename = "type")]
    pub(super) kind: &'static str,
    pub(super) text: &'a str,
}

impl<'a> Text<'a> {
    pub(super) fn new(text: &'a str) -> Self {
        Self { kind: "text", text }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Opened {
    pub(super) session_id: Option<String>,
    pub(super) modes: Option<Modes>,
    pub(super) config_options: Vec<ConfigOption>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Modes {
    pub(super) current_mode_id: String,
    pub(super) available_modes: Vec<Mode>,
}

#[derive(Debug, Deserialize)]
pub(super) struct Mode {
    pub(super) id: String,
}

/// A setting of a session: its mode, its model or another.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct ConfigOption {
    pub(super) id: String,
    pub(super) category: Option<String>,
    pub(super) current_value: Value,
    /// Values, or groups of values.
    pub(super) options: Vec<ConfigValue>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(super) struct ConfigValue {
    pub(super) value: Option<String>,
    pub(super) options: Vec<ConfigValue>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SetConfig<'a> {
    pub(super) session_id: &'a str,
    pub(super) config_id: &'a str,
    pub(super) value: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SetMode<'a> {
    pub(super) session_id: &'a str,
    pub(super) mode_id: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Prompt<'a> {
    pub(super) session_id: &'a str,
    pub(super) prompt: [Text<'a>; 1],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Cancel<'a> {
    pub(super) session_id: &'a str,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Stopped {
    pub(super) stop_reason: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct Notified<'a> {
    #[serde(borrow)]
    pub(super) update: &'a RawValue,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "sessionUpdate", rename_all = "snake_case")]
pub(super) enum News {
    AgentMessageChunk {
        content: Block,
    },
    AgentThoughtChunk {
        content: Block,
    },
    ToolCall(CallFields),
    ToolCallUpdate(CallFields),
    UsageUpdate {
        #[serde(default)]
        used: u64,
        /// How much the model reads at once.
        #[serde(default)]
        size: u64,
        #[serde(default)]
        cost: Option<Cost>,
    },
    #[serde(other)]
    Other,
}

#[derive(Debug, Deserialize)]
pub(super) struct Block {
    #[serde(default)]
    pub(super) text: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct Cost {
    pub(super) amount: f64,
    pub(super) currency: String,
}

/// A use of a tool, or what changed of it: an absent field stays as it was.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct CallFields {
    pub(super) tool_call_id: String,
    pub(super) title: Option<String>,
    pub(super) name: Option<String>,
    pub(super) kind: Option<String>,
    pub(super) status: Option<String>,
    pub(super) content: Option<Vec<Content>>,
    pub(super) locations: Option<Vec<Location>>,
    pub(super) raw_input: Option<Value>,
    pub(super) raw_output: Option<Value>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "lowercase",
    rename_all_fields = "camelCase"
)]
pub(super) enum Content {
    Diff {
        path: String,
        #[serde(default)]
        old_text: Option<String>,
        new_text: String,
    },
    Terminal {
        terminal_id: String,
    },
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct Location {
    pub(super) path: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PermissionRequest {
    pub(super) tool_call: CallFields,
    pub(super) options: Vec<PermissionOption>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PermissionOption {
    pub(super) option_id: String,
    pub(super) kind: String,
}

#[derive(Serialize)]
pub(super) struct PermissionAnswer<'a> {
    pub(super) outcome: Outcome<'a>,
}

#[derive(Serialize)]
#[serde(tag = "outcome", rename_all = "lowercase")]
pub(super) enum Outcome<'a> {
    Cancelled,
    Selected {
        #[serde(rename = "optionId")]
        option_id: &'a str,
    },
}

#[derive(Debug, Deserialize)]
pub(super) struct ReadFile {
    pub(super) path: String,
    #[serde(default)]
    pub(super) line: Option<usize>,
    #[serde(default)]
    pub(super) limit: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub(super) struct WriteFile {
    pub(super) path: String,
    pub(super) content: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CreateTerminal {
    pub(super) command: String,
    #[serde(default)]
    pub(super) args: Vec<String>,
    #[serde(default)]
    pub(super) env: Vec<EnvVariable>,
    #[serde(default)]
    pub(super) cwd: Option<String>,
    #[serde(default)]
    pub(super) output_byte_limit: Option<usize>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TerminalRef {
    pub(super) terminal_id: String,
}
