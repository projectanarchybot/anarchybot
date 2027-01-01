//! The program itself: looking for a newer one in our page of releases, changing to it, and
//! asking to be started again. What is run is only ever what matches the sum of the file a release
//! is signed by (see [`channel`]), it is tried against a copy of the database before it takes the
//! place of this one, and it is watched over in its first minutes (see [`watch`]). Where the server
//! may not write its program, it asks the system to (see [`swapper`]), or keeps the newer one in the
//! data of a container (see [`volume`]).

mod apk;
mod back;
mod calm;
mod channel;
mod kept;
mod notes;
mod store_list;
mod swapper;
mod volume;
mod watch;

use std::{
    env::consts::EXE_SUFFIX,
    ffi::OsString,
    fs,
    io::{self, Write as _},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Arc, Mutex, Once, PoisonError, atomic::AtomicU64},
    time::Duration,
};

use anarchy_core::{Core, CoreError, now};
use anarchy_platform::{
    files::{create_private_folder, private_options},
    program as desktop,
};
use anarchy_store::{Backup, Looking, PersonId, backups};
use anarchy_tools::{DownloadError, Http, Wanted, download, read};
use anyhow::{Context, Result, bail, ensure};
use axum::{extract, http::StatusCode};
use tokio::{
    process::Command,
    time::{Instant, timeout},
};
use tokio_util::sync::CancellationToken;

use crate::{
    App, DATABASE, Packaged, Updates, alone, usage_map,
    wire::{ProgramChanges, ProgramState},
};
use kept::{Keeping, Noted};

pub(crate) use apk::{
    APP, APP_FILE, APP_INSTALL, file as app_file, install as app_install, offered as app_offered,
};
pub(crate) use back::WentBack;
pub(crate) use calm::night;
pub(crate) use channel::is_newer;
pub(crate) use notes::WhatChanged;
use store_list::kept as kept_store_list;
use swapper::Answer;
pub use volume::IMAGE_PROGRAM;
use watch::start_guard;
pub use watch::{Alive, GuardPace, guard, running_since};

/// The number of this program.
pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Where, inside the data folder, what a change needs is kept.
pub(crate) const FOLDER: &str = "update";

/// Where the releases are. Only a test takes another, and only of this machine.
const RELEASES: &str = "https://github.com/projectanarchybot/anarchybot/releases";
/// The public keys that sign them, the main one and the spare.
const KEYS: &str = include_str!("../release-keys.txt");
/// A file beside the program that names releases of this machine and their keys, to try installers
/// with. Whoever can write it there can write the program itself.
const TEST_RELEASES: &str = "test-releases";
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
/// Those who are there when the program is to start again are told this long before.
const WARNING: Duration = Duration::from_secs(2 * 60);
/// What each of them may ask for on top of it.
const MORE: i64 = 10 * 60 * 1000;
/// For the screens to hear of a start that is not warned about.
const TOLD: Duration = Duration::from_millis(300);

/// What the package of this computer is called in a release. One of the system has the name of the
/// archive with its own ending.
fn package(packaged: Option<&Packaged>) -> String {
    let archive = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "anarchy-bot-linux-x64.tar.gz",
        ("linux", "aarch64") => "anarchy-bot-linux-arm64.tar.gz",
        ("macos", "aarch64") => "anarchy-bot-macos-arm64.tar.gz",
        ("macos", "x86_64") => "anarchy-bot-macos-x64.tar.gz",
        ("windows", "x86_64") => "anarchy-bot-windows-x64.zip",
        _ => "",
    };
    match (packaged, archive.strip_suffix(".tar.gz")) {
        (Some(packaged), Some(name)) => format!("{name}.{}", packaged.kind),
        _ => archive.to_owned(),
    }
}

/// Where the owner asks to update with no socket, which is closed to an app too old for this server:
/// a post of nothing, answered `202` or, when it cannot be done now, `409`. It never changes.
pub(crate) const PATH: &str = "/program/update";

/// Asks to update, as `updateProgram` does.
pub(crate) async fn asked(extract::State(app): extract::State<Arc<App>>) -> StatusCode {
    match app.update_program(By::Person, None) {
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
    /// The installer of the system did not open for its new package.
    Installer,
}

impl Problem {
    /// As the answer of whoever changes the program names it.
    fn named(word: &str) -> Option<Self> {
        [Self::Unreachable, Self::Checksum, Self::Start, Self::Write]
            .into_iter()
            .find(|problem| problem.name() == word)
    }

    fn name(self) -> &'static str {
        match self {
            Self::Unreachable => "unreachable",
            Self::Checksum => "checksum",
            Self::Start => "start",
            Self::Write => "write",
            Self::Installer => "installer",
        }
    }
}

#[derive(Debug, Clone)]
struct Release {
    version: String,
    /// The one of the file that named it.
    channel: String,
    address: String,
    bytes: u64,
    sha256: String,
    /// It may be taken without anyone asking: its turn came and it was not gone back from.
    itself: bool,
    changes: WhatChanged,
}

