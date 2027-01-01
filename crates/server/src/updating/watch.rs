//! The first ten minutes of a new version. The program that was there stays beside it as a small
//! watcher, since where nobody restarts us nothing else would: it starts the new one again when it
//! falls, and goes back when it falls twice, or when its health fails three times in a row.
//!
//! The server holds a lock for as long as it lives, which the system lets go of however it ends,
//! and says goodbye when it is asked to stop: a lock that is free without a goodbye is a fall.

use std::{
    env::consts::EXE_SUFFIX,
    ffi::OsString,
    fs::{self, File},
    io,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    path::{self, Path, PathBuf},
    process::Child,
    time::{Duration, SystemTime},
};

use anarchy_core::now;
use anarchy_platform::{
    files::{create_private_folder, private_options},
    start_apart, start_outside_service,
};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use tokio::time::{Instant, sleep};

use super::{FOLDER, VERSION, back, volume, write_whole};
use crate::health;

const WATCH: &str = "watch.json";
/// Held while the watch is read and written again.
const CHANGING: &str = "watch.lock";
/// Held by the server while it lives.
const RUNNING: &str = "running";
/// Where that server answers, apart, since a locked file cannot be read on every system.
const LISTENING: &str = "running.json";
/// Held by the watcher while it watches.
const GUARDING: &str = "guarding";
/// What the watcher says goes wrong, and what the server it starts does.
const GUARD_LOG: &str = "guard.log";
const SERVER_LOG: &str = "server.log";
/// Falls that make a version go back.
const FALLS: u8 = 2;
/// Looks at its health that fail in a row that make a version go back.
const FAILED_LOOKS: u8 = 3;

/// A version that is being tried out on the server it was put on.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Watch {
    pub(crate) from: String,
    pub(crate) to: String,
    pub(crate) program: PathBuf,
    /// Where the attachments are.
    pub(crate) files: PathBuf,
    /// The database as it was before the new version, and when.
    pub(crate) copy: Option<(PathBuf, i64)>,
    /// A server of the new version is up and has not said goodbye.
    #[serde(default)]
    pub(crate) up: bool,
    #[serde(default)]
    pub(crate) up_since: Option<i64>,
    #[serde(default)]
    pub(crate) falls: u8,
}

/// The times the watcher keeps to. Only a test takes others.
#[derive(Debug, Clone, Copy)]
pub struct GuardPace {
    pub tick: Duration,
    pub look_every: Duration,
    pub window: Duration,
    /// How long the new version has to be up, before it is taken to not start.
    pub first_up: Duration,
}

impl Default for GuardPace {
    fn default() -> Self {
        Self {
            tick: Duration::from_secs(1),
            look_every: Duration::from_secs(60),
            window: Duration::from_secs(10 * 60),
            first_up: Duration::from_secs(3 * 60),
        }
    }
}

pub(crate) fn read(folder: &Path) -> Option<Watch> {
    let bytes = fs::read(folder.join(WATCH)).ok()?;
    serde_json::from_slice(&bytes).ok()
}

pub(crate) fn begin(folder: &Path, watch: &Watch) -> io::Result<()> {
    write_whole(&folder.join(WATCH), &serde_json::to_vec(watch)?)
}

pub(crate) fn end(folder: &Path) {
    let removed = fs::remove_file(folder.join(WATCH));
    if let Err(error) = removed
        && error.kind() != io::ErrorKind::NotFound
    {
        tracing::warn!(%error, "could not end the watch over the new version");
    }
}

/// Changes the watch there is, when there is one, one at a time whoever does it.
pub(crate) fn change<T>(folder: &Path, change: impl FnOnce(&mut Watch) -> T) -> Option<T> {
    let turn = lock_file(&folder.join(CHANGING)).ok()?;
    turn.lock().ok()?;
    let mut watch = read(folder)?;
    let done = change(&mut watch);
    if let Err(error) = begin(folder, &watch) {
        tracing::warn!(%error, "could not note how the new version goes");
    }
    Some(done)
}

