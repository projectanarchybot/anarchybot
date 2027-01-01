//! The browser of the bots on a machine that has none: Brave, which is open (MPL-2.0), taken from
//! who makes it only when a bot first needs one, checked by the sum they publish, tried, and only
//! then used. It is kept with the data and kept in day like the programs of the tools.

use std::{
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
    pin::Pin,
    process::Stdio,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError, Weak,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use anarchy_browser::{BrowserError, Launch, Own};
use anarchy_platform::{env, files, program};
use anarchy_store::remove_folder;
use anarchy_tools::{DownloadError, Http, Wanted, archive, download, read};
use serde::Deserialize;
use tokio::{process::Command, sync::broadcast, sync::watch, time::timeout};
use tokio_util::sync::CancellationToken;

use crate::{
    Event,
    acp_tools::{InstallFailure, failure_of, make_room, written},
};

/// Where its makers say which release is the latest.
pub const BROWSER_RELEASES: &str =
    "https://api.github.com/repos/brave/brave-browser/releases/latest";
const LARGEST_LIST: usize = 4 * 1024 * 1024;
/// How long one use waits for it to arrive before saying that it is on its way.
const WAITS: Duration = Duration::from_secs(45);
/// Between two tellings of how much of it came.
const TELLS_EVERY: Duration = Duration::from_secs(1);
const OPENS_WITHIN: Duration = Duration::from_secs(60);

/// How the browser of the bots stands on a machine that has none of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserState {
    /// Downloaded before, and in use.
    Here,
    /// Comes the first time a bot needs it.
    ToCome,
    Coming {
        done: u64,
        /// Absent while its makers have not been asked yet.
        total: Option<u64>,
    },
    Failed(InstallFailure),
    /// The system lacks what it needs. `fixable` when the system itself can be asked to put it.
    Lacks {
        fixable: bool,
    },
    /// None is made for this system.
    Unmade,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Release {
    version: String,
    address: String,
    bytes: u64,
    sha256: String,
}

#[derive(Debug, Default)]
struct State {
    /// How much of the one arriving came, and of how much.
    coming: Option<(Arc<AtomicU64>, Option<u64>)>,
    failed: Option<InstallFailure>,
    /// A version that arrived and did not open, which is not taken again.
    refused: Option<String>,
    /// What the system lacks, once looked at.
    lacks: Option<Vec<String>>,
}

#[derive(Debug)]
pub(crate) struct OwnBrowser {
    /// The folder of the tools, which whoever runs them reads.
    tools: PathBuf,
    /// Starts programs as the user of the agents, where the server runs as another.
    runner: Option<PathBuf>,
    releases: String,
    sandbox: bool,
    events: broadcast::Sender<Event>,
    stop: CancellationToken,
    state: Mutex<State>,
    /// Told when a download ends.
    ended: watch::Sender<()>,
    me: Weak<Self>,
}

impl OwnBrowser {
    pub(crate) fn new(
        tools: PathBuf,
        runner: Option<PathBuf>,
        releases: String,
        sandbox: bool,
        events: broadcast::Sender<Event>,
        stop: CancellationToken,
    ) -> Arc<Self> {
        Arc::new_cyclic(|me| Self {
            tools,
            runner,
            releases,
            sandbox,
            events,
            stop,
            state: Mutex::default(),
            ended: watch::Sender::new(()),
            me: me.clone(),
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        // Nothing done under this lock can panic halfway.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn folder(&self) -> PathBuf {
        self.tools.join("browser")
    }

    fn tell(&self) {
        // With nobody listening there is nobody to tell.
        let _ = self.events.send(Event::Workspace);
    }

    /// The folders of the versions that are whole, the newest last.
    fn versions(&self) -> Vec<(Vec<u64>, PathBuf)> {
        let entries = fs::read_dir(self.folder()).into_iter().flatten().flatten();
        let mut versions: Vec<(Vec<u64>, PathBuf)> = entries
            .filter_map(|entry| {
                let version = numbers(entry.file_name().to_str()?)?;
                let folder = entry.path();
                program_in(&folder).is_file().then_some((version, folder))
            })
            .collect();
        versions.sort();
        versions
    }

    /// The folders of versions that nothing starts anymore.
    pub(crate) fn old_versions(&self) -> Vec<PathBuf> {
        let mut versions = self.versions();
        versions.pop();
        versions.into_iter().map(|(_, folder)| folder).collect()
    }

    fn lacks(&self) -> Vec<String> {
        let mut state = self.state();
        state
            .lacks
            .get_or_insert_with(|| program::browser_lacks(self.sandbox))
            .clone()
    }

    pub(crate) fn status(&self) -> BrowserState {
        if !self.versions().is_empty() {
            return BrowserState::Here;
        }
        if package("0").is_none() {
            return BrowserState::Unmade;
        }
        {
            let state = self.state();
            if let Some((done, total)) = &state.coming {
                let done = done.load(Ordering::Relaxed);
                return BrowserState::Coming {
                    done,
                    total: *total,
                };
            }
            if let Some(failed) = state.failed {
                return BrowserState::Failed(failed);
            }
        }
        if self.lacks().is_empty() {
            BrowserState::ToCome
        } else {
            BrowserState::Lacks {
                fixable: program::can_prepare_browser(),
            }
        }
    }

    /// The person asked for it now: what the system lacks is put first, where it can be, and a
    /// download that failed is tried again.
    pub(crate) async fn get_now(&self) {
        if matches!(self.status(), BrowserState::Lacks { fixable: true }) {
            let folder = self.folder();
            let prepared = tokio::task::spawn_blocking(move || program::prepare_browser(&folder));
            match prepared.await {
                Ok(Ok(())) => {}
                Ok(Err(error)) => tracing::warn!(%error, "the system was not prepared"),
                Err(error) => tracing::warn!(%error, "the system was not prepared"),
            }
            self.state().lacks = None;
        }
        self.state().failed = None;
        if self.status() == BrowserState::ToCome {
            self.start();
        }
        self.tell();
    }

    /// Takes a newer version when there is one and this machine has one of ours.
    pub(crate) async fn keep_in_day(&self) {
        let Some((current, _)) = self.versions().pop() else {
            return;
        };
        let release = match self.latest().await {
            Ok(release) => release,
            Err(error) => {
                tracing::debug!(%error, "could not look for a newer browser");
                return;
            }
        };
        let newer = numbers(&release.version).is_some_and(|found| found > current);
        let refused = self.state().refused.as_deref() == Some(release.version.as_str());
        if newer && !refused {
            let done = AtomicU64::new(0);
            if let Err(failure) = self.fetch(&release, &done).await {
                tracing::warn!(
                    ?failure,
                    version = release.version,
                    "the browser was not taken"
                );
            }
        }
    }

    /// Downloads it in the background, unless that is under way.
    fn start(&self) {
        let Some(own) = self.me.upgrade() else {
            return;
        };
        let done = Arc::new(AtomicU64::new(0));
        {
            let mut state = self.state();
            if state.coming.is_some() {
                return;
            }
            state.coming = Some((Arc::clone(&done), None));
            state.failed = None;
        }
        tokio::spawn(async move {
            own.tell();
            let arrives = async {
                let release = own.latest().await.map_err(|error| failure_of(&error))?;
                if let Some((_, total)) = &mut own.state().coming {
                    *total = Some(release.bytes);
                }
                own.fetch(&release, &done).await
            };
            tokio::pin!(arrives);
            let ended = loop {
                tokio::select! {
                    ended = &mut arrives => break ended,
                    () = own.stop.cancelled() => return,
                    () = tokio::time::sleep(TELLS_EVERY) => own.tell(),
                }
            };
            {
                let mut state = own.state();
                state.coming = None;
                state.failed = ended.err();
            }
            own.ended.send_replace(());
            own.tell();
        });
    }

    async fn latest(&self) -> Result<Release, DownloadError> {
        let http = Http::new().map_err(|_| DownloadError::Network)?;
        let said = read(&http, &self.releases, LARGEST_LIST).await?;
        release(&said).ok_or(DownloadError::Network)
    }

    /// Downloads a release, unpacks it apart and opens it once. Only then is it in the folder of
    /// its version, where it is taken from.
    async fn fetch(&self, release: &Release, done: &AtomicU64) -> Result<(), InstallFailure> {
        let root = self.folder();
        let downloads = root.join("download");
        make_room(&self.tools, &downloads, Some(release.bytes))?;
        // Named by version: one whole and left over is taken as it is.
        let file = downloads.join(format!("{}.zip", release.version));
        let http = Http::new().map_err(|_| InstallFailure::Network)?;
        let wanted = Wanted {
            address: &release.address,
            bytes: Some(release.bytes),
            sha256: Some(&release.sha256),
        };
        download(&http, wanted, &file, done, &self.stop)
            .await
            .map_err(|error| failure_of(&error))?;
        let apart = root.join(format!("{}.partial", release.version));
        let into = apart.clone();
        let unpacked = tokio::task::spawn_blocking(move || unpack(&file, &into)).await;
        let opened = match unpacked {
            Ok(Ok(())) => self.opens(&program_in(&apart)).await,
            Ok(Err(error)) => Err(written(&error)),
            Err(_) => Err(InstallFailure::Broken),
        };
        let folder = root.join(&release.version);
        let kept = opened.and_then(|()| {
            remove_folder(&folder)
                .and_then(|()| fs::rename(&apart, &folder))
                .map_err(|error| written(&error))
        });
        if let Err(failure) = kept {
            if failure == InstallFailure::Broken {
                self.state().refused = Some(release.version.clone());
            }
            if let Err(error) = remove_folder(&apart) {
                tracing::warn!(%error, "could not put away a browser that failed");
            }
        }
        kept
    }

    /// Opens it and asks what it is. What an antivirus took away or the system cannot load says
    /// so here, and not in the middle of the work of a bot.
    async fn opens(&self, program: &Path) -> Result<(), InstallFailure> {
        if !program.is_file() {
            return Err(InstallFailure::Broken);
        }
        // On Windows a Chromium opens a window when asked its version.
        if cfg!(windows) {
            return Ok(());
        }
        let Launch {
            program: starts,
            first,
        } = self.launch(program.to_owned());
        let mut command = Command::new(starts);
        command
            .args(first)
            .arg("--version")
            .env_clear()
            .envs(env::inherited())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        match timeout(OPENS_WITHIN, command.status()).await {
            Ok(Ok(status)) if status.success() => Ok(()),
            _ => Err(InstallFailure::Broken),
        }
    }

    fn launch(&self, program: PathBuf) -> Launch {
        match &self.runner {
            Some(runner) => Launch {
                program: runner.clone(),
                first: vec![OsString::from(program)],
            },
            None => Launch {
                program,
                first: Vec::new(),
            },
        }
    }
}

impl Own for OwnBrowser {
    fn here(&self) -> Option<Launch> {
        let (_, folder) = self.versions().pop()?;
        Some(self.launch(program_in(&folder)))
    }

    fn get(&self) -> Pin<Box<dyn Future<Output = Result<Launch, BrowserError>> + Send + '_>> {
        Box::pin(async move {
            if let Some(here) = self.here() {
                return Ok(here);
            }
            if !self.possible() {
                return Err(BrowserError::Missing);
            }
            let mut ended = self.ended.subscribe();
            // A failure of before is tried again: the network may be back.
            self.start();
            if timeout(WAITS, ended.changed()).await.is_err() {
                return Err(BrowserError::Coming);
            }
            self.here().ok_or(BrowserError::Missing)
        })
    }

    fn possible(&self) -> bool {
        !matches!(
            self.status(),
            BrowserState::Unmade | BrowserState::Lacks { .. }
        )
    }
}

fn unpack(file: &Path, into: &Path) -> io::Result<()> {
    remove_folder(into)?;
    archive::unpack(file, into)?;
    fs::remove_file(file)?;
    files::set_mode(into, 0o755)
}

/// Where its program is, inside the folder of a version.
fn program_in(folder: &Path) -> PathBuf {
    if cfg!(target_os = "macos") {
        folder.join("Brave Browser.app/Contents/MacOS/Brave Browser")
    } else if cfg!(windows) {
        folder.join("brave.exe")
    } else {
        folder.join("brave")
    }
}

/// The name its makers give the package of this system, when they make one for it.
fn package(version: &str) -> Option<String> {
    let processor = match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        _ => return None,
    };
    let loader = format!("/lib/ld-musl-{}.so.1", std::env::consts::ARCH);
    match std::env::consts::OS {
        "windows" => Some(format!("brave-v{version}-win32-{processor}.zip")),
        "macos" => Some(format!("brave-v{version}-darwin-{processor}.zip")),
        "linux" if !Path::new(&loader).exists() => {
            let processor = processor.replace("x64", "amd64");
            Some(format!("brave-browser-{version}-linux-{processor}.zip"))
        }
        _ => None,
    }
}

/// The parts of a version like `1.101.68`. `None` for anything else, which goes into no path.
fn numbers(version: &str) -> Option<Vec<u64>> {
    version.split('.').map(|part| part.parse().ok()).collect()
}

/// The release a list of GitHub tells of. None without the sum its makers publish.
fn release(said: &[u8]) -> Option<Release> {
    #[derive(Deserialize)]
    struct Listed {
        tag_name: String,
        assets: Vec<Asset>,
    }
    #[derive(Deserialize)]
    struct Asset {
        name: String,
        size: u64,
        digest: Option<String>,
        browser_download_url: String,
    }
    let listed: Listed = serde_json::from_slice(said).ok()?;
    let version = listed.tag_name.strip_prefix('v')?.to_owned();
    numbers(&version)?;
    let name = package(&version)?;
    let asset = listed.assets.into_iter().find(|asset| asset.name == name)?;
    let sha256 = asset.digest?.strip_prefix("sha256:")?.to_owned();
    Some(Release {
        version,
        address: asset.browser_download_url,
        bytes: asset.size,
        sha256,
    })
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result, ensure};

    use super::*;

    fn list(tag: &str, name: &str, digest: &str) -> String {
        format!(
            r#"{{"tag_name":"{tag}","assets":[{{"name":"{name}","size":9,"digest":"{digest}",
                "browser_download_url":"https://there/{name}"}}]}}"#
        )
    }

    /// A browser that is not what its makers published, or of another system, is never taken.
    #[test]
    fn only_a_package_of_this_system_with_its_sum_is_taken() -> Result<()> {
        let Some(name) = package("1.2.3") else {
            return Ok(());
        };
        let said = list("v1.2.3", &name, "sha256:ab");
        let found = release(said.as_bytes()).context("no release")?;
        ensure!(found.version == "1.2.3" && found.sha256 == "ab" && found.bytes == 9);
        ensure!(found.address == format!("https://there/{name}"));
        for wrong in [
            list("v1.2.3", &name, ""),
            list("v1.2.3", "brave-of-another.zip", "sha256:ab"),
            list("v../x", &name, "sha256:ab"),
        ] {
            ensure!(release(wrong.as_bytes()).is_none(), "{wrong}");
        }
        Ok(())
    }

    fn browser(tools: &Path) -> Arc<OwnBrowser> {
        OwnBrowser::new(
            tools.to_owned(),
            None,
            "http://127.0.0.1:9/nothing".to_owned(),
            false,
            broadcast::Sender::new(8),
            CancellationToken::new(),
        )
    }

    /// Half of a download, or of an unpacking, would be started as if it were the browser.
    #[test]
    fn only_a_whole_version_is_used_and_the_newest_of_them() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let own = browser(folder.path());
        ensure!(own.here().is_none() && own.status() != BrowserState::Here);
        for version in ["1.9.0", "1.10.0", "1.11.0.partial", "download"] {
            let program = program_in(&own.folder().join(version));
            fs::create_dir_all(program.parent().context("no folder")?)?;
            fs::write(program, "")?;
        }
        let here = own.here().context("nothing to start")?;
        ensure!(here.program == program_in(&own.folder().join("1.10.0")));
        ensure!(own.old_versions() == [own.folder().join("1.9.0")]);
        ensure!(own.status() == BrowserState::Here);
        Ok(())
    }

    /// Where the bots run as another user, the server itself must never run the browser.
    #[test]
    fn with_a_runner_the_browser_is_what_it_is_given() {
        let own = OwnBrowser::new(
            PathBuf::from("/tools"),
            Some(PathBuf::from("/agent/run")),
            String::new(),
            true,
            broadcast::Sender::new(8),
            CancellationToken::new(),
        );
        let launch = own.launch(PathBuf::from("/tools/browser/1/brave"));
        assert_eq!(launch.program, PathBuf::from("/agent/run"));
        assert_eq!(launch.first, [OsString::from("/tools/browser/1/brave")]);
    }

    /// A network that is not there is said, and tried again at the next use.
    #[tokio::test]
    async fn a_download_that_cannot_start_says_why() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let own = browser(folder.path());
        if !own.possible() {
            return Ok(());
        }
        ensure!(matches!(own.get().await, Err(BrowserError::Missing)));
        ensure!(own.status() == BrowserState::Failed(InstallFailure::Network));
        ensure!(own.here().is_none());
        Ok(())
    }
}
