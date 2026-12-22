//! Tools of our own, offered to an engine through the same pipes it is driven by. The engine
//! asks to use them and waits for the answer: nothing of them runs in its process.

use serde_json::Value;

/// A tool as it is offered. Its name holds only small letters, digits and underscores.
#[derive(Debug, Clone, PartialEq)]
pub struct OfferedTool {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
}

/// What a tool answered, as the model reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolReply {
    pub text: String,
    pub ok: bool,
}

impl ToolReply {
    /// The tool could not do it, and why.
    #[must_use]
    pub fn failed(why: impl Into<String>) -> Self {
        Self {
            text: why.into(),
            ok: false,
        }
    }
}