/// Who looks for a new version, or changes to one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum By {
    /// Sees a version from the first day, and may take it.
    Person,
    /// Only takes, and by itself only shows, what reached this server's turn.
    Itself,
}

#[derive(Debug, Default)]
struct State {
    newer: Option<Release>,
    busy: Option<Busy>,
    problem: Option<Problem>,
    restarting: Option<Restarting>,
}

/// The program is about to start again, as the screens say it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub(crate) struct Restarting {
    at: i64,
    /// It starts again as a newer version.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    update: bool,
}

#[derive(Debug)]
pub(crate) struct Program {
    /// This program, as a file.
    path: PathBuf,
    releases: String,
    keys: Vec<channel::Key>,
    /// Those of the list of the store.
    list_keys: Vec<channel::Key>,
    /// Where what a change needs is put, and the last good file of a release is kept.
    folder: PathBuf,
    /// Where the attachments are, which going back needs.
    files: PathBuf,
    kept: Keeping,
    /// Said once: that with no key nothing is taken.
    unsigned: Once,
    /// Inside a container the program is changed with the image.
    contained: bool,
    /// On a server installed by command, which may not write its program.
    managed: bool,
    /// The folder where the system answers, when it changes the program as asked.
    updater: Option<PathBuf>,
    /// Inside a container, where a newer program is kept in the data.
    in_volume: bool,
    /// The system's own package installed it, and is what writes over it.
    packaged: Option<Packaged>,
    state: Mutex<State>,
    /// The app of Android of this version, once the signed file told of it.
    app: apk::Kept,
    /// Cancelled when the server is to be started again.
    pub(crate) restart: CancellationToken,
    /// Cancelled when who waits for the bots wants it at once.
    at_once: Mutex<CancellationToken>,
    /// How long those who are there are warned.
    warning: Duration,
}

/// A file of a release and what proves it, both whole. `None` when the release has no such file.
async fn with_signature(
    http: &Http,
    address: &str,
    longest: usize,
) -> Result<Option<(Vec<u8>, Vec<u8>)>, DownloadError> {
    let bytes = match read(http, address, longest).await {
        Err(DownloadError::Missing) => return Ok(None),
        bytes => bytes?,
    };
    match read(http, &format!("{address}.sig"), LONGEST_SIGNATURE).await {
        Err(DownloadError::Missing) => Err(DownloadError::Checksum),
        signature => Ok(Some((bytes, signature?))),
    }
}

impl Program {
    /// # Errors
    ///
    /// Fails when another place of releases is given that is not of this machine, or when a key
    /// cannot be read. Keys are only given with such another place, to test with.
    pub(crate) fn new(updates: Updates, folder: PathBuf, files: PathBuf) -> Result<Self> {
        let Updates {
            program,
            releases,
            keys,
            list_keys,
            contained,
            managed,
            updater,
            in_volume,
            packaged,
            warning,
        } = updates;
        let path = match program {
            Some(program) => program,
            None => std::env::current_exe()?,
        };
        let (releases, keys) = match releases {
            Some(releases) => (Some(releases), keys),
            None => match test_releases(&path) {
                Some((releases, keys)) => (Some(releases), Some(keys)),
                None => (None, keys),
            },
        };
        let (releases, keys, list_keys) = match releases {
            None => (
                RELEASES.to_owned(),
                KEYS.to_owned(),
                store_list::KEYS.to_owned(),
            ),
            Some(other) => {
                ensure!(
                    other.starts_with("http://127.0.0.1:"),
                    "releases are only taken from GitHub or from this machine"
                );
                (
                    other,
                    keys.unwrap_or_else(|| KEYS.to_owned()),
                    list_keys.unwrap_or_else(|| store_list::KEYS.to_owned()),
                )
            }
        };
        Ok(Self {
            path,
            releases,
            keys: channel::keys(&keys)?,
            list_keys: channel::keys(&list_keys)?,
            kept: Keeping::open(&folder),
            folder,
            files,
            unsigned: Once::new(),
            contained,
            managed,
            updater,
            in_volume,
            packaged,
            state: Mutex::default(),
            app: apk::Kept::default(),
            restart: CancellationToken::new(),
            at_once: Mutex::new(CancellationToken::new()),
            warning: warning.unwrap_or(WARNING),
        })
    }

    /// What a change of the program left half done or has no use for, while none is going on.
    /// The program of before, which is the one to go back to, is not among them.
    pub(crate) fn leftovers(&self) -> Vec<PathBuf> {
        if self.state().busy.is_some() {
            return Vec::new();
        }
        let mut left = vec![self.folder.join("try"), self.folder.join("new")];
        let name = package(self.packaged.as_ref());
        if !name.is_empty() {
            left.push(self.folder.join(&name));
            left.push(self.folder.join(format!("{name}.part")));
        }
        if let Ok(places) = places(&self.path) {
            for (_, place) in places {
                left.extend([".new", ".bad"].map(|end| with_end(&place, end)));
            }
        }
        left.retain(|path| path.symlink_metadata().is_ok());
        left
    }

