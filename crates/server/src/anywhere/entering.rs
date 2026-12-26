//! The door of the account as a browser or an app sees it: the ticket it arrives with, and then
//! asking, again and again, how it stands.

use std::{net::IpAddr, sync::Arc, time::Instant};

use anarchy_core::now;
use anarchy_store::BrowserId;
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
    /// Where on the site who waits asks for the e-mail, when the home takes it.
    #[serde(skip_serializing_if = "Option::is_none")]
    sure: Option<String>,
}

fn cookie(app: &App, token: &str, seconds: u64) -> String {
    let name = access::arrival_name(&app.core);
    format!("{name}={token}; HttpOnly; Secure; SameSite=Strict; Path=/; Max-Age={seconds}")
}

/// Spends the ticket and has its bearer wait. The key it is waiting under and the cookie that
/// holds it; `None` when the ticket is not good or there is no room.
fn come(
    app: &App,
    headers: &HeaderMap,
    from: IpAddr,
    ticket: &str,
) -> Result<Option<([u8; 32], String)>, Response> {
    let Some(ticket) = app.anywhere.ticket(ticket) else {
        return Ok(None);
    };
    let tokens = access::random_hex::<16>().and_then(|id| Ok((id, access::random_hex::<32>()?)));
    let (id, token) = tokens.map_err(|error| failed(error.as_ref()))?;
    let key = access::hash(&token);
    let arriving = Arriving {
        id,
        key,
        from,
        device: access::described(headers),
        at: now(),
    };
    let came = app.anywhere.arrive(ticket, arriving);
    Ok(came.then(|| (key, cookie(app, &token, WAITS.as_secs()))))
}

/// A browser following the address the site sent it to. Whatever comes of it, the page says how
/// it stands.
pub(crate) fn arrive(app: &App, headers: &HeaderMap, from: IpAddr, ticket: &str) -> Response {
    match come(app, headers, from, ticket) {
        Ok(Some((_, held))) => ([(header::SET_COOKIE, held)], Redirect::to("/")).into_response(),
        Ok(None) => Redirect::to("/").into_response(),
        Err(response) => response,
    }
}

/// An app sending its ticket, which is answered how it stands at once.
pub(crate) async fn arrive_app(
    app: &Arc<App>,
    at: &Place,
    headers: &HeaderMap,
    from: IpAddr,
    ticket: &str,
) -> Response {
    match come(app, headers, from, ticket) {
        Ok(Some((key, held))) => {
            let stands = stands_of(app, at, headers, [key]).await;
            // Let in at once, there is nothing left to wait under.
            if stands.status() == StatusCode::NO_CONTENT {
                stands
            } else {
                (AppendHeaders([(header::SET_COOKIE, held)]), stands).into_response()
            }
        }
        Ok(None) => stands_of(app, at, headers, []).await,
        Err(response) => response,
    }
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
pub(crate) fn got_in(app: &App, headers: &HeaderMap, key: &[u8; 32], browser: BrowserId) {
    app.anywhere.door.leave(key, Instant::now());
    told(app, browser, access::described(headers));
}

/// Who was already in is told, on the devices and on the screen, that `device` got in.
fn told(app: &App, browser: BrowserId, device: String) {
    app.core.someone_got_in(device.clone());
    app.anywhere.entered(browser, device);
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

/// Lets in who is to get in, and says how the others stand.
pub(crate) async fn stands(app: &Arc<App>, at: &Place, headers: &HeaderMap) -> Response {
    stands_of(app, at, headers, keys(app, headers)).await
}

async fn stands_of(
    app: &Arc<App>,
    at: &Place,
    headers: &HeaderMap,
    keys: impl IntoIterator<Item = [u8; 32]>,
) -> Response {
    let Some((computer, site)) = app.anywhere.greeting() else {
        return CLOSED.into_response();
    };
    let mut arrival = "none";
    for key in keys {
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
            Waits::LetIn { device } => {
                return match access::admit(app, headers, at).await {
                    Ok((browser, session)) => {
                        // The others are told, whichever way got this one in.
                        told(app, browser, device);
                        (
                            StatusCode::NO_CONTENT,
                            AppendHeaders([
                                (header::SET_COOKIE, session),
                                (header::SET_COOKIE, cookie(app, "", 0)),
                            ]),
                        )
                            .into_response()
                    }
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
        sure: app.anywhere.sure_page(),
    };
    (StatusCode::UNAUTHORIZED, Json(standing)).into_response()
}
