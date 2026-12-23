//! Tools of our own, offered to an engine through the same pipes it is driven by. The engine
//! asks to use them and waits for the answer: nothing of them runs in its process.

use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/// A tool as it is offered. Its name holds only small letters, digits and underscores.
#[derive(Debug, Clone, PartialEq)]
pub struct OfferedTool {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
    /// Seldom used: where the tool can find tools when needed, it is not told up front.
    pub rare: bool,
}

impl OfferedTool {
    /// A tool whose input is an object.
    #[must_use]
    pub fn new(
        name: &str,
        description: &str,
        properties: &[(&str, Value)],
        required: &[&str],
    ) -> Self {
        let properties: serde_json::Map<_, _> = properties
            .iter()
            .map(|(name, property)| ((*name).to_owned(), property.clone()))
            .collect();
        Self {
            name: name.to_owned(),
            description: description.to_owned(),
            input_schema: json!({"type": "object", "properties": properties, "required": required}),
            rare: false,
        }
    }

    /// The same tool, as one seldom used.
    #[must_use]
    pub fn rare(mut self) -> Self {
        self.rare = true;
        self
    }
}

/// A property of the input of a tool that is a text.
#[must_use]
pub fn text_property(description: &str) -> Value {
    json!({"type": "string", "description": description})
}

/// Reads the input of a use as the variant of `T` called `name`.
///
/// # Errors
///
/// Says why when the input is not what that variant takes.
pub fn tool_use<T: DeserializeOwned>(name: &str, input: Value) -> Result<T, String> {
    let tagged = Value::Object([(name.to_owned(), input)].into_iter().collect());
    serde_json::from_value(tagged).map_err(|error| error.to_string())
}

/// What a tool answered, as the model reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolReply {
    pub text: String,
    pub ok: bool,
    /// A JPEG in base64, for a tool that shows something.
    pub picture: Option<String>,
}

impl ToolReply {
    /// The tool did it, and this is what it says.
    #[must_use]
    pub fn done(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ok: true,
            picture: None,
        }
    }

    /// The tool could not do it, and why.
    #[must_use]
    pub fn failed(why: impl Into<String>) -> Self {
        Self {
            text: why.into(),
            ok: false,
            picture: None,
        }
    }
}
