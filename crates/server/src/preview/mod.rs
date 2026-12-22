//! The app being made, shown from another port: another origin, so that its pages cannot act as
//! the person at the server. It has a door of its own: a ticket the socket of the person makes,
//! good once, turned into a cookie that is worth nothing at the server.

#[cfg_attr(unix, path = "ports_unix.rs")]
#[cfg_attr(windows, path = "ports_windows.rs")]
mod ports;
mod proxy;

use std::{
    collections::{HashMap, HashSet},
    net::{Ipv4Addr, Ipv6Addr, SocketAddr},
    process::Stdio,
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use anarchy_platform::env::inherited;
use anarchy_store::BrowserId;
use anyhow::Result;
use axum::http::HeaderMap;
use tokio::{net::TcpStream, process::Command, time::timeout};
use tokio_util::sync::CancellationToken;

use crate::access::{cookies, random_hex, same};

pub(crate) use ports::listening;
pub(crate) use proxy::router;

/// The names of the cookies of every server of this kind begin like this.
pub(crate) const OUR_COOKIES: &str = "anarchy";
const ENTER: &str = "/__anarchy/enter";
/// How long a ticket waits to be used.
const TICKET_FOR: Duration = Duration::from_secs(30);
const MOST_TICKETS: usize = 32;
/// How long listing what listens may take.
const PATIENCE: Duration = Duration::from_secs(5);

/// What a program that lists what listens writes, with nothing of the server in its variables.
/// `None` when it cannot be run or takes too long.
async fn said_by(mut program: Command) -> Option<Vec<u8>> {
    let listed = program
        .env_clear()
        .envs(inherited())
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .output();
    let listed = timeout(PATIENCE, listed).await.ok()?.ok()?;
    Some(listed.stdout)
}

pub(crate) struct Preview {
    /// The origin of the server and the one that shows the preview to whoever is there. None when
    /// the preview is off.
    pairs: Vec<(String, String)>,
    /// The ports of the server itself, never shown.
    own: [u16; 2],
    cookie: String,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    tickets: Vec<Ticket>,
    /// What each browser sees. One app at a time: the cookie is one for all its tabs.
    grants: HashMap<BrowserId, Grant>,
    /// Browsers whose session was ended.
    ended: HashSet<BrowserId>,
    closed: bool,
}

struct Ticket {
    value: String,
    browser: BrowserId,
    path: String,
    until: Instant,
}

#[derive(Clone)]
pub(crate) struct Grant {
    token: String,
    pub(crate) port: u16,
    /// Cancelled when what is going on through it has to stop.
    pub(crate) stop: CancellationToken,
}

/// Why nothing is shown.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Unshown {
    Off,
    OwnPort,
    NotListening,
    BadPath,
}

