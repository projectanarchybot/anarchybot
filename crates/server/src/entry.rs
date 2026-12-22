//! Entering: by the link the server printed, or by typing its code.

use std::{sync::Arc, time::Instant};

use axum::{
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode, Uri, header},
    response::{IntoResponse, Redirect, Response},
};
use serde::Deserialize;

use crate::{
    App,
    access::{self, Attempt},
};

pub(crate) const CLOSED: (StatusCode, &str) = (
    StatusCode::UNAUTHORIZED,
    "Open the link the server printed when it started.",
);

#[derive(Deserialize)]
struct Typed {
    code: String,
}

/// Follows the printed link.
pub(crate) async fn enter(State(app): State<Arc<App>>, uri: Uri, headers: HeaderMap) -> Response {
    if !app.access.is_link(uri.query()) {
        return CLOSED.into_response();
    }
    match access::browser(&app.core, &headers).await {
        // Opening the link again adds nothing.
        Ok(Some(_)) => Redirect::to("/").into_response(),
        Ok(None) => match access::admit(&app, &headers).await {
            Ok(cookie) => ([(header::SET_COOKIE, cookie)], Redirect::to("/")).into_response(),
            Err(error) => failed(error.as_ref()),
        },
        Err(error) => failed(&error),
    }
}

/// Whether the browser is in.
pub(crate) async fn session(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    match access::browser(&app.core, &headers).await {
        Ok(Some(_)) => StatusCode::NO_CONTENT.into_response(),
        Ok(None) => CLOSED.into_response(),
        Err(error) => failed(&error),
    }
}

/// Enters with the code of this run.
pub(crate) async fn sign_in(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    // A page of another site cannot send this type without asking first, and is never allowed to.
    let is_json = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok()?.split(';').next())
        .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("application/json"));
    if !is_json {
        return StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response();
    }
    let Ok(Typed { code }) = serde_json::from_slice(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    match app.access.try_code(&code, Instant::now()) {
        Attempt::Accepted => match access::admit(&app, &headers).await {
            Ok(cookie) => (StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response(),
            Err(error) => failed(error.as_ref()),
        },
        // Only asked for the terminal: entering takes whichever code there is.
        Attempt::Wrong | Attempt::Shown => StatusCode::UNAUTHORIZED.into_response(),
        Attempt::Locked(wait) => {
            let seconds = wait.as_secs() + u64::from(wait.subsec_nanos() > 0);
            let headers = [(header::RETRY_AFTER, seconds.to_string())];
            (StatusCode::TOO_MANY_REQUESTS, headers).into_response()
        }
    }
}

/// Whether the server can do its work: it runs and its data can be read.
pub(crate) async fn health(State(app): State<Arc<App>>) -> StatusCode {
    match app.core.projects().await {
        Ok(_) => StatusCode::NO_CONTENT,
        Err(error) => {
            tracing::error!(error = &error as &dyn std::error::Error, "not healthy");
            StatusCode::SERVICE_UNAVAILABLE
        }
    }
}

pub(crate) fn failed(error: &(dyn std::error::Error + 'static)) -> Response {
    tracing::error!(error, "could not let a browser in");
    StatusCode::INTERNAL_SERVER_ERROR.into_response()
}
