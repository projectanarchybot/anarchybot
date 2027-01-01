//! Installing a tool of our list, or a newer version of one: its file is downloaded and checked,
//! unpacked in a folder of its version and opened once. The version before stays until the new one
//! answers.

use std::{
    fs, io,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

use anarchy_engine::{
    EngineError,
    acp::{AcpConversation, Greeting},
};
use anarchy_platform::{files, machine};
use anarchy_store::{AcpRelease, ProviderId, remove_folder};
use anarchy_tools::{DownloadError, Http, Wanted, archive, download, read};
use serde::Deserialize;
use tokio_util::sync::CancellationToken;

use super::{
    Listed, aside,
    list::{self, ANTIGRAVITY_FILES, ANTIGRAVITY_MANIFESTS, KIMI, Source},
    pinned,
};
use crate::{Core, CoreError, Event, Inner, engines::Access, in_day::program_of, log, now};

/// Room left on the disk after it is downloaded and unpacked, in sizes of its file.
const ROOM: u64 = 4;
/// A list of releases is no longer than this.
const LARGEST_LIST: usize = 4 * 1024 * 1024;
const LONGEST_VERSION: usize = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallStep {
    Download,
    /// Downloaded, and kept from use until no bot is answering with it.
    Wait,
    /// Unpacking it and opening it once.
    Check,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallFailure {
    Network,
    /// What arrived is not what its makers published.
    Checksum,
    Disk,
    /// It did not open.
    Broken,
    /// The system or an antivirus did not let its file be written.
    Blocked,
}

/// How an installation goes, for the screens: of a tool of our list, or of the program of one with
/// accounts. One runs at a time.
#[derive(Debug, Clone, Copy)]
pub struct Installation {
    pub id: &'static str,
    pub name: &'static str,
    pub done: u64,
    /// Absent when its makers do not say.
    pub total: Option<u64>,
    pub step: InstallStep,
    pub failed: Option<InstallFailure>,
}

#[derive(Debug)]
pub(super) struct Installing {
    id: &'static str,
    name: &'static str,
    done: Arc<AtomicU64>,
    total: Option<u64>,
    step: InstallStep,
    failed: Option<InstallFailure>,
    cancel: CancellationToken,
}

impl Installing {
    pub(super) fn of(&self, id: &ProviderId) -> bool {
        self.running() && self.id == id.as_str()
    }

    pub(super) fn running(&self) -> bool {
        self.failed.is_none()
    }
}

impl Inner {
    pub(super) fn installation(&self) -> Option<Installation> {
        self.acp.installing().as_ref().map(|one| Installation {
            id: one.id,
            name: one.name,
            done: one.done.load(Ordering::Relaxed),
            total: one.total,
            step: one.step,
            failed: one.failed,
        })
    }

    /// Takes the one place there is for an installation, and gives how much of it came and what
    /// stops it.
    pub(crate) fn begin_install(
        &self,
        id: &'static str,
        name: &'static str,
        total: Option<u64>,
    ) -> Result<(Arc<AtomicU64>, CancellationToken), CoreError> {
        let done = Arc::new(AtomicU64::new(0));
        let cancel = self.stop.child_token();
        let mut installing = self.acp.installing();
        if installing.as_ref().is_some_and(|one| one.failed.is_none()) {
            return Err(CoreError::Invalid("another one is being installed"));
        }
        *installing = Some(Installing {
            id,
            name,
            done: Arc::clone(&done),
            total,
            step: InstallStep::Download,
            failed: None,
            cancel: cancel.clone(),
        });
        Ok((done, cancel))
    }

    pub(crate) fn installing_bytes(&self, total: u64) {
        if let Some(one) = self.acp.installing().as_mut() {
            one.total = Some(total);
        }
    }

    pub(crate) fn installing_step(&self, step: InstallStep) {
        if let Some(one) = self.acp.installing().as_mut() {
            one.step = step;
        }
    }

    /// Frees the place of the installation that ended, or leaves it to tell why it failed.
    pub(crate) fn end_install(
        &self,
        ended: Result<(), InstallFailure>,
        cancel: &CancellationToken,
    ) {
        {
            let mut installing = self.acp.installing();
            match ended {
                // Stopped by the person, it is no failure.
                Err(failed) if !cancel.is_cancelled() => {
                    if let Some(one) = installing.as_mut() {
                        one.failed = Some(failed);
                    }
                }
                _ => *installing = None,
            }
        }
        self.tell(Event::Workspace);
    }

    /// Where the file of a release is asked for.
    fn file_address(&self, listed: &Listed, release: &AcpRelease) -> String {
        match &self.acp.site {
            Some(site) => format!("{site}/{}", release.file),
            None => listed.source.address(&release.version, &release.file),
        }
    }

    /// Downloads, unpacks and opens a release, and keeps it when it answers.
    async fn install_release(
        &self,
        listed: &'static Listed,
        release: &AcpRelease,
        done: &AtomicU64,
        cancel: &CancellationToken,
    ) -> Result<(), InstallFailure> {
        let root = self.acp.folder.join(listed.id);
        let downloads = root.join("download");
        let folder = self.acp.folder_of(listed.id, &release.version);
        // The folders a maker keeps it under are part of its address only.
        let name = release.file.rsplit('/').next().unwrap_or_default();
        let file = downloads.join(name);
        make_room(&self.acp.folder, &downloads, release.bytes)?;
        let http = Http::new().map_err(|_| InstallFailure::Network)?;
        let address = self.file_address(listed, release);
        let wanted = Wanted {
            address: &address,
            bytes: release.bytes,
            sum: release.sum.as_deref(),
        };
        download(&http, wanted, &file, done, cancel)
            .await
            .map_err(|error| failure_of(&error))?;
        self.installing_step(InstallStep::Check);
        let opened = async {
            let (from, into) = (file.clone(), folder.clone());
            tokio::task::spawn_blocking(move || put(listed, &from, &into))
                .await
                .map_err(|_| InstallFailure::Broken)?
                .map_err(|error| written(&error))?;
            let access = self.engines.tool_access(
                listed.id,
                self.listed_started(listed, &release.version, false),
            );
            self.greet(&access).await.map_err(|error| {
                tracing::warn!(%error, tool = listed.id, "it did not open");
                InstallFailure::Broken
            })
        };
        let opened = tokio::select! {
            () = cancel.cancelled() => Err(InstallFailure::Broken),
            opened = opened => opened,
        };
        match opened {
            Ok(greeting) => self.keep_installed(listed, release, greeting).await,
            Err(failure) => {
                remove_logged(&folder);
                Err(failure)
            }
        }
    }

    /// Notes what is installed now, and takes away the versions before.
    async fn keep_installed(
        &self,
        listed: &'static Listed,
        release: &AcpRelease,
        greeting: Greeting,
    ) -> Result<(), InstallFailure> {
        let Ok(id) = listed.id.parse::<ProviderId>() else {
            return Err(InstallFailure::Broken);
        };
        let version = release.version.clone();
        let kept = self.store.change_acp_tool(id, move |tool| {
            tool.name = listed.name.to_owned();
            tool.version = version;
            tool.signed_in = greeting.signed_in;
            tool.models = greeting.models;
            tool.newer = None;
        });
        kept.await.map_err(|error| {
            log("could not keep an installed tool", &error);
            InstallFailure::Disk
        })?;
        // What runs keeps the version before until its turn ends; the next ones start the new one.
        self.engines.discard_tools();
        let root = self.acp.folder.join(listed.id);
        for entry in fs::read_dir(&root).into_iter().flatten().flatten() {
            if entry.file_name() != release.version.as_str() {
                remove_logged(&entry.path());
            }
        }
        Ok(())
    }

    /// Starts a tool only to hear how it stands.
    pub(super) async fn greet(&self, access: &Access) -> Result<Greeting, EngineError> {
        self.engines
            .prepare(access)
            .map_err(|error| self.engines.not_started(access.engine, error))?;
        AcpConversation::greeting(self.engines.acp_options(access, &aside(), "")).await
    }

    /// Asks the makers which version is the latest, and keeps it when it is not the one here.
    pub(super) async fn look_for_newer(&self, tool: &anarchy_store::AcpTool) {
        let Some(listed) = list::find(tool.id.as_str()) else {
            return;
        };
        let newer = match self.latest(listed).await {
            Ok(release) => Some(release).filter(|release| release.version != tool.version),
            Err(error) => {
                tracing::debug!(%error, tool = listed.id, "could not look for a newer version");
                None
            }
        };
        let found = newer.is_some();
        let at = now();
        let kept = self.store.change_acp_tool(tool.id.clone(), move |tool| {
            tool.newer = newer;
            tool.looked_at = Some(at);
        });
        match kept.await {
            Ok(()) if found => self.tell(Event::Workspace),
            Ok(()) => {}
            Err(error) => log("could not keep a newer version", &error),
        }
    }

    /// The latest release the makers published for where the server runs.
    async fn latest(&self, listed: &Listed) -> Result<AcpRelease, DownloadError> {
        let build = listed.build().ok_or(DownloadError::Network)?;
        let http = Http::new().map_err(|_| DownloadError::Network)?;
        let ask = async |address: String| read(&http, &address, LARGEST_LIST).await;
        let release = match listed.source {
            Source::GitHub(repository) => {
                let address = match &self.acp.site {
                    Some(site) => format!("{site}/latest/{}", listed.id),
                    None => format!("https://api.github.com/repos/{repository}/releases/latest"),
                };
                github_release(&ask(address).await?, build.file)
            }
            Source::Kimi => {
                let site = self.acp.site.as_deref().unwrap_or(KIMI);
                let latest = ask(format!("{site}/latest")).await?;
                let version = String::from_utf8_lossy(&latest).trim().to_owned();
                if !is_version(&version) {
                    return Err(DownloadError::Network);
                }
                let manifest = ask(format!("{site}/binaries/{version}/manifest.json")).await?;
                kimi_release(&manifest, version, build.file)
            }
            Source::Antigravity => {
                let site = self.acp.site.as_deref().unwrap_or(ANTIGRAVITY_MANIFESTS);
                let manifest = ask(format!("{site}/{}.json", platform())).await?;
                antigravity_release(&manifest)
            }
        };
        release.ok_or(DownloadError::Network)
    }
}

impl Core {
    /// Starts to install a tool of our list, the newer version of one installed, or the program
    /// of a tool with accounts, and goes on by itself. The person said yes.
    ///
    /// # Errors
    ///
    /// Fails when there is no such tool for this computer, it needs Node and there is none, or
    /// another is being installed.
    pub fn install_tool(
        &self,
        id: ProviderId,
        release: Option<AcpRelease>,
    ) -> Result<(), CoreError> {
        if let Some(engine) = program_of(id.as_str()) {
            return self.install_program(engine);
        }
        let listed = list::find(id.as_str()).ok_or(CoreError::Invalid("no such tool"))?;
        let release = release
            .or_else(|| pinned(listed))
            .ok_or(CoreError::Invalid("it is not published for this computer"))?;
        let inner = Arc::clone(&self.inner);
        let (done, cancel) = inner.begin_install(listed.id, listed.name, release.bytes)?;
        self.inner.spawn(async move {
            let ended = inner
                .install_release(listed, &release, &done, &cancel)
                .await;
            inner.end_install(ended, &cancel);
        });
        Ok(())
    }

    /// The newer version of an installed tool, when one was found.
    ///
    /// # Errors
    ///
    /// Fails when there is none.
    pub async fn update_tool(&self, id: ProviderId) -> Result<(), CoreError> {
        if let Some(engine) = program_of(id.as_str()) {
            return self.install_program(engine);
        }
        let tool = self.inner.store.acp_tool(id.clone()).await?;
        let newer = tool.and_then(|tool| tool.newer);
        let newer = newer.ok_or(CoreError::Invalid("there is no newer version"))?;
        self.install_tool(id, Some(newer))
    }

    /// Stops the installation that runs, or puts away one that failed.
    pub fn stop_installing(&self) {
        let mut installing = self.inner.acp.installing();
        match installing.as_ref() {
            Some(one) if one.failed.is_none() => one.cancel.cancel(),
            _ => *installing = None,
        }
    }
}

pub(crate) fn make_room(
    tools: &Path,
    downloads: &Path,
    bytes: Option<u64>,
) -> Result<(), InstallFailure> {
    fs::create_dir_all(downloads).map_err(|error| written(&error))?;
    // The folders are read by the user of the agents, where they run as another.
    for folder in downloads
        .ancestors()
        .take_while(|folder| folder.starts_with(tools))
    {
        files::set_mode(folder, 0o755).map_err(|error| written(&error))?;
    }
    let free = machine::free_space(downloads).map_err(|_| InstallFailure::Disk)?;
    if bytes.is_some_and(|bytes| free < bytes.saturating_mul(ROOM)) {
        return Err(InstallFailure::Disk);
    }
    Ok(())
}

/// Puts what was downloaded in the folder of its version: unpacked, or as the program it is.
fn put(listed: &Listed, file: &Path, into: &Path) -> io::Result<()> {
    remove_folder(into)?;
    let name = file.to_string_lossy().to_ascii_lowercase();
    if name.ends_with(".zip") || name.ends_with(".tar.gz") {
        archive::unpack(file, into)?;
    } else {
        let program = listed
            .program
            .map(|names| names[usize::from(cfg!(windows))]);
        let program = into.join(program.ok_or(io::ErrorKind::InvalidData)?);
        fs::create_dir_all(into)?;
        files::set_mode(into, 0o755)?;
        fs::rename(file, &program)?;
        files::set_mode(&program, 0o755)?;
        return Ok(());
    }
    fs::remove_file(file)
}

fn remove_logged(path: &Path) {
    let removed = if path.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };
    if let Err(error) = removed
        && error.kind() != io::ErrorKind::NotFound
    {
        log("could not take away what is left of a tool", &error);
    }
}

pub(crate) fn failure_of(error: &DownloadError) -> InstallFailure {
    match error {
        DownloadError::Checksum => InstallFailure::Checksum,
        DownloadError::Write(error) => written(error),
        DownloadError::Network | DownloadError::Missing | DownloadError::Cancelled => {
            InstallFailure::Network
        }
    }
}

/// What Windows answers for a file its antivirus holds to be harmful.
const HELD_BY_ANTIVIRUS: i32 = 225;

pub(crate) fn written(error: &io::Error) -> InstallFailure {
    let harmful = cfg!(windows) && error.raw_os_error() == Some(HELD_BY_ANTIVIRUS);
    if error.kind() == io::ErrorKind::StorageFull {
        InstallFailure::Disk
    } else if harmful || error.kind() == io::ErrorKind::PermissionDenied {
        tracing::warn!(%error, "a tool was blocked");
        InstallFailure::Blocked
    } else {
        tracing::warn!(%error, "a tool was not kept");
        InstallFailure::Broken
    }
}

/// A version goes into a path, so it is only digits, letters, dots and hyphens.
fn is_version(version: &str) -> bool {
    (1..=LONGEST_VERSION).contains(&version.len())
        && version.starts_with(|first: char| first.is_ascii_digit())
        && version
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'-')
}

