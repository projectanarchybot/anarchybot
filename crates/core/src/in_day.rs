//! The two tools with accounts kept in day: a newer version is downloaded beside, checked by the
//! sum its makers publish, tried without a turn and taken into use between turns. One that does
//! not pass the trial is put away, and the version before stays.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::AtomicU64,
    time::Duration,
};

use anarchy_engine::{Launch, codex::CodexServer, run_tool};
use anarchy_platform::files;
use anarchy_store::{Engine, EngineVersion};
use anarchy_tools::{DownloadError, Http, Wanted, archive, download, read};
use serde::Deserialize;

use crate::{Core, CoreError, Event, Inner, accounts::version, log, notices::Happened, now};

const CLAUDE: &str = "https://downloads.claude.ai/claude-code-releases";
const CODEX: &str = "https://api.github.com/repos/openai/codex/releases/latest";
const CODEX_FILES: &str = "https://github.com/openai/codex/releases/download";
/// What Codex puts before the number in the names of its releases.
const CODEX_TAG: &str = "rust-v";
const LARGEST_LIST: usize = 4 * 1024 * 1024;
const ANSWERS_WITHIN: Duration = Duration::from_secs(30);
/// The tools this is done for.
const KEPT: [Engine; 2] = [Engine::Claude, Engine::Codex];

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
#[derive(Debug)]
struct Release {
    version: String,
    address: String,
    bytes: u64,
    sha256: String,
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
            let Some(version) = inner.version_of(&inner.engines.program(engine)).await else {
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
            old.extend(
                entries
                    .map(|entry| entry.path())
                    .filter(|version| !used.starts_with(version)),
            );
        }
        old
    }

    /// Looks for newer versions and takes into use what passes the trial, when the person wants
    /// that.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn keep_tools_in_day(&self) -> Result<(), CoreError> {
        let inner = &self.inner;
        if inner.engines.run_elsewhere() || !inner.store.tools_in_day().await? {
            return Ok(());
        }
        for engine in KEPT {
            inner.keep_in_day(engine).await?;
        }
        Ok(())
    }
}

impl Inner {
    /// Puts back in use what was downloaded before, when it still opens and the computer has
    /// nothing newer by itself.
    pub(crate) async fn take_up_downloaded(&self) -> Result<(), CoreError> {
        if self.engines.run_elsewhere() {
            return Ok(());
        }
        for kept in self.store.engine_versions().await? {
            let program = self.downloaded(kept.engine, &kept.version);
            if !program.is_file() {
                continue;
            }
            let own = self.version_of(&self.engines.program(kept.engine)).await;
            let older = own.is_some_and(|own| newer(&own, &kept.version));
            if !older && self.version_of(&program).await.is_some() {
                self.engines.set_program(kept.engine, program);
            }
        }
        Ok(())
    }

