//! Going out by the internet of another computer of the account, for the browsers of the bots: a
//! few connections to it, kept while they are used, and many inside each.

use std::{
    collections::HashMap,
    net::{Ipv4Addr, SocketAddr},
    sync::{
        Arc, Mutex, PoisonError, Weak,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use anarchy_browser::{Missed, Reached, Through};
use anarchy_line::{
    Event, Limits, Line, Message, Opened, OtherHome, Purpose, VERSION, WAY_ALPN, ask, verify,
};
use anyhow::{Context, Result, bail, ensure};
use tokio::{
    net::TcpStream,
    time::{Instant, timeout},
};
use tokio_util::sync::{CancellationToken, DropGuard};

use super::line::speak;
use crate::App;

const LIMITS: Limits = Limits {
    streams: 64,
    window: 256 * 1024,
    ping_every: Some(Duration::from_secs(45)),
    silence: Duration::from_secs(100),
};
/// Connections to one computer, and what each carries before another is opened: one alone holds
/// back all the others at its window.
const CARRIERS: usize = 4;
const BUSY: usize = 8;
/// To reach the other computer, and hear who it is.
const CONNECT: Duration = Duration::from_secs(10);
/// For it to reach the place.
const ANSWER: Duration = Duration::from_secs(20);
/// One that did not answer is not tried again at once: a page asks for many things.
const AGAIN_AFTER: Duration = Duration::from_secs(2);

struct Carrier {
    line: Line,
    gone: Arc<AtomicBool>,
    _stop: DropGuard,
}

/// The connections to one computer.
#[derive(Default)]
struct Way {
    carriers: Vec<Carrier>,
    /// When it last failed, and what the service had said by then.
    failed: Option<(Instant, u32)>,
}

#[derive(Default)]
struct Ways(Mutex<HashMap<String, Arc<tokio::sync::Mutex<Way>>>>);

/// What the browsers connect by. It holds the server weakly, which holds them.
pub(crate) fn through(app: &Arc<App>) -> Through {
    let (app, ways) = (Arc::downgrade(app), Arc::new(Ways::default()));
    Arc::new(move |key, host, port| {
        let (app, ways) = (Weak::clone(&app), Arc::clone(&ways));
        Box::pin(async move {
            let app = app.upgrade().ok_or(Missed::Gone)?;
            ways.reach(&app, &key, &host, port).await
        })
    })
}

impl Ways {
    async fn reach(&self, app: &App, key: &str, host: &str, port: u16) -> Result<Reached, Missed> {
        // One that fell since it was last used is found out by using it, and another is opened.
        for _ in 0..2 {
            let line = self.line(app, key).await?;
            let Some(mut stream) = line.open(SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0))) else {
                return Err(Missed::Unanswered);
            };
            let told = timeout(ANSWER, ask(&mut stream, host, port)).await;
            match told {
                Ok(Ok(Opened::Done)) => return Ok(Box::new(stream)),
                Ok(Ok(Opened::Forbidden)) => return Err(Missed::Refused),
                Ok(Ok(Opened::Unreachable)) | Err(_) => return Err(Missed::Unanswered),
                Ok(Ok(Opened::Over)) => return Err(Missed::Gone),
                Ok(Err(_)) => line.cut(),
            }
        }
        Err(Missed::Gone)
    }

    /// A connection to the computer of `key` with room, opening one when there is none.
    async fn line(&self, app: &App, key: &str) -> Result<Line, Missed> {
        let way = {
            // Nothing done under this lock can panic halfway.
            let mut ways = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            Arc::clone(ways.entry(key.to_owned()).or_default())
        };
        let mut way = way.lock().await;
        let peer = app.anywhere.peer(key);
        way.carriers.retain(|one| {
            peer.is_some() && !one.line.is_cut() && !one.gone.load(Ordering::Relaxed)
        });
        let peer = peer.ok_or(Missed::Gone)?;
        let least = way
            .carriers
            .iter()
            .min_by_key(|one| one.line.streams())
            .map(|one| one.line.clone());
        match &least {
            Some(line) if line.streams() < BUSY || way.carriers.len() >= CARRIERS => {
                return Ok(line.clone());
            }
            _ => {}
        }
        // News of the account, such as lending turned on again, is tried at once.
        let heard = app.anywhere.heard();
        let lately = |(at, then): (Instant, u32)| at.elapsed() < AGAIN_AFTER && then == heard;
        if way.failed.is_some_and(lately) {
            return least.ok_or(Missed::Gone);
        }
        match timeout(CONNECT, dial(app, &peer)).await {
            Ok(Ok(carrier)) => {
                let line = carrier.line.clone();
                way.carriers.push(carrier);
                Ok(line)
            }
            failed => {
                if let Ok(Err(error)) = failed {
                    tracing::debug!(error = %format!("{error:#}"), "no way through a computer");
                }
                way.failed = Some((Instant::now(), heard));
                least.ok_or(Missed::Gone)
            }
        }
    }
}

/// A connection to the computer of `peer`, which proved it is that one.
async fn dial(app: &App, peer: &OtherHome) -> Result<Carrier> {
    let identity = app.anywhere.identity()?;
    let (visited, root) = app.anywhere.visiting().context("no service")?;
    let connection = match visited {
        Some(at) => TcpStream::connect(at).await?,
        None => TcpStream::connect((peer.name.as_str(), peer.port)).await?,
    };
    let spoken = speak(connection, peer.name.clone(), WAY_ALPN, root.as_deref()).await?;
    let (connection, session) =
        spoken.context("that computer runs a program that does not lend")?;
    let (line, mut events, driving) = anarchy_line::run(connection, LIMITS);
    let (stop, gone) = (app.stop.child_token(), Arc::new(AtomicBool::new(false)));
    let (stopped, fallen) = (stop.clone(), Arc::clone(&gone));
    app.tasks.spawn(async move {
        // Failing means the connection fell.
        let _ = stopped.run_until_cancelled(driving).await;
        fallen.store(true, Ordering::Relaxed);
    });
    let stop = stop.drop_guard();
    line.say(&Message::Hello {
        version: VERSION,
        key: identity.public(),
        proof: identity.sign(Purpose::Way, &session),
    });
    match events.recv().await {
        Some(Event::Said(Message::Hello { key, proof, .. })) => {
            ensure!(
                key == peer.key && verify(&key, Purpose::Lend, &session, &proof),
                "another computer answers at that name"
            );
        }
        Some(Event::Said(Message::Refused { reason })) => bail!("it refused: {reason:?}"),
        _ => bail!("it did not answer"),
    }
    // The events of the line have to be taken, or it stops.
    let cancel = CancellationToken::clone(&app.stop);
    app.tasks.spawn(async move {
        let heard = async { while events.recv().await.is_some() {} };
        cancel.run_until_cancelled(heard).await;
    });
    Ok(Carrier {
        line,
        gone,
        _stop: stop,
    })
}
