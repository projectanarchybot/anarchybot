//! What a tool says it offers: the models, and how hard each may be asked to think.

use serde::Serialize;

/// A model a tool says it has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelOffer {
    /// What a bot keeps, and what the tool is asked for.
    pub id: String,
    pub name: String,
    /// Not one of those of today.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub older: bool,
    /// The levels of effort it takes, by the names the tool uses, from the least. Empty when it
    /// takes none, or says nothing.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub efforts: Vec<String>,
    /// The one it works at when nothing is said. None when the tool did not say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_effort: Option<String>,
}