/// Whether a version is being tried out, and another is not to be put over it. One whose watcher
/// is long gone proved itself by still being there.
pub(crate) fn pending(folder: &Path, at: i64) -> bool {
    let long = millis(GuardPace::default().window) * 2;
    read(folder).is_some_and(|watch| watch.up_since.is_none_or(|since| at - since < long))
}

/// The copy of the program that was there, which watches over the one that took its place.
pub(crate) fn guard_program(folder: &Path, from: &str) -> PathBuf {
    folder.join(format!("guard-{from}{EXE_SUFFIX}"))
}

/// What a server holds while it lives, for whoever watches over it.
#[derive(Debug)]
pub struct Alive {
    _lock: File,
    folder: PathBuf,
}

#[derive(Debug, Serialize, Deserialize)]
struct Listening {
    pid: u32,
    address: SocketAddr,
}

impl Alive {
    /// Notes that the server of `data` is up and answers at `address`. To be called only by
    /// whoever holds the data, so that there is one.
    ///
    /// # Errors
    ///
    /// Fails when nothing can be written there.
    pub fn begin(data: &Path, address: SocketAddr) -> io::Result<Self> {
        let folder = data.join(FOLDER);
        create_private_folder(&folder)?;
        let lock = lock_file(&folder.join(RUNNING))?;
        // The watcher holds it only to see whether it is free.
        lock.lock()?;
        let told = Listening {
            pid: std::process::id(),
            address: reachable(address),
        };
        write_whole(&folder.join(LISTENING), &serde_json::to_vec(&told)?)?;
        let other = change(&folder, |watch| {
            if watch.to != VERSION {
                return true;
            }
            // The one before ended without a goodbye, and nobody counted it.
            watch.falls += u8::from(watch.up);
            watch.up = true;
            watch.up_since = Some(now());
            false
        });
        // What watched over another version is of no use.
        if other == Some(true) {
            end(&folder);
        }
        Ok(Self {
            _lock: lock,
            folder,
        })
    }

    /// Notes that the server was asked to stop, so that its ending is not a fall.
    pub fn goodbye(&self) {
        volume::proven(&self.folder);
        change(&self.folder, |watch| watch.up = false);
    }
}

/// An address a server listens at, as this machine reaches it.
fn reachable(address: SocketAddr) -> SocketAddr {
    let ip = match address.ip() {
        IpAddr::V4(ip) if ip.is_unspecified() => Ipv4Addr::LOCALHOST.into(),
        IpAddr::V6(ip) if ip.is_unspecified() => Ipv6Addr::LOCALHOST.into(),
        ip => ip,
    };
    SocketAddr::new(ip, address.port())
}

fn lock_file(path: &Path) -> io::Result<File> {
    private_options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
}

fn held(path: &Path) -> bool {
    lock_file(path).is_ok_and(|file| file.try_lock().is_err())
}

/// Since when the server of `data` has been running, when it is and this user may see it.
#[must_use]
pub fn running_since(data: &Path) -> Option<SystemTime> {
    let folder = data.join(FOLDER);
    if !held(&folder.join(RUNNING)) {
        return None;
    }
    fs::metadata(folder.join(LISTENING)).ok()?.modified().ok()
}

/// The process of the server that runs, when one does.
pub(crate) fn running(folder: &Path) -> Option<u32> {
    if !held(&folder.join(RUNNING)) {
        return None;
    }
    listening(folder).map(|told| told.pid)
}

fn listening(folder: &Path) -> Option<Listening> {
    serde_json::from_slice(&fs::read(folder.join(LISTENING)).ok()?).ok()
}

fn millis(time: Duration) -> i64 {
    i64::try_from(time.as_millis()).unwrap_or(i64::MAX)
}

