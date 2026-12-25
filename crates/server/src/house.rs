//! The network of the house: the address of this computer in it, over plain HTTP, turned on and off
//! from the screen. The server listens there on that one address, apart from its own, so that
//! nothing asked for through it passes for being asked at the computer.

use std::{
    fs,
    io::ErrorKind,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use axum::{Extension, serve::ListenerExt};
use serde::Serialize;
use tokio::{net::TcpListener, sync::Mutex, time::sleep};
use tokio_util::sync::CancellationToken;

use crate::{App, access::Door, http, prompt_listener};

/// Says that it is on, for the next start. It is of this computer alone.
const KEPT: &str = "house-network";
/// How often the address is looked at while it is on: the router may give another.
const LOOK_EVERY: Duration = Duration::from_secs(60);

/// Why the house does not reach the server. The screen has words for each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Barrier {
    /// This computer is in no network of a house.
    NoNetwork,
    /// Another program answers there.
    Taken,
    Failed,
}

#[derive(Debug, Serialize)]
pub(crate) struct Network {
    on: bool,
    /// Where it answers, or would.
    #[serde(skip_serializing_if = "Option::is_none")]
    address: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    trouble: Option<Barrier>,
}

struct Open {
    at: Ipv4Addr,
    stop: CancellationToken,
    /// Said once nobody else is taken in.
    closed: CancellationToken,
}

pub(crate) struct House {
    port: u16,
    /// The server listens on every address already, and only has to answer to this one.
    everywhere: bool,
    kept: PathBuf,
    /// Inside a container the network is not the one of the house.
    contained: bool,
    open: Mutex<Option<Open>>,
}

/// The address of this computer in the network it reaches the rest by. Nothing is sent: only which
/// way it would go is asked of the system.
pub(crate) fn address() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    // Kept for examples: it is nobody's.
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    match socket.local_addr().ok()?.ip() {
        // One of the internet would open the server to all of it, with nothing encrypted.
        IpAddr::V4(at) if at.is_private() => Some(at),
        _ => None,
    }
}

/// The address of this computer that the whole internet may reach it by, when it has one.
pub(crate) fn internet_address() -> Option<Ipv6Addr> {
    let socket = UdpSocket::bind((Ipv6Addr::UNSPECIFIED, 0)).ok()?;
    // Kept for documentation: only which way it would go is asked.
    socket
        .connect((Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1), 9))
        .ok()?;
    match socket.local_addr().ok()?.ip() {
        // Those of the whole internet start this way (RFC 4291).
        IpAddr::V6(at) if at.segments()[0] & 0xe000 == 0x2000 => Some(at),
        _ => None,
    }
}

impl House {
    pub(crate) fn new(listen: IpAddr, port: u16, data: &Path, contained: bool) -> Self {
        Self {
            port,
            everywhere: listen.is_unspecified(),
            kept: data.join(KEPT),
            contained,
            open: Mutex::default(),
        }
    }

    fn is_on(&self) -> bool {
        self.kept.exists()
    }

    pub(crate) async fn look(&self) -> Option<Network> {
        if self.contained {
            return None;
        }
        let on = self.is_on();
        let open = self.open.lock().await.as_ref().map(|open| open.at);
        let at = open.or_else(address);
        let trouble = match (on, open, at) {
            (true, None, None) => Some(Barrier::NoNetwork),
            (true, None, Some(_)) => Some(Barrier::Taken),
            _ => None,
        };
        Some(Network {
            on,
            address: at.map(|at| format!("{at}:{}", self.port)),
            trouble,
        })
    }
}

/// Turns it on or off. When it cannot be turned on, it stays as it was, and why is told.
pub(crate) async fn turn(app: &Arc<App>, on: bool) -> Option<Barrier> {
    let house = &app.house;
    if house.contained {
        return Some(Barrier::NoNetwork);
    }
    let kept = if on {
        if let Err(barrier) = open(app).await {
            return Some(barrier);
        }
        fs::write(&house.kept, "")
    } else {
        if let Some(open) = house.open.lock().await.take() {
            open.stop.cancel();
            open.closed.cancelled().await;
        }
        app.access.set_house(None);
        match fs::remove_file(&house.kept) {
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            removed => removed,
        }
    };
    kept.err().map(|error| {
        tracing::warn!(%error, "the network of the house could not be kept as asked");
        Barrier::Failed
    })
}

impl Network {
    pub(crate) fn failing(mut self, barrier: Option<Barrier>) -> Self {
        self.trouble = barrier.or(self.trouble);
        self
    }
}

/// Answers at the address of now, in place of the one before.
async fn open(app: &Arc<App>) -> Result<(), Barrier> {
    let house = &app.house;
    let mut open = house.open.lock().await;
    let at = address().ok_or(Barrier::NoNetwork)?;
    if open.as_ref().is_some_and(|open| open.at == at) {
        return Ok(());
    }
    let stop = app.stop.child_token();
    let closed = CancellationToken::new();
    // Goes with what listens, however that ends.
    let listening = closed.clone().drop_guard();
    if !house.everywhere {
        let listener = TcpListener::bind((at, house.port)).await;
        let listener = listener.map_err(|error| match error.kind() {
            ErrorKind::AddrInUse => Barrier::Taken,
            _ => Barrier::Failed,
        })?;
        let router = http::router(Arc::clone(app)).layer(Extension(Door::House));
        let listener = prompt_listener(listener).tap_io(move |_| {
            let _ = &listening;
        });
        // Who sends a form is counted by where they send from, here too.
        let router = router.into_make_service_with_connect_info::<SocketAddr>();
        let serving =
            axum::serve(listener, router).with_graceful_shutdown(stop.clone().cancelled_owned());
        app.tasks.spawn(async move {
            if let Err(error) = serving.await {
                tracing::warn!(%error, "the network of the house is no longer answered");
            }
        });
    }
    app.access
        .set_house(Some(format!("http://{at}:{}", house.port)));
    if let Some(before) = open.replace(Open { at, stop, closed }) {
        before.stop.cancel();
    }
    Ok(())
}

/// Opens it when it was on, and follows the address while it is.
pub(crate) async fn follow(app: Arc<App>) {
    let mut told = None;
    loop {
        if app.house.is_on() {
            let barrier = open(&app).await.err();
            if barrier.is_some() && barrier != told {
                tracing::warn!(
                    ?barrier,
                    "the network of the house does not reach the server"
                );
            }
            told = barrier;
        }
        sleep(LOOK_EVERY).await;
    }
}
