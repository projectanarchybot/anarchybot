//! "Remover o servidor": five minutes in which it can still be given up, then the program starts
//! again only to erase what the server kept, and is taken away by the way it was installed.
//! Nothing is erased while a server uses the data, and only what a server makes itself.

use std::{
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use anarchy_core::{CoreError, now};
use anarchy_platform::{files::private_options, start_outside_service};
use anarchy_store::{Store, StoreError};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use tokio::{
    sync::watch,
    time::{sleep, timeout},
};
use tokio_util::sync::CancellationToken;

use crate::{App, DATABASE, elsewhere, moving, pulse, updating};

/// Says, inside the data, that they are to be erased. It is the last of them to go.
const MARKER: &str = "removal.json";
/// The time to give up.
const WAIT: Duration = Duration::from_secs(5 * 60);
/// A copy downloaded this recently is the one from before removing.
const COPY_IS_OF_NOW: i64 = 10 * 60 * 1000;
/// The longest the download of that copy is waited for.
const COPY_WITHIN: Duration = Duration::from_secs(10 * 60);
/// For the screens to hear that the erasing started.
const TOLD: Duration = Duration::from_secs(2);
/// What the installer says while taking the program away, beside the data and not inside.
const LOG: &str = "anarchy-bot-removal.log";
/// What is typed for a server with no name.
const UNNAMED: &str = "anarchy";

/// Everything a server makes in its data. Nothing else of that folder is ever erased.
const KEPT: [&str; 47] = [
    "accounts",
    "alive",
    "alive.unfinished",
    "anarchy.db",
    "anarchy.db-journal",
    "anarchy.db-shm",
    "anarchy.db-wal",
    "anarchy.db.lock",
    "anywhere",
    "assembly",
    "assistant",
    "backups",
    // The turn at the copies, on Windows.
    "backups.turn",
    "brought-copy",
    "brought-copy.unfinished",
    "browser",
    "changes",
    "codex",
    "documents",
    "elsewhere",
    "files",
    "going-back",
    "going-back.unfinished",
    "happened.json",
    "happened.unfinished",
    "heard",
    "links",
    "moments",
    "noting",
    "options.txt",
    "own-copy",
    "programs",
    "received",
    "restoring-copy",
    "root.pem",
    "server.log",
    "server.pid",
    "setup",
    "tls",
    "tools",
    "update",
    "vault.key",
    "vaults",
    "visits",
    "voice",
    "removal.unfinished",
    "guard.log",
];

/// What the folder of the attached files holds besides one folder of each conversation.
const BESIDE_CONVERSATIONS: [&str; 3] = [".bin", ".incoming", ".sized"];

/// How this server is taken off the machine.
#[derive(Debug, Clone, Default)]
pub struct Uninstall {
    /// The installer that put the program here, which takes it away again.
    pub installer: Option<PathBuf>,
    /// The system that changes the program of a server installed for all takes it away.
    pub by_system: bool,
    /// How long it can be given up. Five minutes when not said.
    pub wait: Option<Duration>,
}

/// What is written down before erasing, so that a removal cut in the middle is finished.
#[derive(Debug, Serialize, Deserialize)]
struct Marker {
    files: PathBuf,
    conversations: Vec<String>,
    installer: Option<PathBuf>,
    #[serde(default)]
    by_system: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Copying {
        /// The person is to download the copy, which is what is waited for.
        by_person: bool,
    },
    /// When the erasing starts.
    Waiting(i64),
    Erasing,
}

#[derive(Debug)]
pub(crate) struct Removal {
    how: Uninstall,
    /// The folder of the attached files, which may be outside the data.
    files: PathBuf,
    asked: Mutex<Option<(Stage, CancellationToken)>>,
    /// When a copy was last downloaded, and whether all of it.
    downloaded: watch::Sender<Option<(i64, bool)>>,
}

/// What the screens of the owners show of a removal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Shown {
    /// Absent while the copy is being made.
    #[serde(skip_serializing_if = "Option::is_none")]
    at: Option<i64>,
    /// The copy is waited for from the person, who downloads it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    download: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    erasing: bool,
    /// The program goes too.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    program_goes: bool,
}

impl Removal {
    pub(crate) fn new(how: Uninstall, files: PathBuf) -> Self {
        Self {
            how,
            files,
            asked: Mutex::default(),
            downloaded: watch::Sender::new(None),
        }
    }

