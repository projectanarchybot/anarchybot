//! Where each folder of the team will be on the new machine, all under `/projects`.

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

use serde::Serialize;

/// The folder of the projects on the new machine.
/// The folder of the projects on a new machine that is a container.
pub(super) const PROJECTS: &str = "/projects";
/// The folder the assistant of a person works in there. No other folder may take the name.
const ASSISTANT: &str = "assistant";
/// The longest name a folder may have, in bytes, with room for a number after it.
const LONGEST_NAME: usize = 240;

/// What a folder carries nothing of, apart from its own entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Carried {
    Whole,
    /// The home of the person or a folder above it: it holds their accounts and keys.
    TooBroad,
    /// There is no such folder any more.
    Missing,
    /// It is where the program keeps what stays.
    Private,
}

/// A folder that has a name of its own in `/projects`. Folders inside it go along with it.
#[derive(Debug)]
pub(super) struct Top {
    pub path: PathBuf,
    /// Under `/projects`. Empty for the folder that already is `/projects`.
    pub name: String,
    pub carried: Carried,
}

/// What stays on this machine wherever it is found.
#[derive(Debug, Default)]
pub(super) struct Kept {
    /// The folders of the program: the database, the key of the vault, accounts, profiles.
    pub folders: Vec<PathBuf>,
    pub home: Option<PathBuf>,
}

impl Kept {
    pub(super) fn holds(&self, path: &Path) -> bool {
        self.folders.iter().any(|folder| folder == path)
    }

    fn inside(&self, path: &Path) -> bool {
        self.folders.iter().any(|folder| path.starts_with(folder))
    }

    fn too_broad(&self, path: &Path) -> bool {
        // The top of everything, or of a drive.
        path.parent().is_none()
            || self
                .home
                .as_ref()
                .is_some_and(|home| home.starts_with(path))
    }
}

/// Whether a folder is left out of what goes because it is made again from the rest.
pub(super) fn is_rebuilt(folder: &Path) -> bool {
    match folder.file_name().and_then(|name| name.to_str()) {
        Some("node_modules") => true,
        // Only the one a build tool made: a folder of the person may have the name.
        Some("target") => {
            let beside = |name| folder.with_file_name(name).is_file();
            beside("Cargo.toml") || beside("pom.xml") || folder.join("CACHEDIR.TAG").is_file()
        }
        _ => false,
    }
}

#[derive(Debug)]
pub(super) struct Places {
    /// Sorted by name.
    pub tops: Vec<Top>,
    /// The folder of the projects there.
    root: String,
}

impl Places {
    /// `folders` are every folder the database knows, `assistants` those of them where an
    /// assistant works.
    pub(super) fn new(folders: &[String], assistants: &[String], kept: &Kept, root: &str) -> Self {
        let mut folders: Vec<&Path> = folders.iter().map(Path::new).collect();
        // Outer ones first, so that an inner one finds them.
        folders.sort_unstable_by_key(|folder| (folder.components().count(), *folder));
        folders.dedup();
        let assistants: HashSet<&Path> = assistants.iter().map(Path::new).collect();
        let mut tops: Vec<Top> = Vec::new();
        for folder in folders {
            let held = tops
                .iter()
                .any(|top| top.carried == Carried::Whole && reaches(&top.path, folder, kept));
            if held {
                continue;
            }
            let carried = if kept.too_broad(folder) {
                Carried::TooBroad
            } else if kept.inside(folder) && !assistants.contains(folder) {
                Carried::Private
            } else if !folder.is_dir() {
                Carried::Missing
            } else {
                Carried::Whole
            };
            tops.push(Top {
                path: folder.to_owned(),
                name: String::new(),
                carried,
            });
        }
        name(&mut tops, &assistants, root);
        Self {
            tops,
            root: root.to_owned(),
        }
    }