    /// Whether the program is changed from outside, and not by itself.
    fn changed_outside(&self) -> bool {
        self.contained || (self.managed && self.updater.is_none())
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn restarting(&self) -> Option<Restarting> {
        self.state().restarting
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
        // The screens were told of a start that a change not made no longer brings.
        state.restarting = None;
        state.problem = problem;
    }

    /// Takes the list of the store kept from before, while it is still good.
    pub(crate) fn restore_store_list(&self, core: &Core) {
        kept_store_list(&self.folder, &self.list_keys, core);
    }

    /// The newer version of the program that was found, when there is one.
    fn newer_version(&self) -> Option<String> {
        self.state()
            .newer
            .as_ref()
            .map(|newer| newer.version.clone())
    }

    pub(crate) async fn report(&self, core: &Core) -> Result<ProgramState, CoreError> {
        // Read first: once a look is over, when it was is already kept.
        let (newer, busy, problem) = {
            let state = self.state();
            (state.newer.clone(), state.busy, state.problem)
        };
        let looking = core.looking().await?;
        let kept = self.kept.get();
        let later = |version: &String| is_newer(version, VERSION);
        // Of the newer one when there is one, and otherwise of the one that runs.
        let changes = match &newer {
            Some(release) => Some((release.version.clone(), release.changes.clone())),
            None => kept
                .notes
                .filter(|noted| noted.version == VERSION)
                .map(|noted| (noted.version, noted.changes)),
        };
        Ok(ProgramState {
            version: VERSION,
            latest: newer.map(|release| release.version),
            looked_at: looking.looked_at,
            self_update: looking.self_update,
            at_night: looking.at_night,
            test: looking.test,
            contained: self.changed_outside(),
            packaged: self.packaged.is_some(),
            busy,
            problem,
            changes: changes
                .filter(|(_, changes)| !changes.is_empty())
                .map(|(version, changes)| ProgramChanges { version, changes }),
            stopped: kept.stopped.filter(later),
            went_back: back::went(&self.folder).filter(|went| later(&went.version)),
        })
    }

    /// The file of the releases of a channel, when there is one that can be taken as true.
    async fn told(&self, channel: &str) -> Result<Option<channel::Channel>, DownloadError> {
        if self.keys.is_empty() {
            self.unsigned.call_once(|| {
                tracing::warn!("this program carries no key of releases: it takes no update");
            });
            return Ok(None);
        }
        let release = "latest/download";
        let Some((told, bytes, signature)) = self.signed_file(release, channel).await? else {
            return Ok(None);
        };
        // An older file than one already seen may name a version found to be bad since.
        if told.serial < channel::seen(&self.folder, channel) {
            return Err(DownloadError::Checksum);
        }
        channel::keep(&self.folder, channel, &bytes, &signature)?;
        Ok(Some(told))
    }

    /// The file of a channel in one release, whole and signed by a key of ours, with what proves
    /// it. `None` when that release has none.
    async fn signed_file(
        &self,
        release: &str,
        channel: &str,
    ) -> Result<Option<(channel::Channel, Vec<u8>, Vec<u8>)>, DownloadError> {
        let http = Http::new().map_err(|_| DownloadError::Network)?;
        let file = channel::file(channel);
        let address = format!("{}/{release}/{file}", self.releases);
        // Nothing was released yet.
        let Some((bytes, signature)) = with_signature(&http, &address, LONGEST_ANSWER).await?
        else {
            return Ok(None);
        };
        let told = channel::signed(&bytes, &signature, &self.keys, channel)
            .ok_or(DownloadError::Checksum)?;
        Ok(Some((told, bytes, signature)))
    }

    /// The file that names the newest version this server may hear of. Whoever takes the ones
    /// still being tried takes the others too, once they pass those.
    async fn newest(&self, test: bool) -> Result<Option<channel::Channel>, DownloadError> {
        let stable = self.told(channel::STABLE).await?;
        if !test {
            return Ok(stable);
        }
        let tried = self.told(channel::TEST).await?;
        Ok(match (stable, tried) {
            (Some(stable), Some(tried)) if tried.passes(&stable) => Some(tried),
            (stable, tried) => stable.or(tried),
        })
    }

    /// The newer release this server is to know of, after a look by `by`.
    async fn newer(&self, test: bool, by: By) -> Result<Option<Release>, DownloadError> {
        let Some(told) = self.newest(test).await? else {
            return Ok(None);
        };
        let package = package(self.packaged.as_ref());
        let offer = told
            .offer(VERSION, &package)
            .map_err(|_| DownloadError::Checksum)?;
        let went = back::went(&self.folder).map(|went| went.version);
        Ok(self.kept.change(|kept| {
            if let Some(changes) = told.changes_of(VERSION) {
                kept.notes = Some(Noted {
                    version: VERSION.to_owned(),
                    changes: changes.clone(),
                });
            }
            kept.stopped = kept
                .shown
                .clone()
                .filter(|shown| told.stopped.contains(shown) && is_newer(shown, VERSION));
            let release = offer.and_then(|offer| {
                let itself = offer.share >= kept.draw(&offer.version)
                    && went.as_ref() != Some(&offer.version);
                // One already shown stays, whatever the share says since.
                let seen =
                    by == By::Person || itself || kept.shown.as_ref() == Some(&offer.version);
                seen.then(|| Release {
                    address: format!("{}/download/v{}/{}", self.releases, offer.version, package),
                    bytes: offer.bytes,
                    sha256: offer.sha256,
                    version: offer.version,
                    channel: told.name().to_owned(),
                    itself,
                    changes: told.changes().clone(),
                })
            });
            if let Some(release) = &release {
                kept.shown = Some(release.version.clone());
                kept.stopped = None;
            }
            release
        }))
    }
}

impl App {
    /// Looks for a newer program, in the background. Returns `false` when it is busy with itself.
    pub(crate) fn look_for_program(self: &Arc<Self>, by: By) -> bool {
        if !self.program.take(Busy::Looking) {
            return false;
        }
        let app = Arc::clone(self);
        self.spawn(async move {
            let problem = app.looked(by).await.err();
            app.program.done(problem);
        });
        true
    }

