//! What a task may lack on the server: a short list of ours, each entry with where it comes from
//! and its sum, downloaded beside the bots' other tools, without root and without the package
//! manager of the system. Nothing outside the list can be named.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicU64},
};

use anarchy_platform::files;
use anarchy_tools::{Http, Wanted, archive, download};
use serde::{Deserialize, Serialize};

use crate::{Core, CoreError, Inner, acp_tools::make_room};

/// The list of ours.
pub(crate) const LIST: &str = include_str!("extras.json");
/// Where, inside the folder of the tools, what was installed is found by the bots.
const FOLDER: &str = "extra";

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Extra {
    pub(crate) key: String,
    program: String,
    /// What it is for, as the bot is told.
    pub(crate) purpose: String,
    systems: std::collections::HashMap<String, Build>,
}

#[derive(Debug, Clone, Deserialize)]
struct Build {
    address: String,
    bytes: u64,
    sha256: String,
    /// The file to take out of the archive at that address.
    inside: Option<String>,
}

/// One that is installed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Installed {
    pub key: String,
    pub bytes: u64,
}

impl Extra {
    fn build(&self) -> Option<&Build> {
        self.systems.get(&system())
    }

    /// What installing it downloads, where this system has it.
    pub(crate) fn download_size(&self) -> Option<u64> {
        self.build().map(|build| build.bytes)
    }

    fn file(&self, folder: &Path) -> PathBuf {
        folder.join(format!("{}{}", self.program, std::env::consts::EXE_SUFFIX))
    }
}

fn system() -> String {
    let system = match std::env::consts::OS {
        "macos" => "macos",
        "windows" => "windows",
        _ => "linux",
    };
    let processor = match std::env::consts::ARCH {
        "aarch64" => "arm64",
        _ => "x64",
    };
    format!("{system}-{processor}")
}

/// # Errors
///
/// Fails when the list is not one.
pub(crate) fn read_list(written: &str) -> Result<Vec<Extra>, CoreError> {
    serde_json::from_str(written).map_err(|_| CoreError::Invalid("the list of programs is broken"))
}

impl Inner {
    /// The folder where the bots find what was installed.
    pub(crate) fn extras_folder(&self) -> PathBuf {
        self.acp.folder.join(FOLDER).join("bin")
    }

    pub(crate) fn extra(&self, key: &str) -> Option<&Extra> {
        self.extras.iter().find(|one| one.key == key)
    }

    pub(crate) fn installed_extras(&self) -> Vec<Installed> {
        let folder = self.extras_folder();
        self.extras
            .iter()
            .filter_map(|one| {
                let bytes = fs::metadata(one.file(&folder)).ok()?.len();
                Some(Installed {
                    key: one.key.clone(),
                    bytes,
                })
            })
            .collect()
    }

    /// Downloads one, checks its sum and puts it where the bots look. The one file appears whole
    /// or not at all.
    pub(crate) async fn install_extra(self: &Arc<Self>, key: &str) -> Result<(), CoreError> {
        let extra = self.extra(key).ok_or(UNKNOWN)?;
        let build = extra.build().ok_or(UNKNOWN)?.clone();
        let folder = self.extras_folder();
        let downloads = self.acp.folder.join(FOLDER).join("download");
        make_room(&self.acp.folder, &downloads, Some(build.bytes))
            .map_err(|_| CoreError::Invalid("there is no room for it"))?;
        // The ending says how it is packed.
        let name = build.address.rsplit('/').next().unwrap_or(key);
        let packed = downloads.join(name);
        let http = Http::new().map_err(|_| CoreError::Crypto)?;
        let wanted = Wanted {
            address: &build.address,
            bytes: Some(build.bytes),
            sha256: Some(&build.sha256),
        };
        download(&http, wanted, &packed, &AtomicU64::new(0), &self.stop)
            .await
            .map_err(|_| CoreError::Invalid("it did not arrive whole and right"))?;
        let file = extra.file(&folder);
        let inside = build.inside;
        let put = tokio::task::spawn_blocking(move || put(&packed, inside.as_deref(), &file));
        put.await
            .map_err(|_| CoreError::Invalid("it could not be put in place"))?
            .map_err(|_| CoreError::Invalid("it could not be put in place"))
    }
}

const UNKNOWN: CoreError = CoreError::Invalid("this is not in our list of programs");

fn put(packed: &Path, inside: Option<&str>, file: &Path) -> io::Result<()> {
    let folder = file.parent().ok_or(io::ErrorKind::NotFound)?;
    fs::create_dir_all(folder)?;
    // Read by the user of the bots, where they run as another.
    for one in [folder.parent(), Some(folder)].into_iter().flatten() {
        files::set_mode(one, 0o755)?;
    }
    let beside = file.with_extension("unfinished");
    match inside {
        Some(inside) => archive::entry(packed, inside, &mut |content| {
            io::copy(content, &mut fs::File::create(&beside)?)?;
            Ok(())
        })?,
        None => {
            fs::rename(packed, &beside)?;
        }
    }
    files::set_mode(&beside, 0o755)?;
    fs::rename(&beside, file)?;
    let _ = fs::remove_file(packed);
    Ok(())
}

impl Core {
    /// Where the bots find the programs installed for a task.
    #[must_use]
    pub fn extras_folder(&self) -> PathBuf {
        self.inner.extras_folder()
    }

    /// The programs of our list that are installed.
    #[must_use]
    pub fn extras(&self) -> Vec<Installed> {
        self.inner.installed_extras()
    }

    /// Takes one away.
    ///
    /// # Errors
    ///
    /// Fails when it is not of our list or cannot be removed.
    pub fn remove_extra(&self, key: &str) -> Result<(), CoreError> {
        let inner = &self.inner;
        let extra = inner.extra(key).ok_or(UNKNOWN)?;
        match fs::remove_file(extra.file(&inner.extras_folder())) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                Err(CoreError::Invalid("it could not be removed"))
            }
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result, ensure};

    use super::*;

    #[test]
    fn every_entry_of_the_list_is_whole_for_each_system_we_ship() -> Result<()> {
        let list = read_list(LIST)?;
        ensure!(!list.is_empty());
        for extra in &list {
            for system in [
                "linux-x64",
                "linux-arm64",
                "macos-arm64",
                "macos-x64",
                "windows-x64",
            ] {
                let build = extra.systems.get(system).context(system)?;
                ensure!(build.address.starts_with("https://github.com/"));
                ensure!(build.bytes > 1_000_000, "{}", extra.key);
                ensure!(
                    build.sha256.len() == 64 && build.sha256.bytes().all(|b| b.is_ascii_hexdigit())
                );
            }
        }
        Ok(())
    }
}
