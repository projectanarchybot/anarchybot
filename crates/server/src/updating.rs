//! The program itself: looking for a newer one in our page of releases, changing to it, and
//! asking to be started again. What is run is only ever what matches the sum of the file a release
//! is signed by (see [`channel`]), and it is tried against a copy of the database before it takes
//! the place of this one.

mod channel;

use std::{
    env::consts::EXE_SUFFIX,
    fs, io,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Arc, Mutex, Once, PoisonError, atomic::AtomicU64},
    time::Duration,
};

use anarchy_core::{Core, CoreError, now};
use anarchy_store::{Looking, backups};
use anarchy_tools::{DownloadError, Http, Wanted, download, read};
use anyhow::{Context, Result, bail, ensure};
use axum::{extract, http::StatusCode};
use tokio::{process::Command, time::timeout};
use tokio_util::sync::CancellationToken;

use crate::{App, DATABASE, usage_map, wire::ProgramState};

/// Where the releases are. Only a test takes another, and only of this machine.
const RELEASES: &str = "https://github.com/projectanarchybot/anarchybot/releases";
/// The public keys that sign them, the main one and the spare.
const KEYS: &str = include_str!("../release-keys.txt");
/// The programs a release brings, without what the system ends them with.
const PROGRAMS: [&str; 3] = ["anarchy-bot", "anarchy-voice", "anarchy-botw"];
/// Far more than the file of one release and its signature take.
const LONGEST_ANSWER: usize = 1024 * 1024;
const LONGEST_SIGNATURE: usize = 1024;
const DOWNLOAD_WITHIN: Duration = Duration::from_secs(30 * 60);
/// How long a new program has to open a copy of the database and say it is well.
const TRY_WITHIN: Duration = Duration::from_secs(60);
const LOOK_AFTER: i64 = 24 * 60 * 60 * 1000;
/// How often it is looked whether there is something to do by itself.
const EVERY: Duration = Duration::from_secs(60 * 60);
/// How often it is looked whether the bots ended, for who waits to restart.
const WAIT: Duration = Duration::from_millis(500);

/// What the package of this computer is called in a release.
fn package() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "anarchy-bot-linux-x64.tar.gz",
        ("linux", "aarch64") => "anarchy-bot-linux-arm64.tar.gz",
        ("macos", "aarch64") => "anarchy-bot-macos-arm64.tar.gz",
        ("macos", "x86_64") => "anarchy-bot-macos-x64.tar.gz",
        ("windows", "x86_64") => "anarchy-bot-windows-x64.zip",
        _ => "",
    }
}

/// Where the owner asks to update with no socket, which is closed to an app too old for this server:
/// a post of nothing, answered `202` or, when it cannot be done now, `409`. It never changes.
pub(crate) const PATH: &str = "/program/update";

/// Asks to update, as `updateProgram` does.
pub(crate) async fn asked(extract::State(app): extract::State<Arc<App>>) -> StatusCode {
    match app.update_program() {
        true => StatusCode::ACCEPTED,
        false => StatusCode::CONFLICT,
    }
}

/// What the program is doing to itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Busy {
    Looking,
    Updating,
    /// Waiting for the bots, or ending.
    Restarting,
}

/// What kept the last try from going through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Problem {
    Unreachable,
    /// What came is not what was published.
    Checksum,
    /// The new one did not start, and this one goes on.
    Start,
    /// It could not be written beside this one.
    Write,
}

#[derive(Debug, Clone)]
struct Release {
    version: String,
    address: String,
    bytes: u64,
    sha256: String,
}

#[derive(Debug, Default)]
struct State {
    newer: Option<Release>,
    busy: Option<Busy>,
    problem: Option<Problem>,
}

#[derive(Debug)]
pub(crate) struct Program {
    /// This program, as a file.
    path: PathBuf,
    releases: String,
    keys: Vec<channel::Key>,
    /// Where what a change needs is put, and the last good file of a release is kept.
    folder: PathBuf,
    /// Said once: that with no key nothing is taken.
    unsigned: Once,
    /// Inside a container the program is changed with the image.
    contained: bool,
    state: Mutex<State>,
    /// Cancelled when the server is to be started again.
    pub(crate) restart: CancellationToken,
    /// Cancelled when who waits for the bots wants it at once.
    at_once: Mutex<CancellationToken>,
}

