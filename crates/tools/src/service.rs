//! Asking a service of models whether it can be used: what it has, and which of the protocols of
//! OpenAI it speaks. The tool that runs its models speaks the Responses API, so one that has only
//! Chat Completions is reached through the translator.

use std::time::Duration;

use http_body_util::Full;
use hyper::{
    Method, Request, StatusCode, Uri,
    body::Bytes,
    header::{AUTHORIZATION, CONTENT_TYPE, HeaderValue},
};
use serde::Deserialize;
use tokio::time::timeout;

use crate::http::{Address, Http, read_body};

/// How long each question may take.
const LOOK: Duration = Duration::from_secs(10);
/// A list of models longer than this is not read.
const LARGEST: usize = 4 * 1024 * 1024;
const LONGEST_MODEL: usize = 100;
const MOST_MODELS: usize = 500;

/// What is wrong with a service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceProblem {
    /// The address does not answer.
    Unreachable,
    /// It sends the request somewhere else, where the conversation would go with it.
    Redirects,
    /// It refused the key, or wants one.
    Refused,
    /// It speaks neither the Responses API nor Chat Completions.
    NoResponses,
    /// It answers with an error of its own.
    Failing,
}

/// What a service was found to have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Service {
    /// None when it does not list them, for the person to type them.
    pub models: Vec<String>,
    /// It has no Responses API, only Chat Completions.
    pub chat_only: bool,
}

/// Asks a service which models it has, and which requests it takes.
///
/// Nothing is generated: what is asked is empty, which the service turns down.
///
/// # Errors
///
/// Fails when the service cannot be used.
pub async fn check_service(
    http: &Http,
    address: &Address,
    key: Option<&str>,
) -> Result<Service, ServiceProblem> {
    let models = address.join("models").ok_or(ServiceProblem::Unreachable)?;
    let (status, body) = ask(http, Method::GET, models, key, Bytes::new()).await?;
    let models = match status {
        StatusCode::OK => listed(&body),
        // Some have none to give.
        StatusCode::NOT_FOUND | StatusCode::METHOD_NOT_ALLOWED => Vec::new(),
        other => return Err(problem(other)),
    };
    let chat_only = !takes(http, address, "responses", key).await?;
    if chat_only && !takes(http, address, "chat/completions", key).await? {
        return Err(ServiceProblem::NoResponses);
    }
    Ok(Service { models, chat_only })
}

/// Whether requests are taken at a path of the service. An error says it cannot be used at all.
async fn takes(
    http: &Http,
    address: &Address,
    path: &str,
    key: Option<&str>,
) -> Result<bool, ServiceProblem> {
    let uri = address.join(path).ok_or(ServiceProblem::Unreachable)?;
    let (status, _) = ask(http, Method::POST, uri, key, Bytes::from_static(b"{}")).await?;
    match status {
        StatusCode::NOT_FOUND | StatusCode::METHOD_NOT_ALLOWED => Ok(false),
        status if status.is_redirection() || status.is_server_error() => Err(problem(status)),
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(ServiceProblem::Refused),
        _ => Ok(true),
    }
}

pub(crate) fn problem(status: StatusCode) -> ServiceProblem {
    match status {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => ServiceProblem::Refused,
        status if status.is_redirection() => ServiceProblem::Redirects,
        _ => ServiceProblem::Failing,
    }
}

pub(crate) async fn ask(
    http: &Http,
    method: Method,
    uri: Uri,
    key: Option<&str>,
    body: Bytes,
) -> Result<(StatusCode, Vec<u8>), ServiceProblem> {
    let mut request = Request::builder()
        .method(method)
        .uri(uri)
        .header(CONTENT_TYPE, "application/json");
    if let Some(key) = key {
        let mut value =
            HeaderValue::from_str(&format!("Bearer {key}")).map_err(|_| ServiceProblem::Refused)?;
        value.set_sensitive(true);
        request = request.header(AUTHORIZATION, value);
    }
    let request = request
        .body(Full::new(body))
        .map_err(|_| ServiceProblem::Unreachable)?;
    let answered = async {
        let response = http.send(request).await?;
        let status = response.status();
        let (body, _) = read_body(response.into_body(), LARGEST).await?;
        Ok::<_, crate::http::Unanswered>((status, body))
    };
    timeout(LOOK, answered)
        .await
        .ok()
        .and_then(Result::ok)
        .ok_or(ServiceProblem::Unreachable)
}

/// The names in a list of models, the ones that can be used.
fn listed(body: &[u8]) -> Vec<String> {
    #[derive(Deserialize)]
    struct Listed {
        data: Vec<Model>,
    }
    #[derive(Deserialize)]
    struct Model {
        id: String,
    }
    let listed: Option<Listed> = serde_json::from_slice(body).ok();
    let mut names: Vec<String> = listed
        .into_iter()
        .flat_map(|listed| listed.data)
        .map(|model| model.id)
        .filter(|name| usable_model(name))
        .take(MOST_MODELS)
        .collect();
    names.sort_unstable();
    names.dedup();
    names
}

/// Whether a model may be called this: what a tool can be told, and nothing it would read as an
/// option.
#[must_use]
pub fn usable_model(name: &str) -> bool {
    (1..=LONGEST_MODEL).contains(&name.len())
        && !name.starts_with('-')
        && !name.contains(|c: char| c.is_control() || c.is_whitespace())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_the_names_that_can_be_used() {
        let body = br#"{"object":"list","data":[{"id":"b:7b"},{"id":"a/x"},{"id":"-bad"},
            {"id":"two words"},{"id":"b:7b"}]}"#;

        assert_eq!(listed(body), ["a/x", "b:7b"]);
        assert!(listed(b"not json").is_empty());
    }
}
