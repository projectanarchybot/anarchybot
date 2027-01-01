//! Lending the internet of this computer to the others of the account: who may, what is opened
//! for them, how much and how fast, and what is kept of it. Nothing of a site is kept.

use std::{
    collections::BTreeMap,
    fs, io,
    net::{IpAddr, SocketAddr},
    path::{Path, PathBuf},
    pin::pin,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use anarchy_browser::{NotLent, OffLimits, Reached, lend};
use anarchy_core::now;
use anarchy_line::{
    Event, Limits, Message, Opened, Purpose, Refusal, Stream, VERSION, WAY_PORTS, answer, asked,
    verify,
};
use anarchy_platform::files::create_private_folder;
use anyhow::{Context, Result, bail};
use jiff::{Timestamp, tz::TimeZone};
use serde::{Deserialize, Serialize};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::TcpStream,
    sync::Semaphore,
    time::{Instant, sleep, sleep_until, timeout},
};
use tokio_util::sync::CancellationToken;

use crate::{App, house, https, visits::remove};

/// There while the owner lends the internet of this computer.
const LENDS: &str = "lends";
const BOOK: &str = "lent.json";
/// Connections at once, of all who borrow.
const AT_ONCE: usize = 64;
const LIMITS: Limits = Limits {
    streams: AT_ONCE,
    window: 256 * 1024,
    ping_every: None,
    silence: Duration::from_secs(100),
};
const PIECE: usize = 16 * 1024;
/// Bytes that pass between two notes of what was used.
const NOTED_EVERY: u64 = 4 * 1024 * 1024;
/// How long someone who borrows has to say who they are, and each connection where to go.
const SAYING: Duration = Duration::from_secs(10);
/// A computer that has not borrowed for this long is forgotten, in milliseconds.
const KEPT_FOR: i64 = 90 * 24 * 60 * 60 * 1000;

/// How much is lent, how fast, and the names a test stands in for.
#[derive(Debug, Clone)]
pub struct Lent {
    pub bytes_a_month: u64,
    /// So that the house keeps its connection.
    pub bytes_a_second: u64,
    /// Names opened at this computer in the place of the internet, to test with.
    pub stand_ins: Vec<(String, SocketAddr)>,
}

impl Default for Lent {
    fn default() -> Self {
        Self {
            bytes_a_month: 20_000_000_000,
            bytes_a_second: 4_000_000,
            stand_ins: Vec::new(),
        }
    }
}

/// What one computer of the account used of this one.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Used {
    /// What the person calls it.
    pub(crate) name: String,
    /// Of the month of `month`.
    pub(crate) bytes: u64,
    month: i32,
    /// When it last did, in milliseconds since 1970.
    pub(crate) last_at: i64,
}

/// What the screen of the owner shows of lending.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LendingShown {
    on: bool,
    /// The latest first.
    used: Vec<Used>,
    /// This month, of all.
    bytes: u64,
    limit: u64,
}

#[derive(Default)]
struct Book {
    /// By the key of each.
    computers: BTreeMap<String, Used>,
    /// Bytes not noted on disk yet.
    unnoted: u64,
}

pub(crate) struct Lending {
    folder: PathBuf,
    lent: Lent,
    on: AtomicBool,
    book: Mutex<Book>,
    /// Who borrows now, and what cuts them.
    sessions: Mutex<Vec<(String, CancellationToken)>>,
    /// When the next piece may go.
    next: Mutex<Instant>,
    slots: Arc<Semaphore>,
}

/// Of a month since year 0, so that two months are told apart.
fn month(at: i64) -> i32 {
    let at = Timestamp::from_millisecond(at).unwrap_or_default();
    let date = at.to_zoned_datetime(TimeZone::system()).date();
    i32::from(date.year()) * 12 + i32::from(date.month())
}

impl Lending {
    pub(crate) fn new(folder: &Path, lent: Lent) -> Self {
        let computers = fs::read(folder.join(BOOK))
            .ok()
            .and_then(|kept| serde_json::from_slice(&kept).ok())
            .unwrap_or_default();
        Self {
            folder: folder.to_owned(),
            lent,
            on: AtomicBool::new(folder.join(LENDS).exists()),
            book: Mutex::new(Book {
                computers,
                unnoted: 0,
            }),
            sessions: Mutex::default(),
            next: Mutex::new(Instant::now()),
            slots: Arc::new(Semaphore::new(AT_ONCE)),
        }
    }

