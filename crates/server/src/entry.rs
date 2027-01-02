//! Entering: by a link of the server, by its account, or with a code or an invitation sent in.

use std::{net::SocketAddr, sync::Arc, time::Instant};

use anarchy_core::{CoreError, Opened};
use anarchy_store::EntryKind;
use axum::{
    Extension, Json,
    body::Bytes,
    extract::{ConnectInfo, State},
    http::{HeaderMap, StatusCode, Uri, header},
    response::{IntoResponse, Redirect, Response},
};
use serde::{Deserialize, Serialize};

use crate::{
    App,
    access::{self, Attempt, Place},
    anywhere::entering,
    house, links, record,
};

/// Says how the certificate of the program's own HTTPS is, for whoever watches over the server.
pub(crate) const CERTIFICATE: &str = "x-certificate";

pub(crate) const CLOSED: (StatusCode, &str) = (
    StatusCode::UNAUTHORIZED,
    "Open the link the server printed when it started.",
);

#[derive(Deserialize)]
#[serde(untagged)]
enum Typed {
    Code {
        code: String,
    },
    /// The link of an invitation, with the name of whoever opened it.
    Invite {
        invite: String,
        name: String,
    },
}

/// Follows the printed link, one made to bring another device in, one made beside the server, or
/// the ticket of the account.
pub(crate) async fn enter(
    State(app): State<Arc<App>>,
    Extension(at): Extension<Place>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    uri: Uri,
    headers: HeaderMap,
) -> Response {
    let ticket = uri.query().and_then(|query| query.strip_prefix("ticket="));
    if let Some(ticket) = ticket.filter(|_| at.anywhere) {
        return entering::arrive(&app, &headers, peer.ip(), ticket);
    }
    if let Some(link) = uri.query().and_then(|query| query.strip_prefix("visit=")) {
        return visit(&app, &at, &headers, link).await;
    }
    let good = app.access.is_link(uri.query())
        || app.access.spend_pair(uri.query(), Instant::now())
        || links::spend(&app.links, uri.query());
    if !good {
        return CLOSED.into_response();
    }
    match access::who(&app, &headers, &at).await {
        // Opening the link again adds nothing.
        Ok(Some(_)) => Redirect::to("/").into_response(),
        Ok(None) => match access::admit(&app, &headers, &at).await {
            Ok((_, cookie)) => ([(header::SET_COOKIE, cookie)], Redirect::to("/")).into_response(),
            Err(error) => failed(error.as_ref()),
        },
        Err(error) => failed(&error),
    }
}

/// A page of another site cannot send this type without asking first, and is never allowed to.
fn is_json(headers: &HeaderMap) -> bool {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok()?.split(';').next())
        .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("application/json"))
}

#[derive(Deserialize)]
struct Brought {
    ticket: String,
}

