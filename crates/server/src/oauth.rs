//! The browser side of signing in to a connector: the way out, the way back, and the document
//! about this program that some servers read.

use std::sync::Arc;

use anarchy_core::{
    CoreError, Holder, LinkOutcome, Returned, SignInStep, TypedClient, Who, client_document,
};
use anarchy_store::{BrowserId, ConnectorId, Language};
use axum::{
    Extension,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, Uri, header},
    response::{IntoResponse, Redirect, Response},
};
use serde::Deserialize;

use crate::{
    App,
    access::{self, Place},
    wire::{ClientTyped, LinkedNext, SignInNext},
};

pub(crate) const GO: &str = "/oauth/go";
/// How much of a state names its cookie, so that two sign-ins do not take the place of each other.
const NAMED_BY: usize = 16;
/// As long as a sign-in is waited for.
const COOKIE_SECONDS: u32 = 600;
/// A page of its own words, with nothing from anywhere else.
const PAGE_POLICY: &str = "default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; \
                           form-action 'none'; frame-ancestors 'none'";
/// A sign-in that finished closes its tab by itself, where the browser lets a page do that.
const CLOSES: &str = "<script>close()</script>";
/// The one script that page may run: `close()`, named by its hash.
const DONE_POLICY: &str = "default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; \
                           form-action 'none'; frame-ancestors 'none'; script-src 'sha256-GFdus4tIg4GNX0lWNkkH/vMcNIl1NG7q7TWRqw2H0bM='";

pub(crate) async fn begin(
    app: &App,
    id: ConnectorId,
    browser: BrowserId,
    origin: &str,
    client: Option<ClientTyped>,
) -> Result<SignInNext, CoreError> {
    let client = client.map(|client| TypedClient {
        id: client.id,
        secret: client.secret,
    });
    let step = app.core.begin_sign_in(id, browser, origin, client).await?;
    Ok(match step {
        SignInStep::Visit { state, host } => SignInNext::Visit {
            path: way_out(&state),
            host,
        },
        SignInStep::NeedsClient { redirect } => SignInNext::Client { redirect },
        SignInStep::AtTheComputer => SignInNext::AtTheComputer {
            at_the_computer: true,
        },
    })
}

fn way_out(state: &str) -> String {
    format!("{GO}?state={state}")
}

pub(crate) fn linked(outcome: LinkOutcome) -> LinkedNext {
    match outcome {
        LinkOutcome::Ready { id } => LinkedNext::Ready { id },
        LinkOutcome::Visit { id, state, host } => LinkedNext::Visit {
            id,
            path: way_out(&state),
            host,
        },
        LinkOutcome::Unwelcome => LinkedNext::Unwelcome,
        LinkOutcome::AtTheComputer => LinkedNext::AtTheComputer,
    }
}

fn cookie_name(state: &str) -> String {
    let named: String = state.chars().take(NAMED_BY).collect();
    format!("anarchy-oauth-{named}")
}

#[derive(Deserialize)]
pub(crate) struct Going {
    state: String,
}

/// Sends the browser that began a sign-in to the authorization server, with a value to bring back.
/// `Lax` is what lets it come back from another site.
pub(crate) async fn go(
    State(app): State<Arc<App>>,
    Extension(Who { browser, .. }): Extension<Who>,
    Extension(at): Extension<Place>,
    headers: HeaderMap,
    Query(Going { state }): Query<Going>,
) -> Response {
    let Some((url, nonce)) = app.core.sign_in_page(&state, &browser) else {
        return page(&headers, false);
    };
    let secure = if at.origin.starts_with("https:") {
        "; Secure"
    } else {
        ""
    };
    let name = cookie_name(&state);
    let cookie = format!(
        "{name}={nonce}; HttpOnly; SameSite=Lax; Path=/oauth; Max-Age={COOKIE_SECONDS}{secure}"
    );
    ([(header::SET_COOKIE, cookie)], Redirect::to(&url)).into_response()
}

/// Where the authorization server sends the browser back. Nothing of the address is logged.
pub(crate) async fn returned(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    uri: Uri,
) -> Response {
    let Some(returned) = uri.query().and_then(Returned::read) else {
        return page(&headers, false);
    };
    let name = cookie_name(returned.state());
    let nonce = access::cookies(&headers, &name).next();
    let Some(nonce) = nonce else {
        return page(&headers, false);
    };
    let finished = app
        .core
        .finish_sign_in(returned, Holder::Nonce(nonce))
        .await;
    if let Err(error) = &finished {
        tracing::warn!(
            error = error as &dyn std::error::Error,
            "a sign-in did not finish"
        );
    }
    page(&headers, finished.is_ok())
}

#[derive(Deserialize)]
pub(crate) struct Yes {
    code: Option<String>,
}

/// Where OpenRouter sends the browser back after a yes. The session is not sent from another site:
/// only whoever started the sign-in knows the word in the address, which is used once. Nothing of
/// it is logged.
pub(crate) async fn openrouter(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Path(state): Path<String>,
    Query(Yes { code }): Query<Yes>,
) -> Response {
    let Some(code) = code else {
        return page(&headers, false);
    };
    let finished = app.core.finish_ai_entry(&state, &code).await;
    let done = matches!(finished, Ok(Ok(())));
    if !done {
        tracing::warn!("a sign-in did not finish");
    }
    page(&headers, done)
}

/// The metadata of this program as a client, where a server that takes one can read it.
pub(crate) async fn client(State(app): State<Arc<App>>) -> Response {
    let web = app.access.web_address();
    let Some(address) = web.filter(|address| address.starts_with("https:")) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let kind = [(header::CONTENT_TYPE, "application/json")];
    (kind, client_document(&address).to_string()).into_response()
}

/// What the tab of the sign-in ends on.
fn page(headers: &HeaderMap, done: bool) -> Response {
    let asked = headers
        .get(header::ACCEPT_LANGUAGE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    let language = if asked.starts_with("pt") {
        Language::Pt
    } else if asked.starts_with("es") {
        Language::Es
    } else {
        Language::En
    };
    let (title, text) = if done {
        language.pick(
            ("Conectado", "Pode fechar esta aba."),
            ("Conectado", "Puedes cerrar esta pestaña."),
            ("Signed in", "You may close this tab."),
        )
    } else {
        language.pick(
            (
                "A entrada não terminou",
                "Feche esta aba e tente de novo nas configurações.",
            ),
            (
                "No se terminó de entrar",
                "Cierra esta pestaña e inténtalo otra vez en los ajustes.",
            ),
            (
                "The sign-in did not finish",
                "Close this tab and try again in the settings.",
            ),
        )
    };
    let language = language.pick("pt-BR", "es", "en");
    let (closes, policy) = if done {
        (CLOSES, DONE_POLICY)
    } else {
        ("", PAGE_POLICY)
    };
    let body = format!(
        "<!doctype html><html lang=\"{language}\"><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width\"><title>{title}</title>\
         <style>:root{{color-scheme:light dark}}body{{font:16px system-ui;display:grid;\
         place-content:center;min-height:100vh;margin:0;padding:24px;text-align:center}}</style>\
         <main><h1>{title}</h1><p>{text}</p></main>{closes}</html>"
    );
    let status = if done {
        StatusCode::OK
    } else {
        StatusCode::BAD_REQUEST
    };
    let headers = [
        (header::CONTENT_TYPE, "text/html; charset=utf-8"),
        (header::CONTENT_SECURITY_POLICY, policy),
        (header::CACHE_CONTROL, "no-store"),
    ];
    (status, headers, body).into_response()
}