impl Program {
    /// # Errors
    ///
    /// Fails when another place of releases is given that is not of this machine, or when a key
    /// cannot be read. Keys are only given with such another place, to test with.
    pub(crate) fn new(
        path: PathBuf,
        releases: Option<String>,
        keys: Option<String>,
        contained: bool,
        folder: PathBuf,
    ) -> Result<Self> {
        let (releases, keys) = match releases {
            None => (RELEASES.to_owned(), KEYS.to_owned()),
            Some(other) => {
                ensure!(
                    other.starts_with("http://127.0.0.1:"),
                    "releases are only taken from GitHub or from this machine"
                );
                (other, keys.unwrap_or_else(|| KEYS.to_owned()))
            }
        };
        Ok(Self {
            path,
            releases,
            keys: channel::keys(&keys)?,
            folder,
            unsigned: Once::new(),
            contained,
            state: Mutex::default(),
            restart: CancellationToken::new(),
            at_once: Mutex::new(CancellationToken::new()),
        })
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes the program for one thing, when it is doing none.
    fn take(&self, busy: Busy) -> bool {
        let mut state = self.state();
        if state.busy.is_some() {
            return false;
        }
        state.busy = Some(busy);
        state.problem = None;
        true
    }

    fn done(&self, problem: Option<Problem>) {
        let mut state = self.state();
        state.busy = None;
        state.problem = problem;
    }

    pub(crate) async fn report(&self, core: &Core) -> Result<ProgramState, CoreError> {
        // Read first: once a look is over, when it was is already kept.
        let (latest, busy, problem) = {
            let state = self.state();
            let latest = state.newer.as_ref().map(|release| release.version.clone());
            (latest, state.busy, state.problem)
        };
        let looking = core.looking().await?;
        Ok(ProgramState {
            version: env!("CARGO_PKG_VERSION"),
            latest,
            looked_at: looking.looked_at,
            self_update: looking.self_update,
            contained: self.contained,
            busy,
            problem,
        })
    }

    /// The release that is newer than this program and has a package of this computer.
    async fn newer(&self) -> Result<Option<Release>, DownloadError> {
        if self.keys.is_empty() {
            self.unsigned.call_once(|| {
                tracing::warn!("this program carries no key of releases: it takes no update");
            });
            return Ok(None);
        }
        let http = Http::new().map_err(|_| DownloadError::Network)?;
        let told = format!("{}/latest/download/{}", self.releases, channel::FILE);
        let bytes = match read(&http, &told, LONGEST_ANSWER).await {
            // Nothing was released yet.
            Err(DownloadError::Missing) => return Ok(None),
            bytes => bytes?,
        };
        let signature = match read(&http, &format!("{told}.sig"), LONGEST_SIGNATURE).await {
            Err(DownloadError::Missing) => return Err(DownloadError::Checksum),
            signature => signature?,
        };
        let told =
            channel::signed(&bytes, &signature, &self.keys).ok_or(DownloadError::Checksum)?;
        // An older file than one already seen may name a version found to be bad since.
        if told.serial < channel::seen(&self.folder) {
            return Err(DownloadError::Checksum);
        }
        channel::keep(&self.folder, &bytes, &signature)?;
        let offer = told
            .offer(env!("CARGO_PKG_VERSION"), package())
            .map_err(|_| DownloadError::Checksum)?;
        Ok(offer.map(|offer| Release {
            address: format!(
                "{}/download/v{}/{}",
                self.releases,
                offer.version,
                package()
            ),
            version: offer.version,
            bytes: offer.bytes,
            sha256: offer.sha256,
        }))
    }
}

impl App {
    /// Looks for a newer program, in the background. Returns `false` when it is busy with itself.
    pub(crate) fn look_for_program(self: &Arc<Self>) -> bool {
        if !self.program.take(Busy::Looking) {
            return false;
        }
        let app = Arc::clone(self);
        self.spawn(async move {
            let problem = app.looked().await.err();
            app.program.done(problem);
        });
        true
    }

    async fn looked(&self) -> Result<(), Problem> {
        let newer = self.program.newer().await.map_err(problem_of)?;
        self.program.state().newer = newer;
        let looked = async {
            let looking = self.core.looking().await?;
            let looked_at = Some(now());
            self.core
                .set_looking(Looking {
                    looked_at,
                    ..looking
                })
                .await
        };
        if let Err(error) = looked.await {
            tracing::warn!(%error, "could not note that a new version was looked for");
        }
        Ok(())
    }

