//! What fills the disk of the server, and cleaning only what can be made again.
//!
//! Nothing here follows a link of the disk, and a cleaning stops at the first thing it does not
//! know.

use std::{
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
};

use anarchy_platform::{files, machine};
use anarchy_store::moments_folder;
use serde::Serialize;

/// What Chromium keeps to open a page faster, inside the profile of a bot.
const CACHES: [&str; 5] = [
    "Default/Cache",
    "Default/Code Cache",
    "Default/GPUCache",
    "GrShaderCache",
    "ShaderCache",
];
/// What Chromium leaves in a profile while it is open.
const OPEN: [&str; 2] = ["SingletonLock", "lockfile"];
/// From this much of the disk in use, the person is told.
pub(crate) const FULL_PERCENT: u64 = 85;

/// Where the server keeps what takes room.
#[derive(Debug, Clone)]
pub(crate) struct Folders {
    pub(crate) data: PathBuf,
    /// The attached files and the documents.
    pub(crate) files: Vec<PathBuf>,
    pub(crate) backups: PathBuf,
    pub(crate) voice: PathBuf,
    /// The profiles of the browsers of the bots.
    pub(crate) profiles: PathBuf,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Space {
    /// Of the disk of the data.
    total: u64,
    used: u64,
    files: u64,
    backups: u64,
    /// The voice and the browsers, without what can be cleaned.
    voice: u64,
    cleanable: u64,
}

/// How much of the disk that holds `folder` is in use, and how much it has.
pub(crate) fn disk(folder: &Path) -> io::Result<(u64, u64)> {
    let total = machine::total_space(folder)?;
    Ok((total.saturating_sub(machine::free_space(folder)?), total))
}

pub(crate) fn is_full(used: u64, total: u64) -> bool {
    used.saturating_mul(100) >= total.saturating_mul(FULL_PERCENT) && total > 0
}

impl Folders {
    /// Walks the folders, which may take a while: call it off the threads of the connections.
    /// `old` are folders of the program that nothing uses anymore.
    pub(crate) fn measure(&self, old: &[PathBuf]) -> io::Result<Space> {
        let (used, total) = disk(&self.data)?;
        let mut seen = HashSet::new();
        let caches = self.cleanable(old)?;
        let mut size = |folder: &Path| size(folder, &caches, &mut seen);
        let cleanable = caches.iter().map(|folder| size(folder)).sum();
        let files = self.files.iter().map(|folder| size(folder)).sum();
        let backups = size(&self.backups) + size(&moments_folder(&self.backups));
        // What can be cleaned is left out of the rest, and so counted once.
        let voice = size(&self.voice) + size(&self.profiles);
        Ok(Space {
            total,
            used,
            files,
            backups,
            voice,
            cleanable,
        })
    }

    /// The folders that may be removed: the caches of the browsers that are closed, and what
    /// `old` names.
    fn cleanable(&self, old: &[PathBuf]) -> io::Result<Vec<PathBuf>> {
        let mut found = old.to_vec();
        let profiles = match fs::read_dir(&self.profiles) {
            Ok(profiles) => profiles,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(found),
            Err(error) => return Err(error),
        };
        for profile in profiles {
            let profile = profile?;
            // Only the folders of the bots are there. Anything else is not of this program.
            if !profile.file_type()?.is_dir() {
                break;
            }
            let profile = profile.path();
            if OPEN
                .iter()
                .any(|mark| profile.join(mark).symlink_metadata().is_ok())
            {
                continue;
            }
            found.extend(
                CACHES
                    .iter()
                    .map(|cache| profile.join(cache))
                    .filter(|cache| is_folder(cache)),
            );
        }
        Ok(found)
    }

    /// Removes what can be made again, and says how many bytes that was.
    pub(crate) fn clean(&self, old: &[PathBuf]) -> io::Result<u64> {
        let mut seen = HashSet::new();
        let mut freed = 0;
        for folder in self.cleanable(old)? {
            let bytes = size(&folder, &[], &mut seen);
            remove(&folder)?;
            freed += bytes;
        }
        Ok(freed)
    }
}

/// A folder that is itself one, and not a link to another.
fn is_folder(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|found| found.is_dir())
}

