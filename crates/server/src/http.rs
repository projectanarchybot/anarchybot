//! The door: what every request has to show, and what every answer carries.

use std::sync::Arc;

use axum::{
    Router,
    extract::{Request, State, WebSocketUpgrade},
    http::{HeaderValue, Method, StatusCode, Uri, header},
    middleware::{self, Next},
    response::{IntoResponse, Redirect, Response},
    routing::get,
};

use crate::{
    App, connection, files,
    wire::{Notice, frame},
};

/// The biggest frame a tab may send.
const LARGEST_FRAME: usize = 1024 * 1024;

/// The same file the screen is tested with.
const CONTENT_SECURITY_POLICY: &str =
    include_str!("../../../web/content-security-policy.txt").trim_ascii_end();

const ENTER: &str = "/enter";
const LIVE: &str = "/live";

pub(crate) fn router(app: Arc<App>) -> Router {
    Router::new()
        .route(ENTER, get(enter))
        .route(LIVE, get(live))
        .fallback(files::file)
        .layer(middleware::from_fn_with_state(Arc::clone(&app), guard))
        .with_state(app)
}

async fn guard(State(app): State<Arc<App>>, request: Request, next: Next) -> Response {
    let mut response = match refusal(&app, &request) {
        Some(refusal) => refusal.into_response(),
        None => next.run(request).await,
    };
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(CONTENT_SECURITY_POLICY),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers
        .entry(header::CACHE_CONTROL)
        .or_insert(HeaderValue::from_static("no-cache"));
    response
}

fn refusal(app: &App, request: &Request) -> Option<(StatusCode, &'static str)> {
    let headers = request.headers();
    let path = request.uri().path();
    if !matches!(*request.method(), Method::GET | Method::HEAD) {
        return Some((StatusCode::METHOD_NOT_ALLOWED, "Only reading is allowed."));
    }
    let Some(host) = app.access.host(headers) else {
        return Some((StatusCode::FORBIDDEN, "Unknown host."));
    };
    if path != ENTER && !app.access.has_cookie(headers) {
        return Some(CLOSED);
    }
    // Browsers send cookies to sockets opened by any page, but always say which page it was.
    let from_here = || {
        headers
            .get(header::ORIGIN)
            .and_then(|origin| origin.to_str().ok()?.strip_prefix("http://"))
            == Some(host)
    };
    (path == LIVE && !from_here()).then_some((StatusCode::FORBIDDEN, "Unknown origin."))
}

const CLOSED: (StatusCode, &str) = (
    StatusCode::UNAUTHORIZED,
    "Open the link the server printed when it started.",
);

async fn enter(State(app): State<Arc<App>>, uri: Uri) -> Response {
    match app.access.enter(uri.query()) {
        Some(cookie) => ([(header::SET_COOKIE, cookie)], Redirect::to("/")).into_response(),
        None => CLOSED.into_response(),
    }
}

async fn live(State(app): State<Arc<App>>, upgrade: WebSocketUpgrade) -> Response {
    let welcome = frame(&Notice::Welcome { run: &app.run });
    let Some((tab, inbox)) = app.hub.join(welcome) else {
        return (StatusCode::SERVICE_UNAVAILABLE, "Too many tabs are open.").into_response();
    };
    let tracked = app.tabs.token();
    upgrade
        .max_message_size(LARGEST_FRAME)
        .max_frame_size(LARGEST_FRAME)
        .on_upgrade(move |socket| async move {
            connection::serve(app, socket, tab, inbox).await;
            drop(tracked);
        })
}