    /// Changes to the newer program, in the background, and asks to be started again. Returns
    /// `false` when it cannot be asked now.
    pub(crate) fn update_program(self: &Arc<Self>) -> bool {
        if self.program.contained || !self.program.take(Busy::Updating) {
            return false;
        }
        let app = Arc::clone(self);
        // Not given up halfway when the server stops: the files are changed whole or not at all.
        self.tasks.spawn(async move {
            match app.updated().await {
                // The new one starts as any restart does: when no bot is at work.
                Ok(true) => {
                    app.program.done(None);
                    app.restart(false);
                }
                Ok(false) => app.program.done(None),
                Err(problem) => app.program.done(Some(problem)),
            }
        });
        true
    }

    /// Whether the program was changed.
    async fn updated(&self) -> Result<bool, Problem> {
        self.looked().await?;
        let Some(release) = self.program.state().newer.clone() else {
            return Ok(false);
        };
        let beside = &self.program.folder;
        let trial = beside.join("try");
        let new = beside.join("new");
        // What a try before left is of no use.
        let _ = fs::remove_dir_all(&trial);
        let _ = fs::remove_dir_all(&new);
        let written = |_: io::Error| Problem::Write;
        fs::create_dir_all(&trial).map_err(written)?;
        fs::create_dir_all(&new).map_err(written)?;
        let packed = beside.join(package());
        let http = Http::new().map_err(|_| Problem::Unreachable)?;
        let wanted = Wanted {
            address: &release.address,
            bytes: Some(release.bytes),
            sha256: Some(&release.sha256),
        };
        let done = AtomicU64::new(0);
        let arrives = download(&http, wanted, &packed, &done, &self.stop);
        timeout(DOWNLOAD_WITHIN, arrives)
            .await
            .map_err(|_| Problem::Unreachable)?
            .map_err(problem_of)?;
        self.copy_database(&trial).await.map_err(|error| {
            tracing::error!(%error, "could not copy the database before the change");
            Problem::Write
        })?;
        let tried = try_out(&packed, &new, &trial).await;
        // A sum that was right of a file that was not: it is fetched again the next time.
        let _ = fs::remove_file(&packed);
        tried.map_err(|error| {
            tracing::error!(error = %format!("{error:#}"), "the new version did not start");
            Problem::Start
        })?;
        replace(&new, &self.program.path).map_err(|error| {
            tracing::error!(%error, "could not write the new version");
            Problem::Write
        })?;
        Ok(true)
    }

    /// Makes a copy of the database, kept with the others, and another in `trial`.
    async fn copy_database(&self, trial: &Path) -> Result<()> {
        self.backups.make(&self.core).await;
        let folder = self.backups.folder().to_owned();
        let trial = trial.join(DATABASE);
        tokio::task::spawn_blocking(move || {
            let latest = backups(&folder)?.pop().context("no copy was made")?;
            fs::copy(latest.path, trial)?;
            Ok(())
        })
        .await?
    }