    async fn looked(&self, by: By) -> Result<(), Problem> {
        let looking = self.core.looking().await.map_err(|error| {
            tracing::error!(%error, "could not read which versions are wanted");
            Problem::Write
        })?;
        // Whoever asks to look, looks at the store too.
        if by == By::Person {
            self.refresh_store_list().await;
        }
        let newer = self
            .program
            .newer(looking.test, by)
            .await
            .map_err(problem_of)?;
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
    pub(crate) fn update_program(self: &Arc<Self>, by: By, asker: Option<PersonId>) -> bool {
        if self.program.changed_outside()
            // A package of the system opens the installer in front of whoever is there.
            || (by == By::Itself && self.program.packaged.is_some())
            // The one that runs is still to prove itself, and is what going back would put back. The
            // system sees to that by itself.
            || (self.program.updater.is_none() && watch::pending(&self.program.folder, now()))
            || !self.program.take(Busy::Updating)
        {
            return false;
        }
        let app = Arc::clone(self);
        // Not given up halfway when the server stops: the files are changed whole or not at all.
        self.tasks.spawn(async move {
            match app.updated(by, asker.as_ref()).await {
                // The new one starts as any restart does: when no bot is at work.
                Ok(true) => {
                    app.program.done(None);
                    app.restart_as(false, true, asker);
                }
                Ok(false) => app.program.done(None),
                Err(problem) => app.program.done(Some(problem)),
            }
        });
        true
    }

    /// Whether the program was changed.
    async fn updated(self: &Arc<Self>, by: By, asker: Option<&PersonId>) -> Result<bool, Problem> {
        self.looked(by).await?;
        let looking_for_test = self.core.looking().await.is_ok_and(|looking| looking.test);
        let newer = self.program.state().newer.clone();
        let Some(release) = newer.filter(|release| by == By::Person || release.itself) else {
            return Ok(false);
        };
        if let Some(updater) = &self.program.updater {
            self.be_changed(updater, release, looking_for_test, asker)
                .await?;
            return Ok(false);
        }
        if let Some(packaged) = &self.program.packaged {
            self.hand_to_system(packaged, &release).await?;
            return Ok(false);
        }
        let beside = &self.program.folder;
        let trial = beside.join("try");
        let new = beside.join("new");
        // What a try before left is of no use.
        let _ = fs::remove_dir_all(&trial);
        let _ = fs::remove_dir_all(&new);
        let written = |_: io::Error| Problem::Write;
        fs::create_dir_all(&trial).map_err(written)?;
        fs::create_dir_all(&new).map_err(written)?;
        let packed = beside.join(package(None));
        bring(&release, &packed, &self.stop).await?;
        let copy = self.copy_database(&trial).await.map_err(|error| {
            tracing::error!(%error, "could not copy the database before the change");
            Problem::Write
        })?;
        let changed = match try_out(&packed, &new, &trial).await {
            Ok(()) if self.program.in_volume => volume::keep(beside, &release.channel, &packed),
            Ok(()) => self
                .program
                .keep_the_one_there_is()
                .and_then(|()| replace(&new, &self.program.path)),
            Err(error) => {
                // A sum that was right of a file that was not: it is fetched again the next time.
                let _ = fs::remove_file(&packed);
                tracing::error!(error = %format!("{error:#}"), "the new version did not start");
                return Err(Problem::Start);
            }
        };
        let _ = fs::remove_file(&packed);
        changed.map_err(|error| {
            tracing::error!(%error, "could not write the new version");
            Problem::Write
        })?;
        self.program.changed_to(release, copy);
        Ok(true)
    }

    /// Asks the system to change the program, and follows what it answers until it has, which ends
    /// this server. The data is copied, and the bots are waited for, once the new one is here.
    async fn be_changed(
        self: &Arc<Self>,
        updater: &Path,
        release: Release,
        test: bool,
        asker: Option<&PersonId>,
    ) -> Result<(), Problem> {
        let written = |error: io::Error| {
            tracing::error!(%error, "could not ask for the new version");
            Problem::Write
        };
        let asked = swapper::ask(&self.program.folder, test).map_err(written)?;
        let mut release = Some(release);
        let mut until = Instant::now() + swapper::TO_ANSWER;
        loop {
            tokio::select! {
                // The system is changing the program: this server is being stopped.
                () = self.stop.cancelled() => return Ok(()),
                () = tokio::time::sleep(WAIT) => {}
            }
            match swapper::answered_since(updater, asked) {
                Some(Answer::Failed(problem)) => return Err(problem),
                Some(Answer::Current | Answer::Done | Answer::Back) => return Ok(()),
                Some(Answer::Ready) if release.is_some() => {
                    if let Some(release) = release.take() {
                        self.get_ready(release, asker).await?;
                    }
                    swapper::go(&self.program.folder).map_err(written)?;
                    until = Instant::now() + swapper::TO_CHANGE;
                }
                Some(Answer::Working) if release.is_some() => {
                    until = until.max(Instant::now() + swapper::TO_FETCH);
                }
                _ => {}
            }
            if Instant::now() > until {
                tracing::error!("the system did not change the program");
                return Err(Problem::Write);
            }
        }
    }

    /// Before the program is changed from under this server: the bots are let finish, as before
    /// any restart, and the data is copied.
    async fn get_ready(
        self: &Arc<Self>,
        release: Release,
        asker: Option<&PersonId>,
    ) -> Result<(), Problem> {
        let hurried = self.program.hurried().clone();
        self.program.hold(true);
        self.cleared(&hurried, true, asker).await;
        self.program.hold(false);
        let copy = self.latest_copy().await.map_err(|error| {
            tracing::error!(error = %format!("{error:#}"), "could not copy the database");
            Problem::Write
        })?;
        self.program.changed_to(release, copy);
        Ok(())
    }

    /// Waits until no bot is at work, and warns whoever is there besides `asker`, unless
    /// `hurried`.
    async fn cleared(&self, hurried: &CancellationToken, update: bool, asker: Option<&PersonId>) {
        let waiting = async {
            self.bots_done().await;
            let present = self.hub.present();
            if present.keys().any(|person| Some(person) != asker) {
                self.warn(update).await;
                // Bots may have started meanwhile.
                self.bots_done().await;
            }
        };
        tokio::select! {
            () = hurried.cancelled() => {}
            () = waiting => {}
        }
    }

    /// Leaves the new package of the system where its installer reads it, and opens it there,
    /// which asks the person for the password. The server takes no power for this.
    async fn hand_to_system(&self, packaged: &Packaged, release: &Release) -> Result<(), Problem> {
        let folder = packaged.downloads.as_ref().unwrap_or(&self.program.folder);
        fs::create_dir_all(folder).map_err(|_| Problem::Write)?;
        let file = folder.join(package(Some(packaged)));
        bring(release, &file, &self.stop).await?;
        let opened = match &packaged.opener {
            Some(opener) => Command::new(opener)
                .arg(&file)
                .stdin(Stdio::null())
                .status()
                .await
                .and_then(|ended| match ended.success() {
                    true => Ok(()),
                    false => Err(io::Error::other("the installer did not open")),
                }),
            None => {
                let file = file.to_string_lossy().into_owned();
                tokio::task::spawn_blocking(move || desktop::open_in_browser(&file))
                    .await
                    .unwrap_or_else(|error| Err(io::Error::other(error)))
            }
        };
        opened.map_err(|error| {
            tracing::error!(%error, "could not open the package");
            Problem::Installer
        })
    }

    /// Makes a copy of the database, kept with the others, and another in `trial`.
    async fn copy_database(&self, trial: &Path) -> Result<Backup> {
        let latest = self.latest_copy().await?;
        let (copy, trial) = (latest.path.clone(), trial.join(DATABASE));
        tokio::task::spawn_blocking(move || fs::copy(copy, trial)).await??;
        Ok(latest)
    }

    async fn latest_copy(&self) -> Result<Backup> {
        self.backups.make(&self.core, &self.history).await;
        let folder = self.backups.folder().to_owned();
        tokio::task::spawn_blocking(move || backups(&folder)?.pop().context("no copy was made"))
            .await?
    }

    /// Asks for the server to be started again, once no bot is at work unless `at_once`.
    pub(crate) fn restart(self: &Arc<Self>, at_once: bool) {
        self.restart_as(at_once, false, None);
    }

    /// As [`Self::restart`]. When somebody besides `asker` is there, they are warned first.
    pub(crate) fn restart_as(
        self: &Arc<Self>,
        at_once: bool,
        update: bool,
        asker: Option<PersonId>,
    ) {
        let hurried = {
            let hurried = self.program.hurried();
            if at_once {
                hurried.cancel();
            }
            hurried.clone()
        };
        if !self.program.take(Busy::Restarting) {
            // One that waits hears of the hurry. A program busy with something else is not waited for.
            if at_once && self.program.state().busy != Some(Busy::Restarting) {
                self.program.restart.cancel();
            }
            return;
        }
        let app = Arc::clone(self);
        self.spawn(async move {
            app.cleared(&hurried, update, asker.as_ref()).await;
            app.tell_restarting(update, now());
            tokio::time::sleep(TOLD).await;
            app.program.restart.cancel();
        });
    }

    async fn bots_done(&self) {
        while self
            .core
            .at_work(None)
            .await
            .is_ok_and(|bots| !bots.is_empty())
        {
            tokio::time::sleep(WAIT).await;
        }
    }

    /// Says on the screens that the program starts again, and waits until then. More time may be
    /// asked meanwhile.
    async fn warn(&self, update: bool) {
        let warning = i64::try_from(self.program.warning.as_millis()).unwrap_or(i64::MAX);
        self.tell_restarting(update, now().saturating_add(warning));
        loop {
            let at = self
                .program
                .restarting()
                .map_or(0, |restarting| restarting.at);
            let Ok(left) = u64::try_from(at - now()) else {
                break;
            };
            if left == 0 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(left).min(WAIT)).await;
        }
    }