/// The ticket of the account as an app sends it, in the body and not in an address.
pub(crate) async fn enter_app(
    State(app): State<Arc<App>>,
    Extension(at): Extension<Place>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !at.anywhere {
        return StatusCode::NOT_FOUND.into_response();
    }
    if !is_json(&headers) {
        return StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response();
    }
    let Ok(Brought { ticket }) = serde_json::from_slice(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    entering::arrive_app(&app, &at, &headers, peer.ip(), &ticket).await
}

/// Follows the link of a visit. Whoever is already in stays who they are, and nothing is spent.
async fn visit(app: &App, at: &Place, headers: &HeaderMap, link: &str) -> Response {
    match access::who(app, headers, at).await {
        Ok(Some(_)) => return Redirect::to("/").into_response(),
        Ok(None) => {}
        Err(error) => return failed(&error),
    }
    let cookie = match access::visit(app, at, link) {
        Ok(Some(cookie)) => cookie,
        Ok(None) => return CLOSED.into_response(),
        Err(error) => return failed(error.as_ref()),
    };
    // Nobody is let in without the house being able to see that they were.
    match app.core.keep_help("helpEntered").await {
        Ok(()) => ([(header::SET_COOKIE, cookie)], Redirect::to("/")).into_response(),
        Err(error) => failed(&error),
    }
}

/// What the page of an address of the server shows who is not in.
#[derive(Serialize)]
struct AtHome {
    door: &'static str,
    /// The server is in an account.
    joined: bool,
    /// From a browser of the computer of the server.
    here: bool,
    /// Where that account is entered, once the site of the accounts has answered.
    #[serde(skip_serializing_if = "Option::is_none")]
    site: Option<String>,
}

/// Whether the browser is in. Who is not learns here how the door stands.
pub(crate) async fn session(
    State(app): State<Arc<App>>,
    Extension(at): Extension<Place>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    match access::who(&app, &headers, &at).await {
        Ok(Some(_)) => return StatusCode::NO_CONTENT.into_response(),
        Ok(None) => {}
        Err(error) => return failed(&error),
    }
    // Who waits for a yes is told so, and nothing else.
    match access::waits_to_join(&app, &headers, &at).await {
        Ok(true) => StatusCode::ACCEPTED.into_response(),
        Ok(false) if at.anywhere => entering::stands(&app, &at, &headers).await,
        Ok(false) => {
            let door = AtHome {
                door: "home",
                joined: app.anywhere.name().is_some(),
                here: at.beside(&headers, peer.ip(), house::address()),
                site: app.anywhere.greeting().map(|(_, site)| site),
            };
            (StatusCode::UNAUTHORIZED, Json(door)).into_response()
        }
        Err(error) => failed(&error),
    }
}

/// Enters with the code of this run, or with an invitation.
pub(crate) async fn sign_in(
    State(app): State<Arc<App>>,
    Extension(at): Extension<Place>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !is_json(&headers) {
        return StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response();
    }
    let code = match serde_json::from_slice(&body) {
        Ok(Typed::Code { code }) => code,
        Ok(Typed::Invite { invite, name }) => {
            return accept(&app, &headers, &at, &invite, &name).await;
        }
        Err(_) => return StatusCode::BAD_REQUEST.into_response(),
    };
    // By the name of the account, only who came with a ticket may guess.
    let waiting = match at.anywhere {
        true => match entering::waiting(&app, &headers) {
            Some(key) => Some(key),
            None => return StatusCode::UNAUTHORIZED.into_response(),
        },
        false => None,
    };
    match app.access.try_code(&code, Instant::now(), at.anywhere) {
        Attempt::Accepted => match access::admit(&app, &headers, &at).await {
            Ok((browser, cookie)) => {
                if let Some(key) = waiting {
                    entering::got_in(&app, &headers, &key, browser);
                }
                (StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response()
            }
            Err(error) => failed(error.as_ref()),
        },
        Attempt::Wrong => {
            if let Some(key) = waiting {
                entering::guessed(&app, &key);
            }
            let (kind, device) = (EntryKind::WrongCode, access::described(&headers));
            record::turned_away(&app, kind, device, record::place(&at)).await;
            StatusCode::UNAUTHORIZED.into_response()
        }
        Attempt::Locked(wait) => {
            let (kind, device) = (EntryKind::WrongCode, access::described(&headers));
            record::turned_away(&app, kind, device, record::place(&at)).await;
            let seconds = wait.as_secs() + u64::from(wait.subsec_nanos() > 0);
            let headers = [(header::RETRY_AFTER, seconds.to_string())];
            (StatusCode::TOO_MANY_REQUESTS, headers).into_response()
        }
    }
}

/// Spends an invitation. Whoever is already in stays who they are, and nothing is spent. One
/// answer for a token that ended, was used or never was: 32 random bytes need no lockout.
async fn accept(app: &App, headers: &HeaderMap, at: &Place, invite: &str, name: &str) -> Response {
    match access::who(app, headers, at).await {
        Ok(Some(_)) => return StatusCode::CONFLICT.into_response(),
        Ok(None) => {}
        Err(error) => return failed(&error),
    }
    match access::join(app, headers, at, invite, name).await {
        Ok((Opened::In, Some(cookie))) => {
            (StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response()
        }
        Ok((Opened::Waiting, Some(cookie))) => {
            (StatusCode::ACCEPTED, [(header::SET_COOKIE, cookie)]).into_response()
        }
        // Somebody already waits at this link.
        Ok((Opened::Taken, _)) => StatusCode::LOCKED.into_response(),
        Ok(_) => StatusCode::UNAUTHORIZED.into_response(),
        Err(CoreError::Invalid(_)) => StatusCode::UNPROCESSABLE_ENTITY.into_response(),
        Err(error) => failed(&error),
    }
}

/// Whether the server can do its work: it runs and its data can be read.
pub(crate) async fn health(State(app): State<Arc<App>>) -> Response {
    let status = match app.core.projects().await {
        Ok(_) => StatusCode::NO_CONTENT,
        Err(error) => {
            tracing::error!(error = &error as &dyn std::error::Error, "not healthy");
            StatusCode::SERVICE_UNAVAILABLE
        }
    };
    // A certificate that is not renewed does not make the server unwell: a restart mends nothing.
    match &app.certificates {
        Some(certificates) => {
            (status, [(CERTIFICATE, certificates.report().to_string())]).into_response()
        }
        None => status.into_response(),
    }
}

pub(crate) fn failed(error: &(dyn std::error::Error + 'static)) -> Response {
    tracing::error!(error, "could not let a browser in");
    StatusCode::INTERNAL_SERVER_ERROR.into_response()
}