    /// Where a folder will be, when it is one of these or inside one.
    pub(super) fn relocate(&self, folder: &str) -> Option<String> {
        let folder = Path::new(folder);
        let top = self
            .tops
            .iter()
            .filter(|top| folder.starts_with(&top.path))
            .max_by_key(|top| top.path.components().count())?;
        // Where it goes is written as that machine writes paths, whatever this one is.
        let mut moved = format!("{}/{}", self.root, top.name);
        for part in folder.strip_prefix(&top.path).ok()?.components() {
            if !moved.ends_with('/') {
                moved.push('/');
            }
            moved.push_str(part.as_os_str().to_str()?);
        }
        Some(moved)
    }
}

/// Whether what goes of `outer` includes `inner`: it is inside, and nothing on the way to it
/// is left out.
fn reaches(outer: &Path, inner: &Path, kept: &Kept) -> bool {
    inner.starts_with(outer)
        && inner
            .ancestors()
            .take_while(|folder| *folder != outer)
            .all(|folder| !kept.holds(folder) && !is_rebuilt(folder))
}

/// Gives each folder a name of its own: two folders called the same get a number.
fn name(tops: &mut [Top], assistants: &HashSet<&Path>, root: &str) {
    tops.sort_unstable_by(|a, b| {
        let order = |top: &Top| {
            let first = assistants.contains(top.path.as_path()) || top.path == Path::new(root);
            (!first, top.path.clone())
        };
        order(a).cmp(&order(b))
    });
    let mut taken = HashSet::new();
    // What the folder of the projects itself holds keeps its name.
    if tops.iter().any(|top| top.path == Path::new(root)) {
        let entries = fs::read_dir(root).into_iter().flatten().flatten();
        taken.extend(entries.filter_map(|entry| entry.file_name().into_string().ok()));
    }
    let has_assistant = tops
        .iter()
        .any(|top| assistants.contains(top.path.as_path()));
    if !has_assistant {
        taken.insert(ASSISTANT.to_owned());
    }
    for top in tops.iter_mut() {
        if top.path == Path::new(root) {
            continue;
        }
        let wanted = if assistants.contains(top.path.as_path()) {
            ASSISTANT
        } else {
            top.path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("project")
        };
        let wanted = &wanted[..wanted.floor_char_boundary(LONGEST_NAME)];
        let mut unique = wanted.to_owned();
        let mut number = 1;
        while !taken.insert(unique.clone()) {
            number += 1;
            unique = format!("{wanted}-{number}");
        }
        top.name = unique;
    }
    tops.sort_unstable_by(|a, b| a.name.cmp(&b.name));
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;

    #[test]
    fn each_folder_gets_a_place_of_its_own() -> Result<()> {
        let root = tempfile::tempdir()?;
        let at = |below: &str| -> Result<String> {
            let folder = root.path().join(below);
            fs::create_dir_all(&folder)?;
            Ok(folder.to_str().context("a path")?.to_owned())
        };
        let home = at("home")?;
        let folders = [
            home.clone(),
            at("home/a/site")?,
            at("home/b/site")?,
            at("home/b/site/docs")?,
            at("home/b/site/node_modules/inner")?,
            at("home/c/assistant")?,
            at("data/assistant")?,
            at("data/other")?,
        ];
        let kept = Kept {
            folders: vec![root.path().join("data")],
            home: Some(PathBuf::from(&home)),
        };
        let places = Places::new(&folders, &folders[6..7], &kept, PROJECTS);
        let moved: Vec<_> = folders
            .iter()
            .map(|folder| places.relocate(folder))
            .collect();

        let expected = [
            "home",
            "site",
            "site-2",
            "site-2/docs",
            "inner",
            "assistant-2",
            "assistant",
            "other",
        ]
        .map(|name| Some(format!("/projects/{name}")));
        assert_eq!(moved, expected);
        let carried = |name: &str| places.tops.iter().find(|top| top.name == name);
        assert_eq!(
            carried("home").map(|top| top.carried),
            Some(Carried::TooBroad)
        );
        assert_eq!(
            carried("other").map(|top| top.carried),
            Some(Carried::Private)
        );
        assert_eq!(
            carried("assistant").map(|top| top.carried),
            Some(Carried::Whole)
        );
        Ok(())
    }
}
