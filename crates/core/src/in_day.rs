//! The programs of the two tools with accounts, installed, updated and repaired: at a touch, and
//! kept in day by themselves where the server runs them as its own user. A version is downloaded
//! beside the others, checked by the sum its makers publish, tried without a turn and taken into
//! use between turns. One that does not pass the trial is put away, and the one before stays.
//! They are kept with the data, so that they last where the program is made anew.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicU64},
    time::{Duration, Instant},
};

use anarchy_engine::{codex::CodexServer, run_tool};
use anarchy_platform::files;
use anarchy_store::{Engine, EngineVersion, remove_folder};
use anarchy_tools::{DownloadError, Http, Wanted, archive, download, read};
use serde::Deserialize;
use tokio_util::sync::CancellationToken;

use crate::{
    Core, CoreError, Event, Inner,
    accounts::version,
    acp_tools::{InstallFailure, InstallStep, failure_of, make_room, written},
    log,
    notices::Happened,
    now,
};

const CLAUDE: &str = "https://downloads.claude.ai/claude-code-releases";
const CODEX: &str = "https://api.github.com/repos/openai/codex/releases/latest";
const CODEX_FILES: &str = "https://github.com/openai/codex/releases/download";
/// What Codex puts before the number in the names of its releases.
const CODEX_TAG: &str = "rust-v";
const LARGEST_LIST: usize = 4 * 1024 * 1024;
const ANSWERS_WITHIN: Duration = Duration::from_secs(30);
/// The tools this is done for.
const KEPT: [Engine; 2] = [Engine::Claude, Engine::Codex];
/// A newer version is looked for at most this often.
const LOOK_EVERY: Duration = Duration::from_secs(24 * 60 * 60);

/// How one of the tools stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolState {
    pub engine: Engine,
    /// The one in use.
    pub version: String,
    /// When this program put another in use.
    pub changed_at: Option<i64>,
    /// A newer one that did not pass the trial.
    pub failed: Option<String>,
}

/// A newer version as its makers published it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Release {
    pub(crate) version: String,
    pub(crate) address: String,
    pub(crate) bytes: u64,
    pub(crate) sha256: String,
}

impl Release {
    /// Downloads it to `file`, which is left only when it is what its makers published.
    pub(crate) async fn bring_to(
        &self,
        file: &Path,
        done: &AtomicU64,
        cancel: &CancellationToken,
    ) -> Result<(), InstallFailure> {
        let http = Http::new().map_err(|_| InstallFailure::Network)?;
        let wanted = Wanted {
            address: &self.address,
            bytes: Some(self.bytes),
            sha256: Some(&self.sha256),
        };
        download(&http, wanted, file, done, cancel)
            .await
            .map_err(|error| failure_of(&error))
    }
}

#[derive(Debug, Deserialize)]
struct Manifest {
    platforms: std::collections::HashMap<String, Build>,
}

#[derive(Debug, Deserialize)]
struct Build {
    checksum: String,
    size: u64,
}

#[derive(Debug, Deserialize)]
struct GitHub {
    tag_name: String,
    assets: Vec<Asset>,
}

#[derive(Debug, Deserialize)]
struct Asset {
    name: String,
    size: u64,
    digest: Option<String>,
}

impl Core {
    /// How each tool that is here stands, and whether they are kept in day by themselves. None
    /// where they run elsewhere, since theirs are not for this program to change.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn tools_in_day(&self) -> Result<(bool, Vec<ToolState>), CoreError> {
        let inner = &self.inner;
        let on = inner.store.tools_in_day().await?;
        let kept = inner.store.engine_versions().await?;
        let mut tools = Vec::new();
        if inner.engines.run_elsewhere() {
            return Ok((on, tools));
        }
        for engine in KEPT {
            let installed = inner.engines.installed(engine);
            let Some(version) = inner.version_of(engine, installed).await else {
                continue;
            };
            let kept = kept.iter().find(|kept| kept.engine == engine);
            tools.push(ToolState {
                engine,
                changed_at: kept.and_then(|kept| kept.changed_at),
                failed: kept.and_then(|kept| kept.failed.clone()),
                version,
            });
        }
        Ok((on, tools))
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn set_tools_in_day(&self, on: bool) -> Result<(), CoreError> {
        Ok(self.inner.store.set_tools_in_day(on).await?)
    }