    pub(crate) fn on(&self) -> bool {
        self.on.load(Ordering::Relaxed)
    }

    /// Turned off, what is open is cut at once.
    ///
    /// # Errors
    ///
    /// Fails when the choice cannot be kept.
    pub(crate) fn set(&self, on: bool) -> Result<()> {
        if on {
            create_private_folder(&self.folder)?;
            https::keep(&self.folder, LENDS, &[]).context("could not keep the choice")?;
        } else {
            remove(&self.folder.join(LENDS))?;
        }
        self.on.store(on, Ordering::Relaxed);
        if !on {
            self.cut(|_| true);
        }
        Ok(())
    }

    /// Cuts who is no longer in the account.
    pub(crate) fn keep_only(&self, keys: &[&str]) {
        self.cut(|key| !keys.contains(&key));
    }

    fn cut(&self, gone: impl Fn(&str) -> bool) {
        self.sessions().retain(|(key, stop)| {
            let cut = gone(key);
            if cut {
                stop.cancel();
            }
            !cut
        });
    }

    pub(crate) fn shown(&self) -> LendingShown {
        let this = month(now());
        let book = self.book();
        let mut used: Vec<_> = book
            .computers
            .values()
            .map(|one| Used {
                bytes: if one.month == this { one.bytes } else { 0 },
                ..one.clone()
            })
            .collect();
        used.sort_by_key(|one| std::cmp::Reverse(one.last_at));
        LendingShown {
            on: self.on(),
            bytes: used.iter().map(|one| one.bytes).sum(),
            used,
            limit: self.lent.bytes_a_month,
        }
    }

    fn over(&self) -> bool {
        self.shown().bytes >= self.lent.bytes_a_month
    }

    /// Notes that `key`, called `name`, used `bytes` now. `false` once the month is used up.
    fn note(&self, key: &str, name: &str, bytes: u64) -> bool {
        let at = now();
        let this = month(at);
        let mut book = self.book();
        let one = book.computers.entry(key.to_owned()).or_default();
        if one.month != this {
            (one.month, one.bytes) = (this, 0);
        }
        name.clone_into(&mut one.name);
        one.bytes += bytes;
        one.last_at = at;
        book.unnoted += bytes;
        let all: u64 = book
            .computers
            .values()
            .filter(|one| one.month == this)
            .map(|one| one.bytes)
            .sum();
        if book.unnoted >= NOTED_EVERY {
            self.keep(&mut book);
        }
        all <= self.lent.bytes_a_month
    }

    fn save(&self) {
        self.keep(&mut self.book());
    }

    /// Cut by age as it is written.
    fn keep(&self, book: &mut Book) {
        let since = now() - KEPT_FOR;
        book.computers.retain(|_, one| one.last_at >= since);
        book.unnoted = 0;
        let kept = serde_json::to_vec(&book.computers)
            .map_err(anyhow::Error::from)
            .and_then(|kept| {
                create_private_folder(&self.folder)?;
                https::keep(&self.folder, BOOK, &kept)
            });
        if let Err(error) = kept {
            tracing::warn!(error = %format!("{error:#}"), "what was lent is not noted");
        }
    }

    /// Waits until `bytes` more may go without passing the pace.
    async fn pace(&self, bytes: usize) {
        let takes = Duration::from_secs_f64(bytes as f64 / self.lent.bytes_a_second.max(1) as f64);
        let at = {
            let mut next = self.next.lock().unwrap_or_else(PoisonError::into_inner);
            let at = (*next).max(Instant::now());
            *next = at + takes;
            at
        };
        sleep_until(at).await;
    }