    fn tell_restarting(&self, update: bool, at: i64) {
        self.program.state().restarting = Some(Restarting { at, update });
        self.hub.mark_changed();
    }

    /// Ten minutes more before a start that was warned about.
    pub(crate) fn postpone_restart(&self) {
        let mut state = self.program.state();
        let Some(restarting) = state.restarting.as_mut() else {
            return;
        };
        restarting.at = restarting.at.max(now()).saturating_add(MORE);
        drop(state);
        self.hub.mark_changed();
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
        alone::tidy(&app).await;
        let Ok(looking) = app.core.looking().await else {
            continue;
        };
        // Turned off by the owner, nothing is asked by itself.
        if looking.self_update {
            app.refresh_store_list_when_due().await;
        }
        if looking.looked_at.is_none_or(|at| now() - at >= LOOK_AFTER)
            && app.program.take(Busy::Looking)
        {
            let problem = app.looked(By::Itself).await.err();
            app.program.done(problem);
        }
        let waiting = app.program.state().newer.as_ref().is_some_and(|r| r.itself);
        let by_itself = !app.program.changed_outside() && app.program.packaged.is_none();
        if looking.self_update && waiting && by_itself {
            app.take_when_calm(looking.at_night).await;
        }
    }
}

/// How often it is looked whether the package manager wrote over the program.
const REPLACED_EVERY: Duration = Duration::from_secs(10);

/// Where a package of the system installed the program, it is written over under the server that
/// runs, which then starts again in the new one, once no bot is at work and after a backup.
pub(crate) async fn watch_replaced(app: Arc<App>, stop: CancellationToken) {
    if app.program.packaged.is_none() {
        return;
    }
    let written = || {
        let file = fs::metadata(&app.program.path).ok()?;
        Some((file.modified().ok()?, file.len()))
    };
    let started = written();
    loop {
        tokio::select! {
            () = stop.cancelled() => return,
            () = tokio::time::sleep(REPLACED_EVERY) => {}
        }
        // Gone is being removed, which ends the server by itself.
        if written().is_some_and(|now| Some(now) != started) {
            break;
        }
    }
    app.backups.make(&app.core, &app.history).await;
    app.restart_as(false, true, None);
}

impl App {
    async fn take_when_calm(self: &Arc<Self>, at_night: bool) {
        let unused = self.hub.present().is_empty()
            && self
                .core
                .at_work(None)
                .await
                .is_ok_and(|bots| bots.is_empty());
        let zone = match self.core.house_zone().await {
            Ok(zone) => zone,
            Err(error) => {
                tracing::warn!(%error, "could not tell the hour of the house");
                return;
            }
        };
        let turn = self
            .program
            .kept
            .change(|kept| calm::turn(&mut kept.nights, at_night, unused, now(), &zone));
        match turn {
            calm::Turn::Update => {
                self.update_program(By::Itself, None);
            }
            calm::Turn::Tell => self.core.update_is_waiting(),
            calm::Turn::Wait => {}
        }
    }

