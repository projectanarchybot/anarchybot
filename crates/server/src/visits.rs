//! A visit of whoever helps with the server: a link made on the machine, good once, that lets
//! them look after it without reading anything, until a moment of the clock of the server. Only the
//! hash of each token is left, as the name of a file that holds that moment, so that the program
//! beside the server makes and ends visits without writing to the data of the running one. They
//! outlive a restart, and never their moment.

use std::{
    collections::HashSet,
    fs,
    io::{self, ErrorKind},
    ops::RangeInclusive,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicI64, Ordering},
    },
    time::Duration,
};

use anarchy_core::{Who, now};
use anarchy_store::{BrowserId, PersonId, Role};
use anyhow::{Context, Result, ensure};
use tokio::{sync::Notify, time::timeout};

use crate::{App, access, links::hashed, private_folder};

const FOLDER: &str = "visits";
/// A link not followed yet.
const LINK: &str = "link-";
/// Somebody who came in by one, named by the hash of their cookie.
const INSIDE: &str = "in-";
const TOKEN_BYTES: usize = 32;
const MINUTES: RangeInclusive<u32> = 5..=240;
/// How soon an end asked beside the server is seen. Looked for only while somebody is inside.
const LOOK_EVERY: Duration = Duration::from_millis(500);

/// Makes a link that lets whoever follows it, once, help with the server of `data`, reached at
/// `address`, for `minutes` from now.
///
/// # Errors
///
/// Fails when there is no server at `data`, `address` is not one or `minutes` is not from 5 to 240.
pub fn visit_link(data: &Path, address: &str, minutes: u32) -> Result<String> {
    ensure!(MINUTES.contains(&minutes), "a visit lasts 5 to 240 minutes");
    ensure!(data.is_dir(), "there is no data at {}", data.display());
    let address = access::address(address)?;
    let token = access::random_hex::<TOKEN_BYTES>()?;
    let ends = now() + i64::from(minutes) * 60_000;
    let folder = data.join(FOLDER);
    private_folder(&folder)?;
    fs::write(folder.join(named(LINK, &hashed(&token))), ends.to_string())
        .context("could not keep the link")?;
    Ok(format!("{address}/enter?visit={token}"))
}

/// Ends every visit of the server of `data`, and every link not followed yet.
///
/// # Errors
///
/// Fails when there is no server at `data` or a visit cannot be taken away.
pub fn end_visits(data: &Path) -> Result<()> {
    ensure!(data.is_dir(), "there is no data at {}", data.display());
    end_all(&data.join(FOLDER)).context("could not end the visits")
}

fn named(kind: &str, hash: &str) -> String {
    format!("{kind}{hash}")
}

fn end_all(folder: &Path) -> io::Result<()> {
    for file in files(folder)? {
        remove(&file)?;
    }
    Ok(())
}

fn files(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let found = match fs::read_dir(folder) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        found => found?,
    };
    found.map(|one| Ok(one?.path())).collect()
}

/// Gone already is as good.
pub(crate) fn remove(file: &Path) -> io::Result<()> {
    match fs::remove_file(file) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// The moment a file holds, when it could be read.
fn written(file: &Path) -> Option<i64> {
    fs::read_to_string(file).ok()?.parse().ok()
}

/// When the visit of a file ends, while that is still to come.
fn ends(file: &Path) -> Option<i64> {
    written(file).filter(|ends| *ends > now())
}

/// The visits of a running server.
pub(crate) struct Visits {
    folder: PathBuf,
    /// When the last of those inside ends, as last looked: 0 while nobody is.
    until: AtomicI64,
    /// Somebody came in or left.
    stirred: Notify,
}

/// Somebody who just came in.
pub(crate) struct Entered {
    pub(crate) token: String,
    pub(crate) seconds: i64,
}

impl Visits {
    pub(crate) fn new(data: &Path) -> Self {
        Self {
            folder: data.join(FOLDER),
            until: AtomicI64::new(0),
            stirred: Notify::new(),
        }
    }

    /// Spends the link of this token. `None` when it is not good.
    pub(crate) fn enter(&self, token: &str) -> Result<Option<Entered>> {
        let link = self.folder.join(named(LINK, &hashed(token)));
        let ends = ends(&link);
        // Of two who follow it together, only one takes the file away.
        let (true, Some(ends)) = (fs::remove_file(&link).is_ok(), ends) else {
            return Ok(None);
        };
        let token = access::random_hex::<TOKEN_BYTES>()?;
        let inside = self.folder.join(named(INSIDE, &hashed(&token)));
        fs::write(inside, ends.to_string()).context("could not keep the visit")?;
        self.stirred.notify_one();
        // Rounded up, so that the cookie does not end before the visit, which the server judges.
        let seconds = (ends - now() + 999) / 1000;
        Ok(Some(Entered { token, seconds }))
    }

    /// The visit whose cookie holds this token.
    pub(crate) fn who(&self, token: &str) -> Option<Who> {
        let browser: BrowserId = hashed(token).parse().ok()?;
        self.is_inside(&browser).then(|| Who {
            browser,
            person: PersonId::visitor(),
            role: Role::Visitor,
            answers: false,
        })
    }

    pub(crate) fn is_inside(&self, browser: &BrowserId) -> bool {
        ends(&self.folder.join(named(INSIDE, browser.as_str()))).is_some()
    }

    /// When the help going on ends.
    pub(crate) fn until(&self) -> Option<i64> {
        Some(self.until.load(Ordering::Relaxed)).filter(|until| *until > now())
    }

    pub(crate) fn end_all(&self) -> io::Result<()> {
        let ended = end_all(&self.folder);
        self.stirred.notify_one();
        ended
    }

    /// Who is inside and until when. What is over is taken away.
    fn look(&self) -> io::Result<Vec<(BrowserId, i64)>> {
        let mut inside = Vec::new();
        for file in files(&self.folder)? {
            // One still being written holds no moment yet, and is left for the next look.
            let Some(ends) = written(&file) else {
                continue;
            };
            if ends <= now() {
                remove(&file)?;
                continue;
            }
            let name = file.file_name().and_then(|name| name.to_str());
            let browser = name.and_then(|name| name.strip_prefix(INSIDE)?.parse().ok());
            inside.extend(browser.map(|browser| (browser, ends)));
        }
        Ok(inside)
    }
}

/// Ends the tabs of each visit at its moment, or when it is ended, and tells the others whether
/// somebody is helping.
pub(crate) async fn watch(app: Arc<App>) {
    let visits = &app.visits;
    let mut open = HashSet::new();
    let mut told = 0;
    loop {
        let inside = visits.look().unwrap_or_else(|error| {
            tracing::warn!(%error, "could not look at the visits");
            Vec::new()
        });
        let until = inside.iter().map(|(_, ends)| *ends).max().unwrap_or(0);
        let first = inside.iter().map(|(_, ends)| *ends).min();
        let now_open: HashSet<BrowserId> = inside.into_iter().map(|(browser, _)| browser).collect();
        let gone: Vec<BrowserId> = open.difference(&now_open).cloned().collect();
        if !gone.is_empty() {
            app.hub.expel(&gone);
        }
        if until != told {
            told = until;
            visits.until.store(until, Ordering::Relaxed);
            app.hub.mark_changed();
        }
        open = now_open;
        match first {
            None => visits.stirred.notified().await,
            Some(first) => {
                let left = u64::try_from(first - now()).unwrap_or(0);
                let wait = LOOK_EVERY.min(Duration::from_millis(left));
                // Either way it is time to look again.
                let _ = timeout(wait, visits.stirred.notified()).await;
            }
        }
    }
}