impl Preview {
    /// `pairs` of server origin and preview origin, `own` ports of the server and of the preview.
    pub(crate) fn new(pairs: Vec<(String, String)>, own: [u16; 2], server_id: &str) -> Self {
        Self {
            pairs,
            own,
            cookie: format!("{OUR_COOKIES}-preview-{server_id}"),
            state: Mutex::default(),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        // Nothing done under this lock can panic halfway.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn is_on(&self) -> bool {
        !self.pairs.is_empty()
    }

    pub(crate) fn own_ports(&self) -> [u16; 2] {
        self.own
    }

    /// Where someone at this origin of the server sees the preview.
    pub(crate) fn origin_for(&self, server: &str) -> Option<&str> {
        let pair = self.pairs.iter().find(|(known, _)| known == server);
        pair.map(|(_, preview)| preview.as_str())
    }

    /// The origin of the preview asked for, and the one of the server that may frame it.
    fn asked(&self, headers: &HeaderMap) -> Option<(&str, &str)> {
        let host = headers.get(axum::http::header::HOST)?.to_str().ok()?;
        let pair = self
            .pairs
            .iter()
            .find(|(_, preview)| crate::access::host_of(preview) == Some(host));
        pair.map(|(server, preview)| (server.as_str(), preview.as_str()))
    }

    /// An address that shows `path` of the app on `port` to this browser, good once.
    pub(crate) async fn open(
        &self,
        browser: &BrowserId,
        server: &str,
        port: u16,
        path: &str,
    ) -> Result<Result<String, Unshown>> {
        let Some(origin) = self.origin_for(server) else {
            return Ok(Err(Unshown::Off));
        };
        if self.own.contains(&port) {
            return Ok(Err(Unshown::OwnPort));
        }
        if !is_path(path) {
            return Ok(Err(Unshown::BadPath));
        }
        if connect(port).await.is_none() {
            return Ok(Err(Unshown::NotListening));
        }
        let ticket = random_hex::<16>()?;
        let token = random_hex::<32>()?;
        let mut state = self.state();
        if state.closed || state.ended.contains(browser) {
            return Ok(Err(Unshown::Off));
        }
        let grant = state
            .grants
            .entry(browser.clone())
            .or_insert_with(|| Grant {
                token,
                port,
                stop: CancellationToken::new(),
            });
        if grant.port != port {
            // What still talks to the app shown before stops here.
            grant.stop.cancel();
            grant.stop = CancellationToken::new();
            grant.port = port;
        }
        let now = Instant::now();
        state.tickets.retain(|one| one.until > now);
        if state.tickets.len() >= MOST_TICKETS {
            state.tickets.remove(0);
        }
        state.tickets.push(Ticket {
            value: ticket.clone(),
            browser: browser.clone(),
            path: path.to_owned(),
            until: now + TICKET_FOR,
        });
        Ok(Ok(format!("{origin}{ENTER}?ticket={ticket}")))
    }

    /// Uses up a ticket: the cookie it is worth, and where to go.
    fn redeem(&self, ticket: &str, origin: &str) -> Option<(String, String)> {
        let mut state = self.state();
        let at = state
            .tickets
            .iter()
            .position(|one| same(ticket, &one.value) && one.until > Instant::now())?;
        let Ticket { browser, path, .. } = state.tickets.remove(at);
        let token = &state.grants.get(&browser)?.token;
        // The frame is of the same site as the page of the server, except when the person gave the
        // preview an address of its own, which may be of another one.
        let kind = if origin.starts_with("https:") {
            "Secure; SameSite=None; Partitioned"
        } else {
            "SameSite=Strict"
        };
        let cookie = format!("{}={token}; HttpOnly; Path=/; {kind}", self.cookie);
        Some((cookie, path))
    }

    /// What the browser asking may see.
    fn grant(&self, headers: &HeaderMap) -> Option<Grant> {
        let state = self.state();
        cookies(headers, &self.cookie).find_map(|token| {
            let mut grants = state.grants.values();
            grants.find(|grant| same(token, &grant.token)).cloned()
        })
    }

    /// A browser whose session ended sees nothing from now on.
    pub(crate) fn end_browser(&self, browser: &BrowserId) {
        let mut state = self.state();
        state.ended.insert(browser.clone());
        state.tickets.retain(|one| one.browser != *browser);
        if let Some(grant) = state.grants.remove(browser) {
            grant.stop.cancel();
        }
    }

    pub(crate) fn shutdown(&self) {
        let mut state = self.state();
        state.closed = true;
        for (_, grant) in state.grants.drain() {
            grant.stop.cancel();
        }
    }
}

/// Only this machine is ever reached, by its own two addresses.
async fn connect(port: u16) -> Option<TcpStream> {
    for address in [Ipv4Addr::LOCALHOST.into(), Ipv6Addr::LOCALHOST.into()] {
        if let Ok(stream) = TcpStream::connect(SocketAddr::new(address, port)).await {
            return Some(stream);
        }
    }
    None
}

/// A path of the same origin: not the start of another address.
fn is_path(path: &str) -> bool {
    path.starts_with('/')
        && !path.starts_with("//")
        && path
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && byte != b'\\')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_paths_of_the_same_origin() {
        assert!(is_path("/") && is_path("/pay?of=1#top"));
        for other in [
            "",
            "pay",
            "//evil.example",
            "/\\evil.example",
            "/a b",
            "/\r\nX: 1",
        ] {
            assert!(!is_path(other), "{other:?}");
        }
    }
}