    fn asked(&self) -> MutexGuard<'_, Option<(Stage, CancellationToken)>> {
        // Nothing done under this lock can panic.
        self.asked.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn shown(&self) -> Option<Shown> {
        let stage = self.asked().as_ref().map(|(stage, _)| *stage)?;
        Some(Shown {
            at: match stage {
                Stage::Waiting(at) => Some(at),
                Stage::Copying { .. } | Stage::Erasing => None,
            },
            download: stage == Stage::Copying { by_person: true },
            erasing: stage == Stage::Erasing,
            program_goes: self.how.installer.is_some() || self.how.by_system,
        })
    }

    /// Told when a download of a copy ends.
    pub(crate) fn downloaded(&self, whole: bool) {
        self.downloaded.send_replace(Some((now(), whole)));
    }

    /// Takes the one place there is for a removal.
    fn begin(&self) -> Result<CancellationToken, CoreError> {
        let mut asked = self.asked();
        if asked.is_some() {
            return Err(CoreError::Busy);
        }
        let give_up = CancellationToken::new();
        *asked = Some((Stage::Copying { by_person: false }, give_up.clone()));
        Ok(give_up)
    }

    /// Goes on to `stage`, unless it was given up meanwhile. Under the lock, so that giving up and
    /// going on never both happen.
    fn go_on(&self, give_up: &CancellationToken, stage: Stage) -> bool {
        let mut asked = self.asked();
        let still = !give_up.is_cancelled();
        if still {
            *asked = Some((stage, give_up.clone()));
        }
        still
    }

    /// Gives up what was asked, unless the erasing already started.
    ///
    /// # Errors
    ///
    /// Fails when it is too late.
    pub(crate) fn give_up(&self) -> Result<(), CoreError> {
        let mut asked = self.asked();
        match asked.take() {
            Some((Stage::Erasing, give_up)) => {
                *asked = Some((Stage::Erasing, give_up));
                Err(CoreError::Busy)
            }
            Some((_, give_up)) => {
                give_up.cancel();
                Ok(())
            }
            None => Ok(()),
        }
    }
}

/// Starts the removal that was asked for on the screen: the copy first, unless told not to, then
/// the time to give up.
pub(crate) async fn ask(app: &Arc<App>, name: &str, copy: bool) -> Result<(), CoreError> {
    let called = app.server_name().await?;
    let called = called.as_deref().unwrap_or(UNNAMED);
    if name.trim().to_lowercase() != called.to_lowercase() {
        return Err(CoreError::Invalid("that is not the name of this server"));
    }
    let give_up = app.removal.begin()?;
    app.hub.mark_changed();
    if copy {
        let kept = tokio::select! {
            () = give_up.cancelled() => return Ok(()),
            kept = copy_first(app, &give_up) => kept,
        };
        if !matches!(kept, Ok(true)) {
            drop_removal(app, &give_up);
            return Err(kept.err().unwrap_or(CoreError::NotCopied));
        }
    }
    let wait = app.removal.how.wait.unwrap_or(WAIT);
    let at = now().saturating_add(i64::try_from(wait.as_millis()).unwrap_or(i64::MAX));
    if app.removal.go_on(&give_up, Stage::Waiting(at)) {
        app.hub.mark_changed();
        let waiting = Arc::clone(app);
        app.spawn(async move {
            tokio::select! {
                () = give_up.cancelled() => {}
                () = sleep(wait) => {
                    if let Err(error) = erase(&waiting, &give_up).await {
                        tracing::error!("could not start removing the server: {error:#}");
                        drop_removal(&waiting, &give_up);
                    }
                }
            }
        });
    }
    Ok(())
}

/// Forgets a removal that cannot go on, unless another was asked since.
fn drop_removal(app: &App, give_up: &CancellationToken) {
    let mut asked = app.removal.asked();
    if !give_up.is_cancelled() {
        *asked = None;
    }
    drop(asked);
    app.hub.mark_changed();
}

/// The copy from before removing: sent where copies go, or else downloaded by the person.
/// Whether it was kept.
async fn copy_first(app: &App, give_up: &CancellationToken) -> Result<bool, CoreError> {
    if app.core.copy_place().await?.is_some() {
        app.backups.make(&app.core, &app.history).await;
        if app.backups.failed().await {
            return Ok(false);
        }
        return Ok(elsewhere::send_now(app).await.is_ok());
    }
    let downloaded = app.removal.downloaded.subscribe();
    if app
        .removal
        .go_on(give_up, Stage::Copying { by_person: true })
    {
        app.hub.mark_changed();
    }
    Ok(downloaded_whole(downloaded, now() - COPY_IS_OF_NOW).await)
}

/// Whether a whole copy was downloaded since `since`, or the next one asked for is. One that
/// failed before does not count against the one that goes on.
async fn downloaded_whole(
    mut downloaded: watch::Receiver<Option<(i64, bool)>>,
    since: i64,
) -> bool {
    let whole = |copy: Option<(i64, bool)>| copy.is_some_and(|(at, whole)| whole && at >= since);
    if whole(*downloaded.borrow_and_update()) {
        return true;
    }
    let next = timeout(COPY_WITHIN, downloaded.changed()).await;
    matches!(next, Ok(Ok(()))) && whole(*downloaded.borrow())
}