/// The bytes of the files below `folder`, each counted once however many names it has, without
/// what is in the folders of `left_out`. What cannot be read is left out too: a number a little
/// short is better than none.
fn size(folder: &Path, left_out: &[PathBuf], seen: &mut HashSet<files::Identity>) -> u64 {
    let mut bytes = 0;
    let mut folders = vec![folder.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            // Of the entry itself: a link is never followed.
            let Ok(found) = entry.metadata() else {
                continue;
            };
            if found.is_dir() {
                let inner = entry.path();
                if !left_out.contains(&inner) {
                    folders.push(inner);
                }
            } else if found.is_file() && first_time(&entry.path(), &found, seen) {
                bytes += found.len();
            }
        }
    }
    bytes
}

/// The copies of the backups share the files that did not change. Where telling two names of one
/// file apart takes opening it, it is counted by each of them.
fn first_time(path: &Path, found: &fs::Metadata, seen: &mut HashSet<files::Identity>) -> bool {
    if cfg!(windows) {
        return true;
    }
    files::identity(path, found).is_none_or(|identity| seen.insert(identity))
}

/// Removes a folder with all in it, stopping at a link or anything else that is neither a file
/// nor a folder.
fn remove(folder: &Path) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() {
            remove(&entry.path())?;
        } else if kind.is_file() {
            fs::remove_file(entry.path())?;
        } else {
            return Err(io::Error::other("found what this program did not make"));
        }
    }
    fs::remove_dir(folder)
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result, ensure};

    use super::*;

    fn folders(root: &Path) -> Folders {
        Folders {
            data: root.to_owned(),
            files: vec![root.join("files")],
            backups: root.join("backups"),
            voice: root.join("voice"),
            profiles: root.join("browser"),
        }
    }

    fn put(path: &Path, bytes: usize) -> Result<()> {
        fs::create_dir_all(path.parent().context("no folder")?)?;
        fs::write(path, vec![0; bytes])?;
        Ok(())
    }

    #[test]
    fn only_the_caches_of_closed_browsers_are_cleaned() -> Result<()> {
        let root = tempfile::tempdir()?;
        let kept = folders(root.path());
        let closed = root.path().join("browser/ana");
        let open = root.path().join("browser/bia");
        put(&closed.join("Default/Cache/a"), 10)?;
        put(&closed.join("Default/Cookies"), 3)?;
        put(&open.join("Default/Cache/b"), 20)?;
        put(&open.join("lockfile"), 0)?;
        put(&root.path().join("files/c"), 7)?;

        let space = kept.measure(&[])?;
        ensure!(space.cleanable == 10, "{space:?}");
        ensure!(space.files == 7 && space.voice == 23, "{space:?}");
        ensure!(space.total >= space.used);

        ensure!(kept.clean(&[])? == 10);
        ensure!(!closed.join("Default/Cache").exists());
        ensure!(closed.join("Default/Cookies").exists());
        ensure!(open.join("Default/Cache/b").exists());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn a_cleaning_follows_no_link_and_stops_at_it() -> Result<()> {
        let root = tempfile::tempdir()?;
        let kept = folders(root.path());
        let outside = root.path().join("mine");
        put(&outside.join("photo"), 100)?;
        let cache = root.path().join("browser/ana/Default/Cache");
        fs::create_dir_all(&cache)?;
        std::os::unix::fs::symlink(&outside, cache.join("way-out"))?;

        ensure!(kept.clean(&[]).is_err());
        ensure!(outside.join("photo").exists());
        // Nor is what a link leads to counted.
        ensure!(kept.measure(&[])?.cleanable == 0);
        Ok(())
    }

    /// Only here: elsewhere a million files take too long to make.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_folder_with_a_million_files_is_measured() -> Result<()> {
        let root = tempfile::tempdir()?;
        for folder in 0..1_000 {
            let folder = root.path().join(format!("files/{folder}"));
            fs::create_dir_all(&folder)?;
            fs::write(folder.join("0"), b"x")?;
            // Names of one file, which are quicker to make than files and are counted once.
            for name in 1..1_000 {
                fs::hard_link(folder.join("0"), folder.join(name.to_string()))?;
            }
        }
        let space = folders(root.path()).measure(&[])?;
        ensure!(space.files == 1_000, "{space:?}");
        Ok(())
    }
}
