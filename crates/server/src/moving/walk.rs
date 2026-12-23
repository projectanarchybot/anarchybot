//! Goes through what is inside a folder, taking what goes to the new machine and counting what
//! does not. Links are never followed.

use std::{
    fs::{self, File, Metadata},
    io,
    path::{Component, Path, PathBuf},
    time::UNIX_EPOCH,
};

use anarchy_platform::files;

use super::place::{Kept, is_rebuilt};

/// The key of the vault of this program or of another one: it never goes.
const VAULT_KEY: &str = "vault.key";

/// One thing found, under its name in the archive.
pub(super) struct Found<'a> {
    /// Below the folder that was walked.
    pub below: &'a Path,
    /// When it was last changed, in seconds.
    pub changed: i64,
    pub kind: Kind<'a>,
}

pub(super) enum Kind<'a> {
    Folder,
    File {
        path: &'a Path,
        bytes: u64,
        runs: bool,
    },
    /// To a place inside the same folder, from where the link is.
    Link(&'a Path),
}

/// What was not taken.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Left {
    /// Folders that are made again from the rest.
    pub rebuilt: u64,
    /// Links that lead out of their project, or nowhere.
    pub links: u64,
    /// What the program is not allowed to read.
    pub unreadable: u64,
}

/// The file being written, which must not take itself in.
pub(super) type Own<'a> = Option<&'a files::Identity>;

pub(super) fn walk(
    root: &Path,
    kept: &Kept,
    own: Own<'_>,
    left: &mut Left,
    visit: &mut dyn FnMut(Found<'_>) -> io::Result<()>,
) -> io::Result<()> {
    let mut folders = vec![root.to_owned()];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = fs::read_dir(&folder) else {
            left.unreadable += 1;
            continue;
        };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
        paths.sort_unstable();
        for path in paths {
            let Ok(metadata) = fs::symlink_metadata(&path) else {
                left.unreadable += 1;
                continue;
            };
            let Ok(below) = path.strip_prefix(root) else {
                continue;
            };
            let mut found = |kind: Kind<'_>| {
                visit(Found {
                    below,
                    changed: seconds(&metadata),
                    kind,
                })
            };
            if metadata.is_dir() {
                if kept.holds(&path) {
                    continue;
                }
                if is_rebuilt(&path) {
                    left.rebuilt += 1;
                    continue;
                }
                found(Kind::Folder)?;
                folders.push(path.clone());
            } else if metadata.is_symlink() {
                match inside(root, &path) {
                    Some(target) => found(Kind::Link(&target))?,
                    None => left.links += 1,
                }
            } else if metadata.is_file() && !is_left(&path, &metadata, own) {
                if File::open(&path).is_err() {
                    left.unreadable += 1;
                    continue;
                }
                found(Kind::File {
                    path: &path,
                    bytes: metadata.len(),
                    runs: files::runs(&metadata),
                })?;
            }
        }
    }
    Ok(())
}

fn is_left(path: &Path, metadata: &Metadata, own: Own<'_>) -> bool {
    path.file_name().is_some_and(|name| name == VAULT_KEY)
        || own.is_some_and(|own| files::identity(path, metadata).as_ref() == Some(own))
}

/// When it was last changed, in seconds since 1970.
fn seconds(metadata: &Metadata) -> i64 {
    let modified = metadata.modified().ok();
    let since = modified.and_then(|at| at.duration_since(UNIX_EPOCH).ok());
    since.map_or(0, |since| {
        i64::try_from(since.as_secs()).unwrap_or(i64::MAX)
    })
}

/// Where a link leads, told from where it is, when that is inside `root`. It is the real place,
/// so that no chain of links is left that could lead elsewhere.
fn inside(root: &Path, link: &Path) -> Option<PathBuf> {
    let target = fs::canonicalize(link).ok()?;
    let root_real = fs::canonicalize(root).ok()?;
    let target = target.strip_prefix(&root_real).ok()?;
    let from = link.parent()?.strip_prefix(root).ok()?;
    let shared = from
        .components()
        .zip(target.components())
        .take_while(|(a, b)| a == b)
        .count();
    let up = from.components().skip(shared).map(|_| Component::ParentDir);
    let relative: PathBuf = up.chain(target.components().skip(shared)).collect();
    Some(if relative.as_os_str().is_empty() {
        ".".into()
    } else {
        relative
    })
}