/// Writes down what is to be erased and has the program start again, which erases it before
/// anything is opened.
async fn erase(app: &App, give_up: &CancellationToken) -> Result<()> {
    let marker = Marker {
        files: app.removal.files.clone(),
        conversations: app.core.conversation_ids().await?,
        installer: app.removal.how.installer.clone(),
        by_system: app.removal.how.by_system,
    };
    // The last moment to give up: from here it is written down, and done even when cut.
    if !app.removal.go_on(give_up, Stage::Erasing) {
        return Ok(());
    }
    pulse::write(&app.data.join(MARKER), &marker)?;
    app.hub.mark_changed();
    sleep(TOLD).await;
    app.program.restart.cancel();
    Ok(())
}

/// What is left to do once the data are erased.
#[derive(Debug)]
pub struct Left {
    data: PathBuf,
    installer: Option<PathBuf>,
    by_system: bool,
}

impl Left {
    /// Has the program taken away: by the system on a server installed for all, by the installer
    /// when one put it here. It goes on after this one.
    ///
    /// # Errors
    ///
    /// Fails when the system cannot be asked or the installer cannot be started.
    pub fn take_program_away(&self) -> Result<()> {
        if self.by_system {
            return updating::ask_removal(&self.data).context("could not ask to remove it");
        }
        let Some(installer) = &self.installer else {
            return Ok(());
        };
        let words = ["uninstall", "--delete-data", "--yes"].map(OsString::from);
        let (shell, args) = installer_run(installer, &words);
        let log = private_options()
            .write(true)
            .create(true)
            .truncate(true)
            .open(self.data.with_file_name(LOG))?;
        start_outside_service(Path::new(shell), &args, log).context("could not remove it")?;
        Ok(())
    }
}

/// The program that runs an installer, and what it is given to run it with `words`.
#[must_use]
pub fn installer_run(installer: &Path, words: &[OsString]) -> (&'static str, Vec<OsString>) {
    let windows = installer.extension().is_some_and(|kind| kind == "ps1");
    let (shell, mut args): (_, Vec<OsString>) = if windows {
        let options = ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"];
        ("powershell.exe", options.map(Into::into).to_vec())
    } else {
        ("sh", Vec::new())
    };
    args.push(installer.into());
    args.extend_from_slice(words);
    (shell, args)
}

/// Erases what a removal asked for, before anything of the data is opened. Nothing when none was.
///
/// # Errors
///
/// Fails while another server uses the data, or when something cannot be erased. It is tried
/// again at the next start.
pub fn finish_removal(data: &Path) -> Result<Option<Left>> {
    let marker = data.join(MARKER);
    let written = match fs::read(&marker) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        written => written?,
    };
    let asked: Marker =
        serde_json::from_slice(&written).context("the note of the removal is damaged")?;
    let database = data.join(DATABASE);
    match database.is_file().then(|| Store::open(&database)) {
        Some(Err(StoreError::InUse)) => return Err(StoreError::InUse.into()),
        Some(Ok(store)) => store.close(),
        // One that is damaged goes all the same.
        Some(Err(_)) | None => {}
    }
    for folder in asked
        .conversations
        .iter()
        .map(String::as_str)
        .chain(BESIDE_CONVERSATIONS)
    {
        gone(&asked.files.join(folder))?;
    }
    // Only when the server left nothing else there.
    let _ = fs::remove_dir(&asked.files);
    for name in KEPT {
        gone(&data.join(name))?;
    }
    for entry in fs::read_dir(data)? {
        let entry = entry?;
        if named_by_the_server(&entry.file_name().to_string_lossy()) {
            gone(&entry.path())?;
        }
    }
    fs::remove_file(marker)?;
    let _ = fs::remove_dir(data);
    Ok(Some(Left {
        data: data.to_owned(),
        installer: asked.installer,
        by_system: asked.by_system,
    }))
}