    fn book(&self) -> MutexGuard<'_, Book> {
        // Nothing done under this lock can panic halfway.
        self.book.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn sessions(&self) -> MutexGuard<'_, Vec<(String, CancellationToken)>> {
        // Nothing done under this lock can panic halfway.
        self.sessions.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn open(&self, host: &str, port: u16, own: &OffLimits) -> Result<TcpStream, NotLent> {
        let stand_in = self.lent.stand_ins.iter().find(|(name, _)| name == host);
        match stand_in {
            Some((_, at)) if WAY_PORTS.contains(&port) => TcpStream::connect(at)
                .await
                .map_err(|_| NotLent::Unreachable),
            _ => lend(host, port, own).await,
        }
    }
}

/// What this computer never opens for another: its own names, and the addresses of its house.
fn own(app: &App) -> OffLimits {
    let names = [
        Some(app.access.local()),
        app.access.given(),
        app.access.web_address().as_deref(),
    ]
    .into_iter()
    .flatten()
    .filter_map(crate::access::host_of)
    .map(|host| {
        host.rsplit_once(':')
            .map_or(host, |(host, _)| host)
            .to_owned()
    })
    .chain(app.anywhere.name())
    .collect();
    let addresses = house::internet_address()
        .map(IpAddr::V6)
        .into_iter()
        .chain(app.anywhere.seen_from())
        .collect();
    OffLimits { names, addresses }
}

/// One connection of a computer of the account, from its greeting of the line to its end.
pub(crate) async fn serve(app: Arc<App>, stream: Reached, session: [u8; 32]) {
    if let Err(error) = borrowed(&app, stream, &session).await {
        tracing::debug!(error = %format!("{error:#}"), "the internet was not lent");
    }
    app.anywhere.lending.save();
    crate::anywhere::changed(&app);
}

async fn borrowed(app: &Arc<App>, stream: Reached, session: &[u8; 32]) -> Result<()> {
    let (line, mut events, driving) = anarchy_line::run(stream, LIMITS);
    let mut driving = pin!(driving);
    let first = tokio::select! {
        first = timeout(SAYING, events.recv()) => first?,
        _ = &mut driving => bail!("it left"),
    };
    let Some(Event::Said(Message::Hello {
        version,
        key,
        proof,
    })) = first
    else {
        bail!("no hello");
    };
    let lending = &app.anywhere.lending;
    let peer = app.anywhere.peer(&key);
    let refusal = match &peer {
        _ if version != VERSION => Some(Refusal::Version),
        None => Some(Refusal::Proof),
        Some(_) if !verify(&key, Purpose::Way, session, &proof) => Some(Refusal::Proof),
        Some(_) if !lending.on() => Some(Refusal::Off),
        Some(_) if lending.over() => Some(Refusal::Over),
        Some(_) => None,
    };
    let stop = app.stop.child_token();
    match (refusal, peer) {
        (Some(reason), _) => {
            line.say(&Message::Refused { reason });
            line.close();
            // What was said goes out before the connection does.
            let _ = timeout(SAYING, driving).await;
            bail!("refused: {reason:?}");
        }
        (None, None) => {}
        (None, Some(peer)) => {
            let identity = app.anywhere.identity()?;
            line.say(&Message::Hello {
                version: VERSION,
                key: identity.public(),
                proof: identity.sign(Purpose::Lend, session),
            });
            // Ended however it ends, and then no longer kept.
            let _ended = stop.clone().drop_guard();
            {
                let mut sessions = lending.sessions();
                sessions.retain(|(_, one)| !one.is_cancelled());
                sessions.push((key.clone(), stop.clone()));
            }
            // Noted as it begins, for who looks while it goes on.
            lending.note(&key, &peer.label, 0);
            crate::anywhere::changed(app);
            let own = Arc::new(own(app));
            loop {
                tokio::select! {
                    ended = &mut driving => return ended.context("the connection fell"),
                    () = stop.cancelled() => return Ok(()),
                    event = events.recv() => {
                        let Some(event) = event else { break };
                        let Event::Opened(stream, _) = event else { continue };
                        // Refused, the connection is reset as it is dropped.
                        let Ok(slot) = Arc::clone(&lending.slots).try_acquire_owned() else {
                            continue;
                        };
                        let (app, own, stop) = (Arc::clone(app), Arc::clone(&own), stop.clone());
                        let (key, name) = (key.clone(), peer.label.clone());
                        app.clone().tasks.spawn(async move {
                            let going = one(&app, stream, &own, &key, &name);
                            // Failing means one of the two ends closed.
                            let _ = stop.run_until_cancelled(going).await;
                            drop(slot);
                        });
                    }
                }
            }
        }
    }
    Ok(())
}