    /// Changes which versions are taken and when.
    pub(crate) async fn set_updates(
        self: &Arc<Self>,
        at_night: bool,
        test: bool,
    ) -> Result<(), CoreError> {
        let looking = self.core.looking().await?;
        self.core
            .set_looking(Looking {
                at_night,
                test,
                ..looking
            })
            .await?;
        self.program.kept.change(|kept| {
            kept.nights = calm::Nights::default();
            // What was found is of the other channel, and going from the test one to the stable
            // one takes nothing older: it waits for that one to pass it.
            if test != looking.test {
                (kept.shown, kept.stopped) = (None, None);
            }
        });
        if test != looking.test {
            self.program.state().newer = None;
            self.look_for_program(By::Itself);
        }
        Ok(())
    }
}

impl Program {
    fn hurried(&self) -> std::sync::MutexGuard<'_, CancellationToken> {
        self.at_once.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// While the system is about to change the program, the card says it waits for the bots, and
    /// "now" ends the wait. The one hurried before is of another time.
    fn hold(&self, holding: bool) {
        let mut state = self.state();
        state.busy = Some(if holding {
            Busy::Restarting
        } else {
            Busy::Updating
        });
        drop(state);
        if !holding {
            *self.hurried() = CancellationToken::new();
        }
    }

