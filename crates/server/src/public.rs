//! The page of a link, for whoever has it: its own routes, with no cookie, no live channel and
//! nothing else of the program.

use std::{collections::HashMap, sync::Arc, time::Instant};

use anarchy_core::{CoreError, Secret, Visit};
use anarchy_store::StoreError;
use axum::{
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;

use crate::{App, entry, files, lockout::Lockout};

pub(crate) const PUBLIC: &str = "/p";
/// The screen of a link, built apart from that of the program.
const SCREEN: &str = "share.html";
/// Pictures come inside the copy of the page; nothing else comes from anywhere but here.
const POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'self'; font-src 'self'; \
     img-src data:; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

/// Wrong passwords of each link. Held while one is looked at, so that guesses wait in line and
/// never take more than one processor.
pub(crate) type Guesses = tokio::sync::Mutex<HashMap<String, Lockout>>;

#[derive(Deserialize)]
struct Typed {
    password: Option<Secret>,
}

/// The screen, which says nothing of whether the link is good.
pub(crate) async fn screen(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    if app.access.web_address().is_none() {
        return StatusCode::NOT_FOUND.into_response();
    }
    closed(files::named(&app, SCREEN, &headers).await, POLICY)
}

/// The copy of the page, asked for by its screen.
pub(crate) async fn open(
    State(app): State<Arc<App>>,
    Path(token): Path<String>,
    body: Bytes,
) -> Response {
    if app.access.web_address().is_none() {
        return StatusCode::NOT_FOUND.into_response();
    }
    let Ok(Typed { password }) = serde_json::from_slice(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let response = match visit(&app, &token, password).await {
        Ok(response) => response,
        Err(CoreError::Store(StoreError::NotFound(_))) => StatusCode::NOT_FOUND.into_response(),
        Err(error) => entry::failed(&error),
    };
    closed(response, POLICY)
}

async fn visit(app: &App, token: &str, password: Option<Secret>) -> Result<Response, CoreError> {
    let kept = app.core.link_of(token).await?;
    let typed = password.is_some();
    let mut guesses = app.guesses.lock().await;
    let lockout = guesses.entry(kept.clone()).or_default();
    let now = Instant::now();
    if typed && let Some(wait) = lockout.wait(now) {
        let seconds = wait.as_secs() + u64::from(wait.subsec_nanos() > 0);
        let headers = [(header::RETRY_AFTER, seconds.to_string())];
        return Ok((StatusCode::TOO_MANY_REQUESTS, headers).into_response());
    }
    Ok(match app.core.visit(kept, password).await? {
        Visit::Page(copy) => {
            let headers = [(header::CONTENT_TYPE, "application/json")];
            (headers, copy).into_response()
        }
        Visit::Asks => StatusCode::UNAUTHORIZED.into_response(),
        Visit::Wrong => {
            lockout.wrong(now);
            StatusCode::FORBIDDEN.into_response()
        }
    })
}

/// Kept by nobody, listed by no searcher, and held to a strict policy.
pub(crate) fn closed(mut response: Response, policy: &'static str) -> Response {
    let headers = response.headers_mut();
    for (name, value) in [
        (header::CONTENT_SECURITY_POLICY, policy),
        (header::CACHE_CONTROL, "no-store"),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    headers.insert(
        "x-robots-tag",
        HeaderValue::from_static("noindex, nofollow"),
    );
    response
}
