//! The models Claude Code says it has, and the levels of effort each takes.

use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};
use tokio::time::timeout;

use super::ask::Asker;
use crate::{EngineError, Launch, ModelOffer};

/// The one that stands for another of the list, which is there by its own name.
const DEFAULT: &str = "default";
/// The level above which the tool runs many helpers, where its account may.
const ULTRACODE: &str = "ultracode";
/// The level ultracode works at, which the model has to take.
const ULTRACODE_AT: &str = "xhigh";

/// Asks a process of its own, which is ended once it answered or after `limit`. Empty when the
/// tool says nothing of its models.
///
/// # Errors
///
/// Fails when the program cannot be started, or does not answer in time.
pub async fn account_models(
    launch: &Launch,
    limit: Duration,
) -> Result<Vec<ModelOffer>, EngineError> {
    let mut asker = Asker::start(launch)?;
    let answer =
        timeout(limit, models_of(&mut asker))
            .await
            .map_err(|_| EngineError::TimedOut {
                method: "initialize",
            })?;
    asker.end().await;
    answer
}

async fn models_of(asker: &mut Asker) -> Result<Vec<ModelOffer>, EngineError> {
    let said = asker.ask("initialize", json!({})).await?;
    let mut models = Vec::new();
    for listed in listed(&said) {
        let effort = listed
            .supports_effort
            .then_some(listed.supported_effort_levels);
        let mut model = ModelOffer {
            name: listed.display_name.unwrap_or_else(|| listed.value.clone()),
            id: listed.value,
            older: listed.overflow,
            efforts: effort.unwrap_or_default(),
            default_effort: None,
        };
        if !model.efforts.is_empty() {
            // Only of the model in use does the tool say which level is its own.
            if let Ok(applied) = applied_to(asker, &model.id).await {
                model.default_effort = applied["effort"].as_str().map(str::to_owned);
                let may = applied["ultracodeAvailable"].as_bool() == Some(true);
                if may && model.efforts.iter().any(|level| level == ULTRACODE_AT) {
                    model.efforts.push(ULTRACODE.to_owned());
                }
            }
        }
        models.push(model);
    }
    Ok(models)
}

/// What the tool applies once it was given this model.
async fn applied_to(asker: &mut Asker, model: &str) -> Result<Value, EngineError> {
    asker.ask("set_model", json!({"model": model})).await?;
    let mut settings = asker.ask("get_settings", json!({})).await?;
    Ok(settings["applied"].take())
}

/// Each is read on its own, so that one of a shape not known here does not hide the others.
fn listed(said: &Value) -> impl Iterator<Item = Listed> {
    said["models"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|model| Listed::deserialize(model).ok())
        .filter(|model| model.value != DEFAULT)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Listed {
    value: String,
    #[serde(default)]
    display_name: Option<String>,
    /// Set aside by the tool among the older ones.
    #[serde(default)]
    overflow: bool,
    #[serde(default)]
    supports_effort: bool,
    #[serde(default)]
    supported_effort_levels: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_list_and_leaves_the_one_that_stands_for_another() {
        let said = json!({"models": [
            {"value": "default", "displayName": "Default"},
            {"value": "opus", "displayName": "Opus 5.6", "supportsEffort": true,
                "supportedEffortLevels": ["low", "max"]},
            {"value": "claude-haiku-4-5", "overflow": true},
            {"nothing": true},
        ]});

        let read: Vec<_> = listed(&said).map(|one| (one.value, one.overflow)).collect();

        assert_eq!(
            read,
            [
                ("opus".to_owned(), false),
                ("claude-haiku-4-5".to_owned(), true)
            ]
        );
    }
}
