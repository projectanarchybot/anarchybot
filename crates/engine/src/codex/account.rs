//! What a Codex process says about its models, and the key it may be given.

use serde::{Deserialize, Serialize, de::IgnoredAny};

use super::CodexServer;
use crate::{EngineError, Launch, ModelOffer};

/// Keeps the credential in memory, so that the login of the person is never written over.
const KEPT_IN_MEMORY: [&str; 3] = [
    "app-server",
    "-c",
    "cli_auth_credentials_store=\"ephemeral\"",
];
/// Pages of models read at most, in case the process never says it was the last.
const MODEL_PAGES: usize = 5;

impl CodexServer {
    /// Starts a process that works with this API key.
    ///
    /// # Errors
    ///
    /// Fails when the program cannot be started or does not take the key.
    pub async fn start_with_key(launch: &Launch, key: &str) -> Result<Self, EngineError> {
        const METHOD: &str = "account/login/start";

        let server = Self::start_with(launch, &KEPT_IN_MEMORY).await?;
        let login = ApiKeyLogin {
            kind: "apiKey",
            api_key: key,
        };
        let taken: Result<IgnoredAny, _> = server.shared.call(METHOD, &login).await;
        // What the process answers may repeat the key.
        taken.map_err(|_| EngineError::Refused {
            method: METHOD,
            code: 0,
            message: String::new(),
        })?;
        Ok(server)
    }

    /// The models that can be chosen.
    ///
    /// # Errors
    ///
    /// Fails when the process is gone or does not answer.
    pub async fn models(&self) -> Result<Vec<ModelOffer>, EngineError> {
        let mut models = Vec::new();
        let mut cursor = None;
        for _ in 0..MODEL_PAGES {
            let params = ModelsParams { cursor };
            let page: ModelsPage = self.shared.call("model/list", &params).await?;
            let shown = page.data.into_iter().filter(|model| !model.hidden);
            models.extend(shown.map(Model::offer));
            cursor = page.next_cursor;
            if cursor.is_none() {
                break;
            }
        }
        mark_older(&mut models);
        Ok(models)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ApiKeyLogin<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    api_key: &'a str,
}

#[derive(Serialize)]
struct ModelsParams {
    #[serde(skip_serializing_if = "Option::is_none")]
    cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ModelsPage {
    data: Vec<Model>,
    #[serde(default)]
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Model {
    model: String,
    #[serde(default)]
    hidden: bool,
    #[serde(default)]
    display_name: Option<String>,
    #[serde(default)]
    supported_reasoning_efforts: Vec<Reasoning>,
    #[serde(default)]
    default_reasoning_effort: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Reasoning {
    reasoning_effort: String,
}

impl Model {
    fn offer(self) -> ModelOffer {
        let efforts = self.supported_reasoning_efforts.into_iter();
        ModelOffer {
            name: spaced(self.display_name.unwrap_or_else(|| self.model.clone())),
            id: self.model,
            older: false,
            efforts: efforts.map(|one| one.reasoning_effort).collect(),
            default_effort: self.default_reasoning_effort,
        }
    }
}

/// `GPT-6.2-Sol` is written `GPT-6.2 Sol`, as the person reads it.
fn spaced(name: String) -> String {
    match name.rsplit_once('-') {
        Some((before, after))
            if after.starts_with(char::is_uppercase)
                && before.ends_with(|last: char| last.is_ascii_digit()) =>
        {
            format!("{before} {after}")
        }
        _ => name,
    }
}

/// The tool does not say which are of today: of each family (`sol` in `gpt-6.2-sol`) that is the
/// newest version, and the others are older ones.
fn mark_older(models: &mut [ModelOffer]) {
    let newest: Vec<bool> = models
        .iter()
        .map(|model| {
            family(&model.id).is_some_and(|(name, version)| {
                models
                    .iter()
                    .filter_map(|other| family(&other.id))
                    .any(|(other, newer)| other == name && newer > version)
            })
        })
        .collect();
    for (model, older) in models.iter_mut().zip(newest) {
        model.older = older;
    }
}

/// The family and the version of a model, when its name tells them.
fn family(id: &str) -> Option<(&str, Vec<u32>)> {
    let mut parts = id.split('-');
    let version = parts.find(|part| part.starts_with(|first: char| first.is_ascii_digit()))?;
    let name = id.split_once(version)?.1.strip_prefix('-')?;
    let version = version.split('.').map(str::parse).collect::<Result<_, _>>();
    Some((name, version.ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer(id: &str, name: &str) -> ModelOffer {
        ModelOffer {
            id: id.to_owned(),
            name: spaced(name.to_owned()),
            older: false,
            efforts: Vec::new(),
            default_effort: None,
        }
    }

    #[test]
    fn the_newest_of_each_family_is_of_today() {
        let mut models = [
            offer("gpt-6.3-astra", "GPT-6.3-Astra"),
            offer("gpt-6.2-astra", "GPT-6.2-Astra"),
            offer("gpt-6.2-sol", "GPT-6.2-Sol"),
            offer("gpt-6-sol", "GPT-6-Sol"),
            offer("gpt-6-luna", "GPT-6-Luna"),
            offer("gpt-5.6-luna", "GPT-5.6-Luna"),
            offer("fake-codex", "fake-codex"),
        ];

        mark_older(&mut models);

        let older: Vec<_> = models
            .iter()
            .filter(|one| one.older)
            .map(|one| &one.id)
            .collect();
        assert_eq!(older, ["gpt-6.2-astra", "gpt-6-sol", "gpt-5.6-luna"]);
        assert_eq!(models[2].name, "GPT-6.2 Sol");
        assert_eq!(models[6].name, "fake-codex");
    }
}