/// A name the server makes with a time or by chance in it: the database kept aside or being
/// built beside the one in use, and the copy made to move to another computer.
fn named_by_the_server(name: &str) -> bool {
    let beside_the_database = name
        .strip_prefix(DATABASE)
        .is_some_and(|rest| rest.starts_with('.'));
    let to_move = name.strip_prefix(moving::SCRATCH).is_some_and(|rest| {
        rest.split_once('.').is_some_and(|(id, _)| {
            id.len() == 32 && id.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
    });
    beside_the_database || to_move
}

/// Takes away a file or a folder when it is there. A link goes, and not what it leads to.
fn gone(path: &Path) -> io::Result<()> {
    let found = match path.symlink_metadata() {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        found => found?,
    };
    if found.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

#[cfg(test)]
mod tests {
    use anyhow::ensure;

    use super::*;

    fn put(path: &Path) -> io::Result<()> {
        fs::create_dir_all(path.parent().unwrap_or(path))?;
        fs::write(path, "x")
    }

    fn marked(data: &Path, files: &Path, installer: Option<PathBuf>) -> io::Result<()> {
        pulse::write(
            &data.join(MARKER),
            &Marker {
                files: files.to_owned(),
                conversations: vec!["c1".to_owned()],
                installer,
                by_system: false,
            },
        )
    }

    #[test]
    fn only_what_a_server_makes_is_erased() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let (data, files) = (folder.path().join("data"), folder.path().join("files"));
        put(&data.join("backups/anarchy-1.db"))?;
        put(&data.join("vault.key"))?;
        put(&data.join("mine.txt"))?;
        // What is named after the time or by chance, and what Windows puts beside a folder.
        let made = [
            "backups.turn",
            "anarchy.db.before-restore-5",
            "anarchy.db.before-restore-5.files/c1/a.png",
            "moving-0123456789abcdef0123456789abcdef.db",
        ];
        for name in made {
            put(&data.join(name))?;
        }
        put(&data.join("moving-day.txt"))?;
        put(&files.join("c1/a.png"))?;
        put(&files.join(".bin/c2/b.png"))?;
        put(&files.join("photos/c.png"))?;
        marked(&data, &files, None)?;

        ensure!(finish_removal(&data)?.is_some());

        ensure!(!data.join("backups").exists() && !data.join("vault.key").exists());
        ensure!(!files.join("c1").exists() && !files.join(".bin").exists());
        for name in made {
            ensure!(!data.join(name).exists(), "{name} was left");
        }
        ensure!(data.join("mine.txt").is_file() && data.join("moving-day.txt").is_file());
        ensure!(files.join("photos/c.png").is_file());
        // Done once: nothing is asked any more.
        ensure!(finish_removal(&data)?.is_none());
        Ok(())
    }

    #[test]
    fn one_cut_in_the_middle_is_finished_at_the_next_start() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let data = folder.path().join("data");
        let files = data.join("files");
        put(&files.join("c1/a.png"))?;
        put(&data.join("tools/claude"))?;
        marked(&data, &files, None)?;
        // As a removal killed after the first of it leaves it.
        fs::remove_dir_all(&files)?;

        ensure!(finish_removal(&data)?.is_some());

        ensure!(!data.exists(), "something was left");
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn what_a_link_leads_to_stays() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let (data, theirs) = (folder.path().join("data"), folder.path().join("theirs"));
        put(&theirs.join("kept.txt"))?;
        put(&data.join("tools/claude"))?;
        std::os::unix::fs::symlink(&theirs, data.join("programs"))?;
        std::os::unix::fs::symlink(&theirs, data.join("tools/link"))?;
        marked(&data, &data.join("files"), None)?;

        ensure!(finish_removal(&data)?.is_some());

        ensure!(theirs.join("kept.txt").is_file());
        ensure!(!data.exists());
        Ok(())
    }

    #[test]
    fn a_data_folder_another_server_uses_is_left_alone() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let data = folder.path();
        let held = Store::open(&data.join(DATABASE))?;
        marked(data, &data.join("files"), None)?;

        ensure!(finish_removal(data).is_err());

        ensure!(data.join(DATABASE).is_file());
        held.close();
        ensure!(finish_removal(data)?.is_some());
        Ok(())
    }

    #[tokio::test]
    async fn a_download_that_failed_before_does_not_stop_the_one_going_on() -> Result<()> {
        let (ended, downloaded) = watch::channel(Some((now(), false)));
        let waiting = tokio::spawn(downloaded_whole(downloaded, now() - COPY_IS_OF_NOW));
        tokio::task::yield_now().await;
        ended.send_replace(Some((now(), true)));
        ensure!(waiting.await?);
        Ok(())
    }

    #[test]
    fn each_installer_is_run_by_its_shell() {
        let words = ["uninstall".into()];
        let (shell, args) = installer_run(Path::new("/a/install.sh"), &words);
        assert_eq!(
            (shell, args),
            ("sh", vec!["/a/install.sh".into(), "uninstall".into()])
        );
        let (shell, args) = installer_run(Path::new("install.ps1"), &words);
        assert_eq!(shell, "powershell.exe");
        assert_eq!(args.len(), 6);
    }
}