    /// The folders of versions downloaded before that nothing starts anymore.
    #[must_use]
    pub fn old_tool_versions(&self) -> Vec<PathBuf> {
        let inner = &self.inner;
        let mut old = Vec::new();
        for engine in KEPT {
            let used = inner.engines.program(engine);
            let versions = inner.acp.folder.join("engines").join(engine.name());
            let entries = fs::read_dir(versions).into_iter().flatten().flatten();
            let arriving = inner.installs_now();
            old.extend(
                entries
                    .map(|entry| entry.path())
                    .filter(|version| !used.starts_with(version))
                    // A download going on is not one left half done.
                    .filter(|version| !(arriving && version.ends_with("download"))),
            );
        }
        old.extend(
            self.inner
                .own_browser
                .iter()
                .flat_map(|own| own.old_versions()),
        );
        old
    }

    /// Starts to install, update or repair the program of a tool with accounts, and goes on by
    /// itself: the latest version its makers published. The person said yes.
    ///
    /// # Errors
    ///
    /// Fails where only API keys are taken, or while another installation runs.
    pub(crate) fn install_program(&self, engine: Engine) -> Result<(), CoreError> {
        if self.inner.accounts.keys_only() {
            return Err(CoreError::Invalid("only API keys are taken here"));
        }
        let (done, cancel) = self
            .inner
            .begin_install(engine.name(), called(engine), None)?;
        let inner = Arc::clone(&self.inner);
        self.inner.spawn(async move {
            let ended = inner.install_latest(engine, &done, &cancel).await;
            inner.end_install(ended, &cancel);
        });
        Ok(())
    }

    /// Looks for newer versions and takes into use what passes the trial, when the person wants
    /// that.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn keep_tools_in_day(&self) -> Result<(), CoreError> {
        let inner = &self.inner;
        if !inner.store.tools_in_day().await? {
            return Ok(());
        }
        // Ours wherever the tools run: it is downloaded with the data and started by the runner.
        if let Some(own) = &inner.own_browser {
            own.keep_in_day().await;
        }
        if inner.engines.run_elsewhere() {
            return Ok(());
        }
        for engine in KEPT {
            inner.keep_in_day(engine).await?;
        }
        Ok(())
    }
}

impl Inner {
    /// Puts back in use what was downloaded before, when it still opens and what the server was
    /// started with is not newer by itself.
    pub(crate) async fn take_up_downloaded(&self) -> Result<(), CoreError> {
        for kept in self.store.engine_versions().await? {
            let program = self.downloaded(kept.engine, &kept.version);
            if !program.is_file() {
                continue;
            }
            let own = self.version_of(kept.engine, None).await;
            let older = own.is_some_and(|own| newer(&own, &kept.version));
            if !older
                && self
                    .version_of(kept.engine, Some(program.clone()))
                    .await
                    .is_some()
            {
                self.engines.set_installed(kept.engine, program);
            }
        }
        Ok(())
    }

    async fn keep_in_day(&self, engine: Engine) -> Result<(), CoreError> {
        // Only what is here already: a tool the person never had is not installed for them.
        let installed = self.engines.installed(engine);
        let Some(current) = self.version_of(engine, installed).await else {
            return Ok(());
        };
        let release = match self.latest_of(engine).await {
            Ok(release) => release,
            Err(error) => {
                tracing::debug!(%error, ?engine, "could not look for a newer version");
                return Ok(());
            }
        };
        let kept = self.store.engine_versions().await?;
        let failed = kept
            .iter()
            .find(|kept| kept.engine == engine)
            .and_then(|kept| kept.failed.as_deref());
        // Never an older one, and one that failed is not tried again.
        if !newer(&release.version, &current) || failed == Some(release.version.as_str()) {
            return Ok(());
        }
        let program = self.downloaded(engine, &release.version);
        let done = AtomicU64::new(0);
        let passed = match self.fetch(engine, &release, &done, &self.stop).await {
            // A network that fails says nothing of the version.
            Err(InstallFailure::Network) => return Ok(()),
            Err(failure) => Err(format!("{failure:?}")),
            Ok(()) => {
                let tried = self.try_tool(engine, &program, &release.version).await;
                tried.map_err(|error| error.to_string())
            }
        };
        if let Err(error) = passed {
            tracing::warn!(%error, ?engine, version = release.version, "did not pass");
            self.put_away(engine, &release.version);
            // Told this once: one that failed is not tried again.
            self.notices.happened(Happened::ToolKept(called(engine)));
            self.note_failed(engine, current, release.version).await?;
            self.tell(Event::Workspace);
            return Ok(());
        }
        self.put_in_use(engine, release.version).await
    }