    /// Asks for the server to be started again, once no bot is at work unless `at_once`.
    pub(crate) fn restart(self: &Arc<Self>, at_once: bool) {
        let hurried = {
            let hurried = self
                .program
                .at_once
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if at_once {
                hurried.cancel();
            }
            hurried.clone()
        };
        if at_once {
            self.program.restart.cancel();
        }
        if !self.program.take(Busy::Restarting) {
            return;
        }
        let app = Arc::clone(self);
        self.spawn(async move {
            while app
                .core
                .at_work(None)
                .await
                .is_ok_and(|bots| !bots.is_empty())
            {
                tokio::select! {
                    () = hurried.cancelled() => break,
                    () = tokio::time::sleep(WAIT) => {}
                }
            }
            app.program.restart.cancel();
        });
    }
}

/// Looks by itself once a day, and changes to a newer program when nobody is using it.
pub(crate) async fn by_itself(app: Arc<App>, stop: CancellationToken) {
    let every = app.usage_map.look_every.unwrap_or(EVERY);
    loop {
        tokio::select! {
            () = stop.cancelled() => break,
            () = tokio::time::sleep(every) => {}
        }
        // Once a day too, on the same clock.
        usage_map::tell(&app).await;
        let Ok(looking) = app.core.looking().await else {
            continue;
        };
        if looking.looked_at.is_none_or(|at| now() - at >= LOOK_AFTER) {
            app.look_for_program();
            continue;
        }
        let waiting = app.program.state().newer.is_some();
        let unused = app.hub.present().is_empty()
            && app
                .core
                .at_work(None)
                .await
                .is_ok_and(|bots| bots.is_empty());
        if looking.self_update && waiting && unused {
            app.update_program();
        }
    }
}

fn problem_of(error: DownloadError) -> Problem {
    match error {
        DownloadError::Checksum => Problem::Checksum,
        DownloadError::Write(_) => Problem::Write,
        DownloadError::Network | DownloadError::Missing | DownloadError::Cancelled => {
            Problem::Unreachable
        }
    }
}

/// Unpacks the package into `new` and has the server of it open the database of `trial`.
async fn try_out(packed: &Path, new: &Path, trial: &Path) -> Result<()> {
    // Every system we run on has one that reads both kinds of package.
    let unpacked = Command::new("tar")
        .arg("-xf")
        .arg(packed)
        .arg("-C")
        .arg(new)
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .status()
        .await?;
    if !unpacked.success() {
        bail!("the package could not be opened");
    }
    let server = new.join(format!("{}{EXE_SUFFIX}", PROGRAMS[0]));
    let mut command = Command::new(server);
    command
        .arg("try")
        .arg("--data")
        .arg(trial)
        .stdin(Stdio::null())
        .kill_on_drop(true);
    let answered = timeout(TRY_WITHIN, command.status())
        .await
        .context("it did not answer in time")??;
    if !answered.success() {
        bail!("it ended with {answered}");
    }
    Ok(())
}

/// Puts the programs of `new` where this one is, each written beside and then changed at once.
/// The ones there were stay, with `.old` added. All change, or none.
fn replace(new: &Path, program: &Path) -> io::Result<()> {
    let folder = program
        .parent()
        .ok_or_else(|| io::Error::other("no folder"))?;
    let named = program
        .file_name()
        .ok_or_else(|| io::Error::other("no name"))?;
    let mut changed: Vec<PathBuf> = Vec::new();
    let put = PROGRAMS.iter().try_for_each(|name| {
        let name = format!("{name}{EXE_SUFFIX}");
        let from = new.join(&name);
        // The one that runs keeps its name, whatever it is.
        let to = match changed.is_empty() {
            true => folder.join(named),
            false => folder.join(&name),
        };
        if !from.exists() {
            return Ok(());
        }
        let beside = with_end(&to, ".new");
        fs::copy(&from, &beside)?;
        if to.exists() {
            fs::rename(&to, with_end(&to, ".old"))?;
        }
        fs::rename(&beside, &to)?;
        changed.push(to);
        Ok(())
    });
    if put.is_err() {
        for to in changed {
            // What cannot be undone here is left as it came.
            let _ = fs::rename(with_end(&to, ".old"), to);
        }
    }
    put
}

fn with_end(path: &Path, end: &str) -> PathBuf {
    let mut named = path.as_os_str().to_owned();
    named.push(end);
    named.into()
}

#[cfg(test)]
mod tests {
    use anyhow::Result;

    use super::*;

    #[test]
    fn releases_are_only_taken_from_github_or_this_machine() {
        let of = |releases: Option<&str>| {
            let releases = releases.map(str::to_owned);
            Program::new(PathBuf::new(), releases, None, false, PathBuf::new())
        };

        assert!(of(Some("https://example.com/releases")).is_err());
        assert!(of(Some("http://127.0.0.1:1")).is_ok());
        assert!(of(None).is_ok());
    }

    #[test]
    fn carries_no_key_or_the_main_and_the_spare() -> Result<()> {
        let carried = channel::keys(KEYS)?.len();

        assert!(carried == 0 || carried == 2, "{carried} keys");
        Ok(())
    }

    #[test]
    fn changes_the_programs_and_keeps_the_ones_there_were() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let new = temp.path().join("new");
        fs::create_dir(&new)?;
        let server = format!("anarchy-bot{EXE_SUFFIX}");
        let voice = format!("anarchy-voice{EXE_SUFFIX}");
        for name in [&server, &voice] {
            fs::write(new.join(name), "new")?;
            fs::write(temp.path().join(name), "old")?;
        }

        replace(&new, &temp.path().join(&server))?;

        assert_eq!(fs::read_to_string(temp.path().join(&voice))?, "new");
        let kept = fs::read_to_string(temp.path().join(format!("{server}.old")))?;
        assert_eq!(kept, "old");
        Ok(())
    }
}
