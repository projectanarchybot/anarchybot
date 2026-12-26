//! What outside services ask with a secret alone: calls to the routines, subscriptions to the
//! calendar of a person and what WhatsApp sends. What can be refused without reading anything is
//! refused before it.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use anarchy_core::{CoreError, Proof};
use axum::{
    body::{Body, Bytes, to_bytes},
    extract::{Path, Query, Request, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use tokio::time::timeout;

use crate::App;

const LARGEST_BODY: usize = 64 * 1024;
/// What WhatsApp tells at once of several messages.
const LARGEST_NOTIFICATION: usize = 256 * 1024;
/// How long a caller has to send its body.
const BODY_WITHIN: Duration = Duration::from_secs(10);
pub(crate) const CALLS_A_MINUTE: u32 = 30;
/// The names services give to the id of one delivery, which they repeat when they try again.
const DELIVERY_IDS: [&str; 3] = ["idempotency-key", "webhook-id", "x-github-delivery"];
const SIGNATURES: [&str; 2] = ["x-signature-256", "x-hub-signature-256"];

/// Counts one more use of the address told apart by `id`, or answers that there were too many.
pub(crate) fn limited(app: &App, id: &str) -> Result<(), Response> {
    app.calls.admit(id, Instant::now()).map_err(|wait| {
        let headers = [(header::RETRY_AFTER, (wait.as_secs() + 1).to_string())];
        (StatusCode::TOO_MANY_REQUESTS, headers).into_response()
    })
}

/// `GET /feed/<secret>.ics`: the things with a date of one person.
pub(crate) async fn feed(State(app): State<Arc<App>>, Path(file): Path<String>) -> Response {
    let Some(secret) = file.strip_suffix(".ics") else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if let Err(refusal) = limited(&app, secret) {
        return refusal;
    }
    match app.core.calendar_feed(secret).await {
        Ok(Some(calendar)) => {
            let kind = [(header::CONTENT_TYPE, "text/calendar; charset=utf-8")];
            (kind, calendar).into_response()
        }
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(error) => {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                "a subscription failed"
            );
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// `POST /call/<id>`: answered as soon as the agent is in line.
pub(crate) async fn call(
    State(app): State<Arc<App>>,
    Path(id): Path<String>,
    request: Request,
) -> Response {
    if let Err(refusal) = limited(&app, &id) {
        return refusal;
    }
    let (parts, body) = request.into_parts();
    let text = |name: &str| parts.headers.get(name)?.to_str().ok();
    let declared = text(header::CONTENT_LENGTH.as_str()).and_then(|length| length.parse().ok());
    if declared.is_some_and(|length: usize| length > LARGEST_BODY) {
        return StatusCode::PAYLOAD_TOO_LARGE.into_response();
    }
    let Some(proof) = proof(&parts.headers) else {
        if let Ok(id) = id.parse() {
            let noted = app.core.called_without_proof(id).await;
            if let Err(error) = noted {
                return answered(Err(error), StatusCode::ACCEPTED);
            }
        }
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let body = match bounded(body, LARGEST_BODY).await {
        Ok(body) => body,
        Err(refusal) => return refusal.into_response(),
    };
    let delivery = DELIVERY_IDS.iter().find_map(|name| text(name));
    let done = app.core.call(id.parse().ok(), proof, &body, delivery).await;
    answered(done, StatusCode::ACCEPTED)
}

/// What WhatsApp asks when the address is typed there.
#[derive(Deserialize)]
pub(crate) struct Check {
    #[serde(rename = "hub.mode")]
    mode: String,
    #[serde(rename = "hub.verify_token")]
    word: String,
    #[serde(rename = "hub.challenge")]
    challenge: String,
}

/// `GET /whatsapp`: the word given back proves who typed the address.
pub(crate) async fn whatsapp_check(
    State(app): State<Arc<App>>,
    Query(check): Query<Check>,
) -> Response {
    let Check {
        mode,
        word,
        challenge,
    } = check;
    match app.core.whatsapp_check(&mode, &word, &challenge).await {
        Ok(challenge) => challenge.into_response(),
        Err(error) => answered(Err(error), StatusCode::OK),
    }
}

/// `POST /whatsapp`: what was written to the number, signed over its bytes.
pub(crate) async fn whatsapp(State(app): State<Arc<App>>, request: Request) -> Response {
    let (parts, body) = request.into_parts();
    let signature = parts.headers.get(SIGNATURES[1]);
    let Some(signature) = signature.and_then(|value| value.to_str().ok()) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let body = match bounded(body, LARGEST_NOTIFICATION).await {
        Ok(body) => body,
        Err(refusal) => return refusal.into_response(),
    };
    let done = app.core.whatsapp_notified(signature, &body).await;
    answered(done, StatusCode::OK)
}

/// The body of a request, when it is not too large nor too slow to come.
async fn bounded(body: Body, largest: usize) -> Result<Bytes, StatusCode> {
    match timeout(BODY_WITHIN, to_bytes(body, largest)).await {
        Ok(Ok(body)) => Ok(body),
        Ok(Err(_)) => Err(StatusCode::PAYLOAD_TOO_LARGE),
        Err(_) => Err(StatusCode::REQUEST_TIMEOUT),
    }
}

fn answered(done: Result<(), CoreError>, accepted: StatusCode) -> Response {
    match done {
        Ok(()) => accepted,
        Err(CoreError::Denied) => StatusCode::UNAUTHORIZED,
        Err(CoreError::Busy) => StatusCode::CONFLICT,
        Err(error) => {
            tracing::error!(error = &error as &dyn std::error::Error, "a call failed");
            StatusCode::INTERNAL_SERVER_ERROR
        }
    }
    .into_response()
}

/// The secret as a bearer, or a signature of the body with it.
fn proof(headers: &HeaderMap) -> Option<Proof<'_>> {
    let text = |name: &str| headers.get(name)?.to_str().ok();
    let bearer = text(header::AUTHORIZATION.as_str())
        .and_then(|value| value.strip_prefix("Bearer "))
        .map(Proof::Secret);
    bearer.or_else(|| {
        let signature = SIGNATURES.iter().find_map(|name| text(name))?;
        signature.strip_prefix("sha256=").map(Proof::Signature)
    })
}