/// One connection asked of this computer.
async fn one(app: &App, mut inside: Stream, own: &OffLimits, key: &str, name: &str) -> Result<()> {
    let (host, port) = timeout(SAYING, asked(&mut inside)).await??;
    let lending = &app.anywhere.lending;
    if lending.over() {
        answer(&mut inside, Opened::Over).await?;
        return Ok(());
    }
    let outside = match lending.open(&host, port, own).await {
        Ok(outside) => outside,
        Err(why) => {
            let told = match why {
                NotLent::Forbidden => Opened::Forbidden,
                NotLent::Unreachable => Opened::Unreachable,
            };
            answer(&mut inside, told).await?;
            return Ok(());
        }
    };
    answer(&mut inside, Opened::Done).await?;
    let (from_borrower, to_borrower) = tokio::io::split(inside);
    let (from_outside, to_outside) = outside.into_split();
    tokio::try_join!(
        pass(lending, key, name, from_borrower, to_outside),
        pass(lending, key, name, from_outside, to_borrower),
    )?;
    Ok(())
}

/// Passes bytes one way, at the pace of the house, counting them.
async fn pass(
    lending: &Lending,
    key: &str,
    name: &str,
    mut from: impl AsyncRead + Unpin,
    mut to: impl AsyncWrite + Unpin,
) -> io::Result<()> {
    let mut piece = vec![0; PIECE];
    loop {
        let read = from.read(&mut piece).await?;
        if read == 0 {
            return to.shutdown().await;
        }
        lending.pace(read).await;
        let within = lending.note(key, name, read as u64);
        to.write_all(&piece[..read]).await?;
        if !within {
            // Nothing more of this month; a moment for what went to arrive.
            sleep(Duration::from_millis(50)).await;
            return Err(io::ErrorKind::QuotaExceeded.into());
        }
    }
}

#[cfg(test)]
mod tests {
    use anyhow::ensure;

    use super::*;

    /// Catches the month not being closed when it turns, and what was used being kept for ever.
    #[test]
    fn what_was_lent_is_counted_by_month_and_cut_by_age() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let lent = Lent {
            bytes_a_month: 100,
            ..Lent::default()
        };
        let lending = Lending::new(folder.path(), lent.clone());
        assert!(lending.note("a", "Servidor", 60));
        assert!(
            !lending.note("b", "Outro", 60),
            "the month is of all together"
        );
        lending.save();
        let again = Lending::new(folder.path(), lent);
        assert_eq!(again.shown().bytes, 120);
        assert!(again.over());

        let mut book = again.book();
        for one in book.computers.values_mut() {
            one.month -= 1;
            one.last_at = now() - KEPT_FOR - 1;
        }
        drop(book);
        assert_eq!(again.shown().bytes, 0, "another month");
        again.save();
        ensure!(again.shown().used.is_empty(), "old");
        Ok(())
    }

    /// Catches the switch being forgotten, or who borrows not being cut when it goes off.
    #[test]
    fn turned_off_it_cuts_who_borrows_and_stays_off() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let lending = Lending::new(folder.path(), Lent::default());
        assert!(!lending.on(), "off until turned on");
        lending.set(true)?;
        assert!(Lending::new(folder.path(), Lent::default()).on());
        let (kept, left) = (CancellationToken::new(), CancellationToken::new());
        lending.sessions().push(("a".to_owned(), kept.clone()));
        lending.sessions().push(("b".to_owned(), left.clone()));
        lending.keep_only(&["a"]);
        assert!(!kept.is_cancelled() && left.is_cancelled());
        lending.set(false)?;
        assert!(kept.is_cancelled());
        assert!(!Lending::new(folder.path(), Lent::default()).on());
        Ok(())
    }
}
