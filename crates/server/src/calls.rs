//! What outside services ask with a secret alone: calls to the routines and subscriptions to the
//! calendar of a person. What can be refused without reading anything is refused before it.

use std::{
    collections::hash_map::RandomState,
    hash::BuildHasher,
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use anarchy_core::{CoreError, Proof};
use axum::{
    body::to_bytes,
    extract::{Path, Request, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use tokio::time::timeout;

use crate::App;

const LARGEST_BODY: usize = 64 * 1024;
/// How long a caller has to send its body.
const BODY_WITHIN: Duration = Duration::from_secs(10);
const A_MINUTE: Duration = Duration::from_secs(60);
const CALLS_A_MINUTE: u32 = 30;
const COUNTS: usize = 256;
/// The names services give to the id of one delivery, which they repeat when they try again.
const DELIVERY_IDS: [&str; 3] = ["idempotency-key", "webhook-id", "x-github-delivery"];
const SIGNATURES: [&str; 2] = ["x-signature-256", "x-hub-signature-256"];

/// Counts the calls of each address. The counts are a fixed number, shared by hash: whoever makes
/// addresses up takes no more memory, and learns nothing about which exist.
#[derive(Debug)]
pub(crate) struct Limit {
    hasher: RandomState,
    counts: Mutex<[Option<(Instant, u32)>; COUNTS]>,
}

impl Default for Limit {
    fn default() -> Self {
        Self {
            hasher: RandomState::new(),
            counts: Mutex::new([None; COUNTS]),
        }
    }
}

impl Limit {
    /// Counts one more call, or says how long until there may be one.
    fn admit(&self, id: &str, now: Instant) -> Result<(), Duration> {
        let at = usize::try_from(self.hasher.hash_one(id) % COUNTS as u64).unwrap_or_default();
        // Nothing done under this lock can panic halfway.
        let mut counts = self.counts.lock().unwrap_or_else(PoisonError::into_inner);
        let (since, count) = counts[at]
            .filter(|(since, _)| now.duration_since(*since) < A_MINUTE)
            .unwrap_or((now, 0));
        if count >= CALLS_A_MINUTE {
            return Err(A_MINUTE - now.duration_since(since));
        }
        counts[at] = Some((since, count + 1));
        Ok(())
    }
}

/// Counts one more use of the address told apart by `id`, or answers that there were too many.
fn limited(app: &App, id: &str) -> Result<(), Response> {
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
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let body = match timeout(BODY_WITHIN, to_bytes(body, LARGEST_BODY)).await {
        Ok(Ok(body)) => body,
        Ok(Err(_)) => return StatusCode::PAYLOAD_TOO_LARGE.into_response(),
        Err(_) => return StatusCode::REQUEST_TIMEOUT.into_response(),
    };
    let delivery = DELIVERY_IDS.iter().find_map(|name| text(name));
    let done = app.core.call(id.parse().ok(), proof, &body, delivery).await;
    match done {
        Ok(()) => StatusCode::ACCEPTED,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thirty_a_minute_for_each_address() {
        let limit = Limit::default();
        let now = Instant::now();
        for _ in 0..CALLS_A_MINUTE {
            assert_eq!(limit.admit("one", now), Ok(()));
        }

        let later = now + Duration::from_secs(45);
        assert_eq!(limit.admit("one", later), Err(Duration::from_secs(15)));
        assert_eq!(limit.admit("one", now + A_MINUTE), Ok(()));
    }
}