fn github_release(said: &[u8], file: &str) -> Option<AcpRelease> {
    #[derive(Deserialize)]
    struct Release {
        tag_name: String,
        assets: Vec<Asset>,
    }
    #[derive(Deserialize)]
    struct Asset {
        name: String,
        size: u64,
        digest: Option<String>,
    }
    let release: Release = serde_json::from_slice(said).ok()?;
    let version = release.tag_name.trim_start_matches('v').to_owned();
    let asset = release
        .assets
        .into_iter()
        .find(|asset| asset.name == file)?;
    let sum = asset
        .digest
        .and_then(|digest| digest.strip_prefix("sha256:").map(str::to_owned));
    is_version(&version).then(|| AcpRelease {
        version,
        file: file.to_owned(),
        bytes: Some(asset.size),
        sum,
    })
}

fn kimi_release(said: &[u8], version: String, file: &str) -> Option<AcpRelease> {
    #[derive(Deserialize)]
    struct Manifest {
        platforms: std::collections::HashMap<String, Platform>,
    }
    #[derive(Deserialize)]
    struct Platform {
        filename: String,
        checksum: Option<String>,
    }
    let manifest: Manifest = serde_json::from_slice(said).ok()?;
    let platform = manifest
        .platforms
        .into_values()
        .find(|platform| platform.filename == file)?;
    Some(AcpRelease {
        version,
        file: file.to_owned(),
        bytes: None,
        sum: platform.checksum,
    })
}

/// How the maker of Antigravity names where the server runs.
fn platform() -> String {
    let system = match std::env::consts::OS {
        "macos" => "darwin",
        other => other,
    };
    let processor = match std::env::consts::ARCH {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        other => other,
    };
    format!("{system}_{processor}")
}

/// A manifest gives the whole address of its file: only one under the folder of its maker is
/// taken, and it is kept as the rest of that address.
fn antigravity_release(said: &[u8]) -> Option<AcpRelease> {
    #[derive(Deserialize)]
    struct Manifest {
        version: String,
        url: String,
        sha512: String,
    }
    let manifest: Manifest = serde_json::from_slice(said).ok()?;
    let file = manifest
        .url
        .strip_prefix(ANTIGRAVITY_FILES)?
        .strip_prefix('/')?;
    let plain = file.split('/').all(|part| {
        !part.is_empty()
            && part != ".."
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
    });
    (plain && is_version(&manifest.version) && manifest.sha512.len() == 128).then(|| AcpRelease {
        version: manifest.version,
        file: file.to_owned(),
        bytes: None,
        sum: Some(manifest.sha512),
    })
}

#[cfg(test)]
mod tests;
