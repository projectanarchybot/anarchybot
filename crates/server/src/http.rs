//! The door: what every request has to show, and what every answer carries.

use std::sync::Arc;

use anarchy_store::BrowserId;
use axum::{
    Extension, Router,
    extract::{DefaultBodyLimit, Request, State, WebSocketUpgrade},
    http::{HeaderValue, Method, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};

use crate::{
    App, access, connection, entry, files,
    wire::{Notice, frame},
};

/// The biggest frame a tab may send.
const LARGEST_FRAME: usize = 1024 * 1024;
/// The biggest body of a request: only a code is ever sent.
const LARGEST_BODY: usize = 1024;

/// The same file the screen is tested with.
const CONTENT_SECURITY_POLICY: &str =
    include_str!("../../../web/content-security-policy.txt").trim_ascii_end();

const ENTER: &str = "/enter";
const LIVE: &str = "/live";
const SESSION: &str = "/session";
pub(crate) const HEALTH: &str = "/health";

pub(crate) fn router(app: Arc<App>) -> Router {
    let sign_in = post(entry::sign_in).layer(DefaultBodyLimit::max(LARGEST_BODY));
    Router::new()
        .route(ENTER, get(entry::enter))
        .route(LIVE, get(live))
        .route(HEALTH, get(entry::health))
        .route(SESSION, sign_in.get(entry::session))
        .fallback(files::file)
        .layer(middleware::from_fn_with_state(Arc::clone(&app), guard))
        .with_state(app)
}

async fn guard(State(app): State<Arc<App>>, mut request: Request, next: Next) -> Response {
    let mut response = match admit(&app, &mut request).await {
        Ok(()) => next.run(request).await,
        Err(refusal) => refusal,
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

/// The page and its files are for anyone on this machine; the socket is only for who entered.
async fn admit(app: &App, request: &mut Request) -> Result<(), Response> {
    let refuse = |status: StatusCode, why: &'static str| Err((status, why).into_response());
    let path = request.uri().path();
    let entering = path == SESSION && *request.method() == Method::POST;
    if !(entering || matches!(*request.method(), Method::GET | Method::HEAD)) {
        return refuse(StatusCode::METHOD_NOT_ALLOWED, "Only reading is allowed.");
    }
    let live = path == LIVE;
    let headers = request.headers();
    let Some(here) = app.access.origin(headers) else {
        return refuse(StatusCode::FORBIDDEN, "Unknown host.");
    };
    // Browsers send cookies to sockets opened by any page, but always say which page it was.
    let from_here = headers
        .get(header::ORIGIN)
        .is_some_and(|origin| origin == here);
    if live {
        let browser = access::browser(&app.core, headers)
            .await
            .map_err(|error| entry::failed(&error))?;
        let Some(browser) = browser else {
            return Err(entry::CLOSED.into_response());
        };
        request.extensions_mut().insert(browser);
    }
    if (live || entering) && !from_here {
        return refuse(StatusCode::FORBIDDEN, "Unknown origin.");
    }
    Ok(())
}

async fn live(
    State(app): State<Arc<App>>,
    Extension(browser): Extension<BrowserId>,
    upgrade: WebSocketUpgrade,
) -> Response {
    let welcome = frame(&Notice::Welcome { run: &app.run });
    let Some((tab, inbox)) = app.hub.join(welcome, browser.clone()) else {
        return (StatusCode::SERVICE_UNAVAILABLE, "Too many tabs are open.").into_response();
    };
    let tracked = app.tasks.token();
    upgrade
        .max_message_size(LARGEST_FRAME)
        .max_frame_size(LARGEST_FRAME)
        .on_upgrade(move |socket| async move {
            connection::serve(app, socket, tab, inbox, browser).await;
            drop(tracked);
        })
}
