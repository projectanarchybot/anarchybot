//! The door of the account as the browser sees it: the ticket it arrives with, and then asking,
//! again and again, how it stands.

use std::{net::IpAddr, sync::Arc, time::Instant};

use anarchy_core::now;
use axum::{
    Json,
    http::{HeaderMap, StatusCode, header},
    response::{AppendHeaders, IntoResponse, Redirect, Response},
};
use serde::Serialize;
use tokio::time::sleep;

use super::{Arriving, Waits, changed, door::WAITS};
use crate::{
    App,
    access::{self, Place},
    entry::{CLOSED, failed},
};

/// What the page shows who is at the door.
#[derive(Serialize)]
struct Standing {
    door: &'static str,
    arrival: &'static str,
    /// What the person calls this computer.
    computer: String,
    site: String,
}

fn cookie(app: &App, token: &str, seconds: u64) -> String {
    let name = access::arrival_name(&app.core);
    format!("{name}={token}; HttpOnly; Secure; SameSite=Strict; Path=/; Max-Age={seconds}")
}

/// Spends the ticket and has the browser wait. Whatever comes of it, the page says how it stands.
pub(crate) fn arrive(app: &App, headers: &HeaderMap, from: IpAddr, ticket: &str) -> Response {
    let Some(ticket) = app.anywhere.ticket(ticket) else {
        return Redirect::to("/").into_response();
    };
    let tokens = access::random_hex::<16>().and_then(|id| Ok((id, access::random_hex::<32>()?)));
    let (id, token) = match tokens {
        Ok(tokens) => tokens,
        Err(error) => return failed(error.as_ref()),
    };
    let arriving = Arriving {
        id,
        key: access::hash(&token),
        from,
        device: access::described(headers),
        at: now(),
    };
    if !app.anywhere.door.arrive(ticket, arriving, Instant::now()) {
        return Redirect::to("/").into_response();
    }
    let held = cookie(app, &token, WAITS.as_secs());
    ([(header::SET_COOKIE, held)], Redirect::to("/")).into_response()
}

/// The keys of who waits that the browser holds.
fn keys(app: &App, headers: &HeaderMap) -> Vec<[u8; 32]> {
    let name = access::arrival_name(&app.core);
    access::cookies(headers, &name).map(access::hash).collect()
}

/// The browser asking, when it is waiting at the door.
pub(crate) fn waiting(app: &App, headers: &HeaderMap) -> Option<[u8; 32]> {
    let now = Instant::now();
    let mut keys = keys(app, headers).into_iter();
    keys.find(|key| app.anywhere.door.holds(key, now))
}

/// Who waited got in with a code.
pub(crate) fn got_in(app: &App, key: &[u8; 32]) {
    app.anywhere.door.leave(key, Instant::now());
    changed(app);
}

pub(crate) fn guessed(app: &App, key: &[u8; 32]) {
    app.anywhere.door.wrong(key, Instant::now());
    changed(app);
}

/// Tells the person again once the wait is over, or the question would stay on their screen.
fn forgotten(app: &Arc<App>) {
    let told = Arc::clone(app);
    let later = async move {
        sleep(WAITS).await;
        changed(&told);
    };
    app.tasks
        .spawn(app.stop.clone().run_until_cancelled_owned(later));
}

/// Lets in who the person said is them, and says how the others stand.
pub(crate) async fn stands(app: &Arc<App>, at: &Place, headers: &HeaderMap) -> Response {
    let Some((computer, site)) = app.anywhere.greeting() else {
        return CLOSED.into_response();
    };
    let mut arrival = "none";
    for key in keys(app, headers) {
        match app.anywhere.door.ask(&key, Instant::now()) {
            Waits::Not => continue,
            Waits::Still { first } => {
                // Now that someone is there to answer, the person is asked.
                if first {
                    changed(app);
                    app.core.someone_waits(WAITS);
                    forgotten(app);
                }
                arrival = "waiting";
            }
            Waits::Refused => arrival = "refused",
            Waits::LetIn => {
                return match access::admit(app, headers, at).await {
                    Ok(session) => (
                        StatusCode::NO_CONTENT,
                        AppendHeaders([
                            (header::SET_COOKIE, session),
                            (header::SET_COOKIE, cookie(app, "", 0)),
                        ]),
                    )
                        .into_response(),
                    Err(error) => failed(error.as_ref()),
                };
            }
        }
        break;
    }
    let standing = Standing {
        door: "account",
        arrival,
        computer,
        site,
    };
    (StatusCode::UNAUTHORIZED, Json(standing)).into_response()
}