    /// The latest version of a tool, downloaded, tried between turns and taken into use.
    async fn install_latest(
        &self,
        engine: Engine,
        done: &AtomicU64,
        cancel: &CancellationToken,
    ) -> Result<(), InstallFailure> {
        let latest = tokio::select! {
            () = cancel.cancelled() => return Err(InstallFailure::Network),
            latest = self.latest_of(engine) => latest,
        };
        let release = latest.map_err(|error| failure_of(&error))?;
        let program = self.downloaded(engine, &release.version);
        let installed = self.engines.installed(engine);
        let current = self.version_of(engine, installed).await;
        // The one in use that opens is left as it is.
        if self.engines.program(engine) == program && current.is_some() {
            return Ok(());
        }
        self.installing_bytes(release.bytes);
        self.fetch(engine, &release, done, cancel).await?;
        self.installing_step(InstallStep::Wait);
        tokio::select! {
            () = cancel.cancelled() => {
                self.put_away(engine, &release.version);
                return Err(InstallFailure::Broken);
            }
            () = self.engines.idle(|used, _| used == engine) => {}
        }
        self.installing_step(InstallStep::Check);
        if let Err(error) = self.try_tool(engine, &program, &release.version).await {
            tracing::warn!(%error, ?engine, version = release.version, "did not pass");
            self.put_away(engine, &release.version);
            if let Some(current) = current {
                let noted = self.note_failed(engine, current, release.version).await;
                if let Err(error) = noted {
                    log("could not note a version that failed", &error);
                }
            }
            return Err(InstallFailure::Broken);
        }
        self.put_in_use(engine, release.version)
            .await
            .map_err(|error| {
                log("could not keep an installed program", &error);
                InstallFailure::Disk
            })
    }

    /// Downloads a release and puts it in the folder of its version. The one before stays as it
    /// is until this one arrived whole.
    async fn fetch(
        &self,
        engine: Engine,
        release: &Release,
        done: &AtomicU64,
        cancel: &CancellationToken,
    ) -> Result<(), InstallFailure> {
        let root = self.versions_of(engine);
        let downloads = root.join("download");
        make_room(&self.acp.folder, &downloads, Some(release.bytes))?;
        let file = downloads.join("release");
        release.bring_to(&file, done, cancel).await?;
        let folder = root.join(&release.version);
        let program = self.downloaded(engine, &release.version);
        let into = folder.clone();
        let put = tokio::task::spawn_blocking(move || put(engine, &file, &into, &program));
        let put = put.await.map_err(|_| InstallFailure::Broken)?;
        put.map_err(|error| {
            self.put_away(engine, &release.version);
            written(&error)
        })
    }

    /// Opens it and asks what it is, with no turn: nothing is spent and nothing is said.
    async fn try_tool(&self, engine: Engine, program: &Path, expected: &str) -> io::Result<()> {
        let said = self.version_of(engine, Some(program.to_owned())).await;
        if said.as_deref() != Some(expected) {
            return Err(io::Error::other("it does not say the version expected"));
        }
        if engine == Engine::Codex {
            // The way it is spoken to has to work, not only its name.
            let launch =
                self.engines
                    .start_of(engine, Some(program.to_owned()), std::env::temp_dir());
            CodexServer::start(&launch)
                .await
                .map_err(io::Error::other)?;
        }
        Ok(())
    }

    /// What runs ends on the version it began with; what comes next starts the new one.
    async fn put_in_use(&self, engine: Engine, version: String) -> Result<(), CoreError> {
        let program = self.downloaded(engine, &version);
        self.engines.set_installed(engine, program);
        self.engines.changed(engine).await;
        self.forget_probes().await;
        self.acp.news().remove(&engine);
        let kept = EngineVersion {
            engine,
            version,
            changed_at: Some(now()),
            failed: None,
        };
        self.store.keep_engine_version(kept).await?;
        self.tell(Event::Workspace);
        Ok(())
    }

    async fn note_failed(
        &self,
        engine: Engine,
        current: String,
        failed: String,
    ) -> Result<(), CoreError> {
        let kept = self.store.engine_versions().await?;
        let kept = kept.into_iter().find(|kept| kept.engine == engine);
        let change = EngineVersion {
            engine,
            version: kept.as_ref().map_or(current, |kept| kept.version.clone()),
            changed_at: kept.and_then(|kept| kept.changed_at),
            failed: Some(failed),
        };
        Ok(self.store.keep_engine_version(change).await?)
    }