    /// Keeps a copy of the program that runs, to watch over the one that takes its place.
    fn keep_the_one_there_is(&self) -> io::Result<()> {
        create_private_folder(&self.folder)?;
        let kept = watch::guard_program(&self.folder, VERSION);
        for entry in fs::read_dir(&self.folder)?.flatten() {
            let name = entry.file_name();
            // One that still runs stays.
            if name.to_string_lossy().starts_with("guard-") && entry.path() != kept {
                let _ = fs::remove_file(entry.path());
            }
        }
        fs::copy(&self.path, kept)?;
        Ok(())
    }

    /// Notes that the program was changed to `release`, over the database `copy` was made of.
    fn changed_to(&self, release: Release, copy: Backup) {
        self.kept.change(|kept| {
            kept.notes = Some(Noted {
                version: release.version.clone(),
                changes: release.changes,
            });
            (kept.shown, kept.stopped) = (None, None);
            kept.nights = calm::Nights::default();
        });
        let watched = watch::Watch {
            from: VERSION.to_owned(),
            to: release.version,
            // Empty where another changes it, and no watcher of ours is started.
            program: match self.updater.is_some() || self.in_volume {
                true => PathBuf::new(),
                false => self.path.clone(),
            },
            files: self.files.clone(),
            copy: Some((copy.path, copy.at)),
            up: false,
            up_since: None,
            falls: 0,
        };
        if let Err(error) = watch::begin(&self.folder, &watched) {
            tracing::error!(%error, "the new version is not watched over");
        }
    }
}

/// Downloads the package of a release into `file`, which is left only when its sum is right.
async fn bring(release: &Release, file: &Path, stop: &CancellationToken) -> Result<(), Problem> {
    let http = Http::new().map_err(|_| Problem::Unreachable)?;
    let wanted = Wanted {
        address: &release.address,
        bytes: Some(release.bytes),
        sum: Some(&release.sha256),
    };
    let done = AtomicU64::new(0);
    let arrives = download(&http, wanted, file, &done, stop);
    timeout(DOWNLOAD_WITHIN, arrives)
        .await
        .map_err(|_| Problem::Unreachable)?
        .map_err(problem_of)
}

/// The releases and keys named beside `program`, of a try of an installer.
fn test_releases(program: &Path) -> Option<(String, String)> {
    let told = fs::read_to_string(program.with_file_name(TEST_RELEASES)).ok()?;
    let (releases, keys) = told.split_once('\n')?;
    Some((releases.trim().to_owned(), keys.to_owned()))
}

/// Run by whoever may write the program, for a server that asked: looks for a newer release by the
/// keys this program carries, never one lower than this, and leaves its package in `into`. Says
/// `newer <version>`, `current` or `failed <why>`.
pub async fn fetch_update(into: &Path, test: bool) -> String {
    let fetched = async {
        create_private_folder(into).map_err(|_| Problem::Write)?;
        let folder = into.to_owned();
        let program =
            Program::new(Updates::default(), folder.clone(), folder).map_err(|error| {
                tracing::error!(error = %format!("{error:#}"), "the releases cannot be read");
                Problem::Unreachable
            })?;
        let newer = program.newer(test, By::Person).await.map_err(problem_of)?;
        let Some(release) = newer else {
            return Ok(None);
        };
        bring(&release, &into.join("package"), &CancellationToken::new()).await?;
        Ok::<_, Problem>(Some(release.version))
    };
    match fetched.await {
        Ok(Some(version)) => format!("newer {version}"),
        Ok(None) => "current".to_owned(),
        Err(problem) => format!("failed {}", Problem::name(problem)),
    }
}

/// Asks the system that changes the program of a server to take it away.
pub(crate) fn ask_removal(data: &Path) -> io::Result<()> {
    swapper::ask_removal(&data.join(FOLDER))
}

/// A newer program kept in the data of a container that stays up is taken to be well.
pub(crate) async fn prove_by_time(data: PathBuf, stop: CancellationToken) {
    volume::proven_after(data.join(FOLDER), volume::STAYS_UP, stop).await;
}

/// Before the data is opened: when whoever changes the program put the one of before back, the
/// data is put back too if this one cannot read it, and the version is not taken again by itself.
pub(crate) fn settle(data: &Path, updates: &Updates) {
    let folder = data.join(FOLDER);
    let gone_back = match &updates.updater {
        Some(updater) => swapper::went_back(updater),
        None => updates.in_volume && volume::gone_back(&folder),
    };
    if let Some(watch) = watch::read(&folder).filter(|_| gone_back)
        && let Err(error) = back::note(data, &watch)
    {
        tracing::error!(error = %format!("{error:#}"), "the data of before was not put back");
    }
}

/// Run by the program of the image of a container with the words it was run with: becomes the newer
/// program kept in the data, when there is one. Comes back when there is none.
pub fn hand_to_kept(args: &[OsString]) {
    let keys = std::env::current_exe()
        .ok()
        .map(|program| test_releases(&program).map_or_else(|| KEYS.to_owned(), |(_, keys)| keys));
    if let Some(Ok(keys)) = keys.map(|keys| channel::keys(&keys)) {
        volume::hand_over(&keys, args);
    }
}

/// Starts the watcher over the version that runs, when it is still being tried out, as after the
/// computer was turned off in its first minutes.
pub fn guard_if_watching(data: &Path, args: &[OsString]) {
    let watched = watch::read(&data.join(FOLDER));
    if watched.is_some_and(|watch| watch.to == VERSION) {
        start_guard(data, args);
    }
}

/// Before the server is started again in the version just put in place: copies the database as it
/// is at this moment, with no server using it, and starts the watcher over that version.
pub fn hand_over(data: &Path, files: Option<&Path>, args: &[OsString]) {
    let folder = data.join(FOLDER);
    let change = watch::read(&folder).filter(|w| w.from == VERSION && w.up_since.is_none());
    if change.is_none() {
        return;
    }
    let copied =
        crate::back_up(data, files).and_then(|()| Ok(backups(&data.join(crate::BACKUPS))?.pop()));
    match copied {
        // The one made before the change stays when no other can be made now.
        Ok(Some(copy)) => {
            watch::change(&folder, |watch| watch.copy = Some((copy.path, copy.at)));
        }
        Ok(None) => {}
        Err(error) => tracing::error!(%error, "could not copy the data before the restart"),
    }
    start_guard(data, args);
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

/// The programs of a release, each with its name in a package and its place beside `program`,
/// which is the server and keeps its name, whatever it is.
fn places(program: &Path) -> io::Result<impl Iterator<Item = (String, PathBuf)>> {
    let folder = program
        .parent()
        .ok_or_else(|| io::Error::other("no folder"))?;
    let named = program
        .file_name()
        .ok_or_else(|| io::Error::other("no name"))?;
    Ok(PROGRAMS.iter().enumerate().map(move |(at, name)| {
        let name = format!("{name}{EXE_SUFFIX}");
        let place = match at {
            0 => folder.join(named),
            _ => folder.join(&name),
        };
        (name, place)
    }))
}

/// Puts the programs of `new` where this one is, each written beside and then changed at once.
/// The ones there were stay, with `.old` added. All change, or none.
fn replace(new: &Path, program: &Path) -> io::Result<()> {
    let mut changed: Vec<PathBuf> = Vec::new();
    let put = places(program)?.try_for_each(|(name, to)| {
        let from = new.join(name);
        if !from.exists() {
            return Ok(());
        }
        let beside = with_end(&to, ".new");
        fs::copy(&from, &beside)?;
        if to.exists() {
            fs::rename(&to, with_end(&to, ".old"))?;
        }
        // Before the new one is put there: were that to fail, there would be no program at all.
        changed.push(to.clone());
        fs::rename(beside, to)
    });
    if put.is_err() {
        for to in changed {
            // What cannot be undone here is left as it came.
            let _ = fs::rename(with_end(&to, ".old"), to);
        }
    }
    put
}

/// Puts back the programs that [`replace`] kept, moving the ones in their place aside.
fn restore_programs(program: &Path) -> io::Result<()> {
    places(program)?.try_for_each(|(_, place)| {
        let old = with_end(&place, ".old");
        if !old.exists() {
            return Ok(());
        }
        if place.exists() {
            fs::rename(&place, with_end(&place, ".bad"))?;
        }
        fs::rename(old, place)
    })
}

/// Writes a file of ours whole or not at all.
fn write_whole(path: &Path, content: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        create_private_folder(folder)?;
    }
    let unfinished = with_end(path, ".new");
    let mut file = private_options()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&unfinished)?;
    file.write_all(content)?;
    file.sync_all()?;
    fs::rename(unfinished, path)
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
            let updates = Updates {
                program: Some(PathBuf::new()),
                releases: releases.map(str::to_owned),
                ..Updates::default()
            };
            Program::new(updates, PathBuf::new(), PathBuf::new())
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

        restore_programs(&temp.path().join(&server))?;

        for name in [&server, &voice] {
            assert_eq!(fs::read_to_string(temp.path().join(name))?, "old");
        }
        let gone = fs::read_to_string(temp.path().join(format!("{server}.bad")))?;
        assert_eq!(gone, "new");
        Ok(())
    }
}
