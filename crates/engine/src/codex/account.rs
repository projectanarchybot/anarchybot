//! What a Codex process says about its models, and the key it may be given.

use serde::{Deserialize, Serialize, de::IgnoredAny};

use super::CodexServer;
use crate::{EngineError, Launch};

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
    pub async fn models(&self) -> Result<Vec<String>, EngineError> {
        let mut models = Vec::new();
        let mut cursor = None;
        for _ in 0..MODEL_PAGES {
            let params = ModelsParams { cursor };
            let page: ModelsPage = self.shared.call("model/list", &params).await?;
            let shown = page.data.into_iter().filter(|model| !model.hidden);
            models.extend(shown.map(|model| model.model));
            cursor = page.next_cursor;
            if cursor.is_none() {
                break;
            }
        }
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
struct Model {
    model: String,
    #[serde(default)]
    hidden: bool,
}