    fn put_away(&self, engine: Engine, version: &str) {
        if let Err(error) = fs::remove_dir_all(self.versions_of(engine).join(version))
            && error.kind() != io::ErrorKind::NotFound
        {
            log("could not put away a version that failed", &error);
        }
    }

    /// The version a program says it is. None for one that does not open.
    async fn version_of(&self, engine: Engine, installed: Option<PathBuf>) -> Option<String> {
        let launch = self
            .engines
            .start_of(engine, installed, std::env::temp_dir());
        let said = run_tool(&launch, &["--version"], ANSWERS_WITHIN)
            .await
            .ok()?;
        said.success.then(|| version(&said.stdout)).flatten()
    }

    fn versions_of(&self, engine: Engine) -> PathBuf {
        self.acp.folder.join("engines").join(engine.name())
    }

    /// Where the program of a version this program downloads is.
    fn downloaded(&self, engine: Engine, version: &str) -> PathBuf {
        let program = program_file(engine);
        let folder = self.versions_of(engine).join(version);
        match engine {
            // The package of Codex has its program beside what it takes along.
            Engine::Codex => folder.join("bin").join(program),
            _ => folder.join(program),
        }
    }

    /// Looks for a newer version of each program that is here, for the screens.
    pub(crate) async fn look_for_program_news(self: Arc<Self>) {
        for engine in KEPT {
            let looked = self.acp.news().get(&engine).map(|(at, _)| at.elapsed());
            if looked.is_some_and(|since| since < LOOK_EVERY) {
                continue;
            }
            let installed = self.engines.installed(engine);
            let Some(current) = self.version_of(engine, installed).await else {
                continue;
            };
            let found = match self.latest_of(engine).await {
                Ok(release) => Some(release.version).filter(|found| newer(found, &current)),
                Err(error) => {
                    tracing::debug!(%error, ?engine, "could not look for a newer version");
                    None
                }
            };
            let tell = found.is_some();
            self.acp.news().insert(engine, (Instant::now(), found));
            if tell {
                self.tell(Event::Workspace);
            }
        }
    }

    /// The newer versions found, by tool.
    pub(crate) fn program_news(&self) -> Vec<(Engine, String)> {
        let news = self.acp.news();
        KEPT.into_iter()
            .filter_map(|engine| Some((engine, news.get(&engine)?.1.clone()?)))
            .collect()
    }

    async fn latest_of(&self, engine: Engine) -> Result<Release, DownloadError> {
        let http = Http::new().map_err(|_| DownloadError::Network)?;
        let site = self.acp.site.as_deref();
        let release = match engine {
            Engine::Claude => {
                let base = site.map_or_else(|| CLAUDE.to_owned(), |site| format!("{site}/claude"));
                let latest = read(&http, &format!("{base}/latest"), LARGEST_LIST).await?;
                let version = String::from_utf8_lossy(&latest).trim().to_owned();
                if numbers(&version).is_none() {
                    return Err(DownloadError::Network);
                }
                let manifest = format!("{base}/{version}/manifest.json");
                let manifest = read(&http, &manifest, LARGEST_LIST).await?;
                claude_release(&manifest, &base, version)
            }
            _ => {
                let address =
                    site.map_or_else(|| CODEX.to_owned(), |site| format!("{site}/codex/latest"));
                let files =
                    site.map_or_else(|| CODEX_FILES.to_owned(), |site| format!("{site}/codex"));
                codex_release(&read(&http, &address, LARGEST_LIST).await?, &files)
            }
        };
        release.ok_or(DownloadError::Network)
    }
}

/// The tool an installation is of, when it is one of those with accounts.
pub(crate) fn program_of(id: &str) -> Option<Engine> {
    KEPT.into_iter().find(|engine| engine.name() == id)
}

fn called(engine: Engine) -> &'static str {
    match engine {
        Engine::Codex => "Codex",
        _ => "Claude Code",
    }
}

fn program_file(engine: Engine) -> String {
    format!("{}{}", engine.name(), std::env::consts::EXE_SUFFIX)
}

/// Puts what was downloaded in the folder of its version: unpacked, or as the program it is. Read
/// and run by whoever runs the tools, who cannot write it.
fn put(engine: Engine, file: &Path, into: &Path, program: &Path) -> io::Result<()> {
    remove_folder(into)?;
    if engine == Engine::Codex {
        archive::unpack(file, into)?;
        fs::remove_file(file)?;
    } else {
        // Its file is the program itself.
        fs::create_dir_all(into)?;
        fs::rename(file, program)?;
    }
    files::set_mode(into, 0o755)?;
    files::set_mode(program, 0o755)
}