    async fn keep_in_day(&self, engine: Engine) -> Result<(), CoreError> {
        // Only what is here already: a tool the person never had is not installed for them.
        let Some(current) = self.version_of(&self.engines.program(engine)).await else {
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
        let kept = kept.into_iter().find(|kept| kept.engine == engine);
        let failed = kept.as_ref().and_then(|kept| kept.failed.as_deref());
        // Never an older one, and one that failed is not tried again.
        if !newer(&release.version, &current) || failed == Some(release.version.as_str()) {
            return Ok(());
        }
        let program = self.downloaded(engine, &release.version);
        let change = match self.install(engine, &release, &program).await {
            Ok(()) => {
                self.engines.set_program(engine, program);
                // What runs ends on the version it began with; what comes next starts the new.
                self.engines.changed(engine).await;
                EngineVersion {
                    engine,
                    version: release.version.clone(),
                    changed_at: Some(now()),
                    failed: None,
                }
            }
            Err(error) => {
                tracing::warn!(%error, ?engine, version = release.version, "did not pass");
                if let Some(folder) = program.parent()
                    && let Err(error) = fs::remove_dir_all(folder)
                {
                    log("could not put away a version that failed", &error);
                }
                // A network that fails says nothing of the version.
                let cause = error.get_ref().and_then(|cause| cause.downcast_ref());
                if matches!(cause, Some(DownloadError::Network)) {
                    return Ok(());
                }
                // Told this once: one that failed is not tried again.
                let name = if engine == Engine::Codex {
                    "Codex"
                } else {
                    "Claude Code"
                };
                self.notices.happened(Happened::ToolKept(name));
                EngineVersion {
                    engine,
                    version: kept.as_ref().map_or(current, |kept| kept.version.clone()),
                    changed_at: kept.and_then(|kept| kept.changed_at),
                    failed: Some(release.version),
                }
            }
        };
        self.store.keep_engine_version(change).await?;
        self.tell(Event::Workspace);
        Ok(())
    }

    /// Downloads a release, puts its program at `program` and tries it.
    async fn install(&self, engine: Engine, release: &Release, program: &Path) -> io::Result<()> {
        let folder = program.parent().ok_or(io::ErrorKind::InvalidInput)?;
        files::create_private_folder(folder)?;
        let file = folder.join("download");
        let http = Http::new().map_err(io::Error::other)?;
        let wanted = Wanted {
            address: &release.address,
            bytes: Some(release.bytes),
            sha256: Some(&release.sha256),
        };
        let done = AtomicU64::new(0);
        download(&http, wanted, &file, &done, &self.stop)
            .await
            .map_err(io::Error::other)?;
        match engine {
            // Its file is the program itself.
            Engine::Claude => fs::rename(&file, program)?,
            _ => {
                let unpacked = folder.join("unpacked");
                let (from, into) = (file.clone(), unpacked.clone());
                tokio::task::spawn_blocking(move || archive::unpack(&from, &into))
                    .await
                    .map_err(io::Error::other)??;
                fs::rename(unpacked.join(codex_file()), program)?;
                fs::remove_dir_all(unpacked)?;
                fs::remove_file(&file)?;
            }
        }
        files::set_mode(program, 0o755)?;
        self.try_tool(engine, program, &release.version).await
    }

    /// Opens it and asks what it is, with no turn: nothing is spent and nothing is said.
    async fn try_tool(&self, engine: Engine, program: &Path, expected: &str) -> io::Result<()> {
        let said = self.version_of(program).await;
        if said.as_deref() != Some(expected) {
            return Err(io::Error::other("it does not say the version expected"));
        }
        if engine == Engine::Codex {
            // The way it is spoken to has to work, not only its name.
            let launch = Launch::new(program, std::env::temp_dir());
            CodexServer::start(&launch)
                .await
                .map_err(io::Error::other)?;
        }
        Ok(())
    }

    async fn version_of(&self, program: &Path) -> Option<String> {
        let launch = Launch::new(program, std::env::temp_dir());
        let said = run_tool(&launch, &["--version"], ANSWERS_WITHIN)
            .await
            .ok()?;
        said.success.then(|| version(&said.stdout)).flatten()
    }

    /// Where a version this program downloads is kept.
    fn downloaded(&self, engine: Engine, version: &str) -> PathBuf {
        let name = engine.name();
        let program = if cfg!(windows) {
            format!("{name}.exe")
        } else {
            name.to_owned()
        };
        let folder = self.acp.folder.join("engines");
        folder.join(name).join(version).join(program)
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
    let name = format!("{}.tar.gz", codex_file());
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

/// The name of the program inside the archive of Codex.
fn codex_file() -> String {
    let processor = std::env::consts::ARCH;
    match std::env::consts::OS {
        "macos" => format!("codex-{processor}-apple-darwin"),
        "windows" => format!("codex-{processor}-pc-windows-msvc.exe"),
        _ => format!("codex-{processor}-unknown-linux-musl"),
    }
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

        let name = format!("{}.tar.gz", codex_file());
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