/// Starts the watcher over a new version, apart, with the words the server is started with, unless
/// one watches already.
pub(crate) fn start_guard(data: &Path, args: &[OsString]) {
    let folder = data.join(FOLDER);
    // With no program of ours to put back, another watches over it.
    let Some(watch) = read(&folder).filter(|watch| !watch.program.as_os_str().is_empty()) else {
        return;
    };
    if held(&folder.join(GUARDING)) {
        return;
    }
    let mut words: Vec<OsString> = vec!["guard".into(), "--data".into(), data.into()];
    words.push("--".into());
    words.extend_from_slice(args);
    let started = File::create(folder.join(GUARD_LOG))
        .and_then(|log| start_outside_service(&guard_program(&folder, &watch.from), &words, log));
    if let Err(error) = started {
        tracing::error!(%error, "could not start the watcher over the new version");
    }
}

/// Watches over the version that was just put in the place of this program, until it proves
/// itself or is gone back from. `args` are the words the server is started with.
///
/// # Errors
///
/// Fails when it cannot go back.
pub async fn guard(data: &Path, args: &[OsString], pace: GuardPace) -> Result<()> {
    let data = path::absolute(data)?;
    let folder = data.join(FOLDER);
    let turn = lock_file(&folder.join(GUARDING)).context("could not watch")?;
    if turn.try_lock().is_err() {
        return Ok(());
    }
    let mut child: Option<Child> = None;
    // Whether the new version was seen up since it was last started.
    let mut up = false;
    let mut stopped_at: Option<Instant> = None;
    let mut waiting = Instant::now();
    let mut looked = Instant::now();
    let mut failed = 0;
    loop {
        sleep(pace.tick).await;
        let Some(watch) = read(&folder) else {
            return Ok(());
        };
        let alive = held(&folder.join(RUNNING));
        let ill = if watch.falls >= FALLS {
            true
        } else if alive {
            if !up {
                up = true;
                looked = Instant::now();
            }
            stopped_at = None;
            let proved = watch
                .up_since
                .is_some_and(|since| now() - since >= millis(pace.window));
            if proved && failed == 0 {
                end(&folder);
                back::forget(&folder);
                return Ok(());
            }
            // Until it told where it answers there is nothing to look at, and it is not ill.
            if watch.up && looked.elapsed() >= pace.look_every {
                looked = Instant::now();
                failed = if healthy(&folder).await {
                    0
                } else {
                    failed + 1
                };
            }
            failed >= FAILED_LOOKS
        } else {
            let ended = |child: &mut Child| matches!(child.try_wait(), Ok(Some(_)));
            let fell = watch.up
                || !up && (child.as_mut().is_some_and(ended) || waiting.elapsed() >= pace.first_up);
            if !fell {
                // Asked to stop: it is not ours to start. It may be started again while we look.
                let long =
                    up && stopped_at.get_or_insert_with(Instant::now).elapsed() >= pace.window;
                if long {
                    return Ok(());
                }
                continue;
            }
            let falls = change(&folder, |watch| {
                watch.falls += 1;
                watch.up = false;
                watch.falls
            });
            if falls.is_some_and(|falls| falls < FALLS) {
                child = Some(start_server(&data, &watch.program, args)?);
                (up, failed, waiting) = (false, 0, Instant::now());
                continue;
            }
            true
        };
        if ill {
            return back::go_back(&data, &watch, args).await;
        }
    }
}

/// Starts the server that is at `program` apart, as it was started.
pub(crate) fn start_server(data: &Path, program: &Path, args: &[OsString]) -> Result<Child> {
    let log = File::create(data.join(SERVER_LOG))?;
    start_apart(program, args, log).context("could not start the server again")
}

async fn healthy(folder: &Path) -> bool {
    let Some(told) = listening(folder) else {
        return false;
    };
    let looked = tokio::task::spawn_blocking(move || health::check_at(told.address).is_ok());
    looked.await.unwrap_or(false)
}