fn claude_release(manifest: &[u8], base: &str, version: String) -> Option<Release> {
    let manifest: Manifest = serde_json::from_slice(manifest).ok()?;
    let platform = claude_platform();
    let build = manifest.platforms.get(&platform)?;
    let file = if cfg!(windows) {
        "claude.exe"
    } else {
        "claude"
    };
    Some(Release {
        address: format!("{base}/{version}/{platform}/{file}"),
        bytes: build.size,
        sha256: build.checksum.clone(),
        version,
    })
}

fn codex_release(list: &[u8], files: &str) -> Option<Release> {
    let release: GitHub = serde_json::from_slice(list).ok()?;
    let version = release.tag_name.strip_prefix(CODEX_TAG)?;
    numbers(version)?;
    let name = codex_package();
    let asset = release
        .assets
        .into_iter()
        .find(|asset| asset.name == name)?;
    let sha256 = asset.digest?.strip_prefix("sha256:")?.to_owned();
    Some(Release {
        address: format!("{files}/{}/{name}", release.tag_name),
        bytes: asset.size,
        sha256,
        version: version.to_owned(),
    })
}

/// As the makers of Claude Code name where it runs.
fn claude_platform() -> String {
    let system = match std::env::consts::OS {
        "macos" => "darwin",
        "windows" => "win32",
        other => other,
    };
    let processor = match std::env::consts::ARCH {
        "aarch64" => "arm64",
        _ => "x64",
    };
    let loader = format!("/lib/ld-musl-{}.so.1", std::env::consts::ARCH);
    let musl = system == "linux" && Path::new(&loader).exists();
    let library = if musl { "-musl" } else { "" };
    format!("{system}-{processor}{library}")
}

/// The package the installer of Codex takes: the program with what it takes along.
fn codex_package() -> String {
    let processor = std::env::consts::ARCH;
    let system = match std::env::consts::OS {
        "macos" => "apple-darwin",
        "windows" => "pc-windows-msvc",
        _ => "unknown-linux-musl",
    };
    format!("codex-package-{processor}-{system}.tar.gz")
}

/// The parts of a version like `1.2.3`. `None` for anything else, which is compared to nothing.
fn numbers(version: &str) -> Option<Vec<u64>> {
    version.split('.').map(|part| part.parse().ok()).collect()
}

fn newer(version: &str, than: &str) -> bool {
    matches!(
        (numbers(version), numbers(than)),
        (Some(version), Some(than)) if version > than
    )
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result, ensure};

    use super::*;

    #[test]
    fn only_a_later_version_is_newer() -> Result<()> {
        ensure!(newer("2.1.10", "2.1.9"));
        ensure!(newer("2.2", "2.1.357"));
        ensure!(!newer("2.1.9", "2.1.9"));
        ensure!(!newer("2.1.8", "2.1.9"));
        // What is not a version is never taken.
        ensure!(!newer("latest", "1.0.0"));
        ensure!(!newer("3.0.0-rc.1", "1.0.0"));
        Ok(())
    }

    #[test]
    fn what_the_makers_publish_is_read() -> Result<()> {
        let platform = claude_platform();
        let manifest = format!(
            r#"{{"version":"9.0.0","platforms":{{"{platform}":{{"checksum":"ab","size":7}}}}}}"#
        );
        let claude = claude_release(manifest.as_bytes(), "https://there", "9.0.0".to_owned())
            .context("no release")?;
        ensure!(claude.bytes == 7 && claude.sha256 == "ab");
        ensure!(claude.address.starts_with("https://there/9.0.0/"));

        let name = codex_package();
        let list = format!(
            r#"{{"tag_name":"rust-v0.200.0","assets":[
                {{"name":"{name}","size":5,"digest":"sha256:cd"}}]}}"#
        );
        let codex = codex_release(list.as_bytes(), "https://there").context("no release")?;
        ensure!(codex.version == "0.200.0" && codex.sha256 == "cd");
        ensure!(codex.address == format!("https://there/rust-v0.200.0/{name}"));
        // Without the sum its makers publish, nothing is taken.
        let bare = list.replace("sha256:cd", "");
        ensure!(codex_release(bare.as_bytes(), "https://there").is_none());
        Ok(())
    }
}
