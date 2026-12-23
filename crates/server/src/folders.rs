//! The folders that begin with what was typed, to choose a project. Names only: nothing inside a
//! file is ever read.

use std::{
    fs::{self, DirEntry},
    path::Path,
};

use anarchy_platform::files;
use anarchy_store::Project;

use crate::{
    home::Home,
    wire::{Folder, Folders},
};

const MOST: usize = 100;

/// Blocks while the folder is read. `None` when what was typed is not a place to look in; a place
/// that does not exist just has no folders.
pub(crate) fn list(home: &Home, typed: &str, projects: &[Project]) -> Option<Folders> {
    let typed = match typed {
        "" | "~" => home.expand("~/"),
        typed => home.expand(typed),
    };
    let typed = files::slashed(&typed);
    let (parent, start) = typed.rsplit_once('/')?;
    // The top of everything, and of a drive, is written with its slash.
    let top = format!("{parent}/");
    let parent = if parent.is_empty() || parent.ends_with(':') {
        &top
    } else {
        parent
    };
    if !Path::new(parent).is_absolute() {
        return None;
    }
    // The real one, so that a folder is recognized as a project whatever way led to it.
    let real = files::canonicalize(Path::new(parent)).unwrap_or_else(|_| parent.into());
    let entries = fs::read_dir(&real).into_iter().flatten().flatten();
    let mut names: Vec<_> = entries
        .filter_map(|entry| Some((folder_name(&entry, start)?, entry)))
        .collect();
    names.sort_unstable_by(|(a, _), (b, _)| a.cmp(b));
    let folders = names
        .into_iter()
        .take(MOST)
        .map(|(name, entry)| {
            let mut path = entry.path();
            if entry.file_type().is_ok_and(|kind| kind.is_symlink()) {
                path = files::canonicalize(&path).unwrap_or(path);
            }
            let project = projects
                .iter()
                .find(|project| Path::new(&project.path) == path);
            Folder {
                path: home.shorten(&Path::new(parent).join(&name).to_string_lossy()),
                git: path.join(".git").exists(),
                project_id: project.map(|project| project.id.clone()),
                name,
            }
        })
        .collect();
    Some(Folders {
        path: home.shorten(parent),
        folders,
    })
}

/// The name of an entry that is a folder and begins with `start`. Hidden ones only when the start
/// has the dot.
fn folder_name(entry: &DirEntry, start: &str) -> Option<String> {
    let name = entry.file_name().into_string().ok()?;
    if !name.starts_with(start) || (name.starts_with('.') && !start.starts_with('.')) {
        return None;
    }
    let kind = entry.file_type().ok()?;
    let is_folder = kind.is_dir() || (kind.is_symlink() && entry.path().is_dir());
    is_folder.then_some(name)
}
