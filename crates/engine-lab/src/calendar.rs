//! A calendar server of ours on this machine: an address that serves a file, and a CalDAV account
//! with one calendar, answering as such servers do.

use std::{
    collections::BTreeMap,
    fmt::Write,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use anyhow::Result;
use axum::{
    Router,
    body::to_bytes,
    extract::{Request, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};

use crate::serving::Serving;

const USER: &str = "ana";
const PASSWORD: &str = "senha-do-app";
/// Where the one calendar of the account is.
const COLLECTION: &str = "/home/agenda/";
const FEED: &str = "/feed.ics";

#[derive(Debug, Default)]
struct Kept {
    /// What the file at the feed address holds.
    feed: Vec<String>,
    /// Of the account, by path: the etag and the text.
    objects: BTreeMap<String, (String, String)>,
    /// Grows with every change.
    version: u32,
    broken: bool,
    writes: Vec<String>,
}

#[derive(Debug)]
pub struct FakeCalendar {
    kept: Arc<Mutex<Kept>>,
    serving: Serving,
}

fn lock(kept: &Mutex<Kept>) -> MutexGuard<'_, Kept> {
    kept.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Events, written as in a file, inside a calendar.
fn file(events: &[String]) -> String {
    let events: String = events
        .iter()
        .map(|event| format!("BEGIN:VEVENT\n{}\nEND:VEVENT\n", event.trim()))
        .collect();
    let text = format!("BEGIN:VCALENDAR\nVERSION:2.0\n{events}END:VCALENDAR\n");
    text.replace('\n', "\r\n")
}

impl FakeCalendar {
    pub const USER: &str = USER;
    pub const PASSWORD: &str = PASSWORD;

    /// # Errors
    ///
    /// Fails when it cannot listen on this machine.
    pub async fn start() -> Result<Self> {
        let kept = Arc::default();
        let router = Router::new().fallback(answer).with_state(Arc::clone(&kept));
        let serving = Serving::start(router).await?;
        Ok(Self { kept, serving })
    }

    #[must_use]
    pub fn feed_address(&self) -> String {
        format!("{}{FEED}", self.serving.origin)
    }

    /// Of the CalDAV account.
    #[must_use]
    pub fn account_address(&self) -> String {
        format!("{}/", self.serving.origin)
    }

    /// The file now holds these events, each the lines between its beginning and end.
    pub fn serve(&self, events: &[String]) {
        let mut kept = lock(&self.kept);
        kept.feed = events.to_vec();
        kept.version += 1;
    }

    /// Puts an object in the calendar of the account, as another program would.
    pub fn put(&self, name: &str, event: &str) {
        let mut kept = lock(&self.kept);
        kept.version += 1;
        let etag = format!("\"{}\"", kept.version);
        let text = file(&[event.to_owned()]);
        kept.objects
            .insert(format!("{COLLECTION}{name}.ics"), (etag, text));
    }

    /// Every answer fails until told otherwise.
    pub fn break_down(&self, broken: bool) {
        lock(&self.kept).broken = broken;
    }

    /// The texts of the objects of the account.
    #[must_use]
    pub fn objects(&self) -> Vec<String> {
        let kept = lock(&self.kept);
        kept.objects
            .values()
            .map(|(_, text)| text.clone())
            .collect()
    }

    /// What was asked to be written or removed.
    #[must_use]
    pub fn writes(&self) -> Vec<String> {
        lock(&self.kept).writes.clone()
    }
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;")
}

/// A multistatus with a response for each pair of a path and its properties.
fn multistatus(responses: &[(String, String)]) -> Response {
    let mut body = String::from(
        r#"<?xml version="1.0" encoding="utf-8"?><D:multistatus xmlns:D="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav" xmlns:CS="http://calendarserver.org/ns/">"#,
    );
    for (path, properties) in responses {
        // Writing to a string never fails.
        let _ = write!(
            body,
            "<D:response><D:href>{path}</D:href><D:propstat><D:prop>{properties}</D:prop>\
             <D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>"
        );
    }
    body.push_str("</D:multistatus>");
    (StatusCode::MULTI_STATUS, body).into_response()
}

async fn answer(State(kept): State<Arc<Mutex<Kept>>>, request: Request) -> Response {
    let (parts, body) = request.into_parts();
    let Ok(body) = to_bytes(body, 1024 * 1024).await else {
        return StatusCode::PAYLOAD_TOO_LARGE.into_response();
    };
    let body = String::from_utf8_lossy(&body);
    let mut kept = lock(&kept);
    if kept.broken {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    let path = parts.uri.path();
    if path == FEED {
        return feed(&kept, &parts.headers);
    }
    let pair = STANDARD.encode(format!("{USER}:{PASSWORD}"));
    let known = parts
        .headers
        .get(header::AUTHORIZATION)
        .is_some_and(|value| value.as_bytes() == format!("Basic {pair}").as_bytes());
    if !known {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    match parts.method.as_str() {
        "PROPFIND" => properties(&kept, path),
        "REPORT" => report(&kept, &body),
        "PUT" => store(&mut kept, path, &parts.headers, &body),
        "DELETE" if !as_seen(&kept, path, &parts.headers) => {
            StatusCode::PRECONDITION_FAILED.into_response()
        }
        "DELETE" => {
            kept.writes.push(format!("DELETE {path}"));
            kept.version += 1;
            match kept.objects.remove(path) {
                Some(_) => StatusCode::NO_CONTENT,
                None => StatusCode::NOT_FOUND,
            }
            .into_response()
        }
        _ => StatusCode::METHOD_NOT_ALLOWED.into_response(),
    }
}

fn feed(kept: &Kept, headers: &HeaderMap) -> Response {
    let etag = format!("\"{}\"", kept.version);
    let seen = headers
        .get(header::IF_NONE_MATCH)
        .is_some_and(|value| value.as_bytes() == etag.as_bytes());
    if seen {
        return StatusCode::NOT_MODIFIED.into_response();
    }
    ([(header::ETAG, etag)], file(&kept.feed)).into_response()
}

fn properties(kept: &Kept, path: &str) -> Response {
    let calendar = "<D:resourcetype><D:collection/><C:calendar/></D:resourcetype>\
         <D:displayname>Pessoal</D:displayname><C:supported-calendar-component-set>\
         <C:comp name=\"VEVENT\"/></C:supported-calendar-component-set>";
    let found = match path {
        "/" => "<D:current-user-principal><D:href>/principal/</D:href></D:current-user-principal>"
            .to_owned(),
        "/principal/" => {
            "<C:calendar-home-set><D:href>/home/</D:href></C:calendar-home-set>".to_owned()
        }
        "/home/" => return multistatus(&[(COLLECTION.to_owned(), calendar.to_owned())]),
        COLLECTION => format!("<CS:getctag>{}</CS:getctag>", kept.version),
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    multistatus(&[(path.to_owned(), found)])
}

/// Every object for a query, and those named for a multiget.
fn report(kept: &Kept, body: &str) -> Response {
    let multiget = body.contains("calendar-multiget");
    let responses: Vec<_> = kept
        .objects
        .iter()
        .filter(|(path, _)| !multiget || body.contains(&format!("<d:href>{path}</d:href>")))
        .map(|(path, (etag, text))| {
            let mut found = format!("<D:getetag>{}</D:getetag>", escaped(etag));
            if multiget {
                // Writing to a string never fails.
                let _ = write!(
                    found,
                    "<C:calendar-data>{}</C:calendar-data>",
                    escaped(text)
                );
            }
            (path.clone(), found)
        })
        .collect();
    multistatus(&responses)
}

/// Whether the object is as whoever changes it saw it, when they say what they saw.
fn as_seen(kept: &Kept, path: &str, headers: &HeaderMap) -> bool {
    let there = kept.objects.get(path).map(|(etag, _)| etag.as_bytes());
    headers
        .get(header::IF_MATCH)
        .is_none_or(|wanted| there == Some(wanted.as_bytes()))
}

fn store(kept: &mut Kept, path: &str, headers: &HeaderMap, body: &str) -> Response {
    let there = kept.objects.contains_key(path);
    if !as_seen(kept, path, headers) || (headers.contains_key(header::IF_NONE_MATCH) && there) {
        return StatusCode::PRECONDITION_FAILED.into_response();
    }
    kept.writes.push(format!("PUT {path}"));
    kept.version += 1;
    let etag = format!("\"{}\"", kept.version);
    kept.objects
        .insert(path.to_owned(), (etag.clone(), body.to_owned()));
    (StatusCode::CREATED, [(header::ETAG, etag)]).into_response()
}
