//! Everything on one machine, in one file, to go and live on another: what there is to say before
//! it starts, and the file itself, as a command writes it or as a browser downloads it.

mod archive;
mod download;
mod place;
mod walk;

use std::{
    fs,
    io::{self, BufWriter, Write},
    path::{Path, PathBuf},
};

use anarchy_core::{forget_sealed, now};
use anarchy_platform::files;
use anarchy_store::{StoreError, TypedAgain, copy_to_move, to_move};
use serde::Serialize;

pub(crate) use download::{EXPORT, Moving, download};

pub use place::Carried;

use place::{Kept, Places};
use walk::{Kind, Left, Own, walk};

/// How much is written at once.
const PIECE: usize = 64 * 1024;
/// How the copies of the database made to move are named.
pub(crate) const SCRATCH: &str = "moving-";

/// Takes away the copies that a process left when it died before its end: each is a whole
/// database. One that `export` is making beside a server that starts is lost, and asked again.
pub(crate) fn clear_left_over(data: &Path) -> io::Result<()> {
    for entry in fs::read_dir(data)? {
        let entry = entry?;
        if entry.file_name().to_string_lossy().starts_with(SCRATCH) {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

/// Where the things to move are.
#[derive(Debug, Clone)]
pub(crate) struct Source {
    pub database: PathBuf,
    /// The attached files.
    pub files: PathBuf,
    /// The folders of the program, which never go as folders of a project.
    pub own: Vec<PathBuf>,
    pub home: Option<PathBuf>,
    /// Folders taken along that may not be projects yet.
    pub added: Vec<String>,
    /// The folder of the projects where this goes, when it is not that of a container.
    pub root: Option<String>,
}

/// What goes and what does not, told before it starts.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    /// Before it is compressed.
    pub bytes: u64,
    pub files: u64,
    pub folders: Vec<PlanFolder>,
    /// Folders that are made again from the rest, which stay.
    pub rebuilt: u64,
    /// Links that lead out of their project, which stay.
    pub links: u64,
    pub unreadable: u64,
    pub typed_again: TypedAgain,
    /// Downloading it takes the code of the program.
    pub needs_code: bool,
}

#[derive(Debug, Serialize)]
pub struct PlanFolder {
    /// Where it is now.
    pub from: String,
    /// The name it gets among the projects of the new machine.
    pub to: String,
    pub carried: Carried,
}

/// A copy of the database made ready, and where the rest is read from.
struct Ready {
    stamp: String,
    /// The copy, removed when this is dropped.
    database: Scratch,
    files: PathBuf,
    attachments: Vec<PathBuf>,
    places: Places,
    kept: Kept,
}

/// A file that is only there while it is used.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        // One that stays is in the folder of the data, where the database itself is.
        let _ = fs::remove_file(&self.0);
    }
}

impl Source {
    /// The real paths, which are what folders are known by.
    fn kept(&self) -> Kept {
        let real = |path: &PathBuf| files::canonicalize(path).unwrap_or_else(|_| path.clone());
        Kept {
            folders: self.own.iter().map(real).collect(),
            home: self.home.as_ref().map(real),
        }
    }

    fn places(&self, found: &anarchy_store::ToMove, kept: &Kept) -> Places {
        let folders = [&found.projects, &found.agent_folders, &self.added];
        let folders: Vec<String> = folders.into_iter().flatten().cloned().collect();
        let root = self.root.as_deref().unwrap_or(place::PROJECTS);
        Places::new(&folders, &found.assistant_folders, kept, root)
    }

    /// Reads everything once, to say its size. Blocks for as long as that takes.
    fn plan(&self) -> Result<Plan, StoreError> {
        let found = to_move(&self.database, forget_sealed)?;
        let kept = self.kept();
        let places = self.places(&found, &kept);
        let attached = found.attachments.iter().map(|file| self.files.join(file));
        let (mut bytes, mut files) = (fs::metadata(&self.database)?.len(), 1);
        for file in attached {
            if let Ok(metadata) = fs::metadata(file) {
                bytes += metadata.len();
                files += 1;
            }
        }
        let mut left = Left::default();
        let mut folders = Vec::new();
        for top in &places.tops {
            if top.carried == Carried::Whole {
                walk(&top.path, &kept, None, &mut left, &mut |one| {
                    if let Kind::File { bytes: size, .. } = one.kind {
                        bytes += size;
                        files += 1;
                    }
                    Ok(())
                })?;
            }
            folders.push(PlanFolder {
                from: top.path.to_string_lossy().into_owned(),
                to: top.name.clone(),
                carried: top.carried,
            });
        }
        Ok(Plan {
            bytes,
            files,
            folders,
            rebuilt: left.rebuilt,
            links: left.links,
            unreadable: left.unreadable,
            typed_again: found.typed_again,
            needs_code: false,
        })
    }

    /// Copies the database and rewrites the copy. Blocks.
    fn ready(&self) -> Result<Ready, StoreError> {
        let found = to_move(&self.database, forget_sealed)?;
        let kept = self.kept();
        let places = self.places(&found, &kept);
        let name = format!("{SCRATCH}{}.db", uuid::Uuid::new_v4().simple());
        let database = Scratch(self.database.with_file_name(name));
        let relocate = |folder: &str| places.relocate(folder);
        let stamp = copy_to_move(
            &self.database,
            &database.0,
            now(),
            &self.added,
            relocate,
            forget_sealed,
        )?;
        Ok(Ready {
            stamp,
            database,
            files: self.files.clone(),
            attachments: found.attachments,
            places,
            kept,
        })
    }
}

impl Ready {
    /// Writes the archive into `into`, buffered.
    fn write(&self, into: impl Write, own: Own<'_>) -> io::Result<()> {
        archive::write(self, BufWriter::with_capacity(PIECE, into), own)
    }
}

/// Writes the file of a move to `into`, which must not exist, after `tell` heard what goes.
pub(crate) fn write_file(
    source: &Source,
    into: &Path,
    tell: impl FnOnce(&Plan),
) -> Result<(), StoreError> {
    tell(&source.plan()?);
    let ready = source.ready()?;
    let file = files::private_options()
        .write(true)
        .create_new(true)
        .open(into)?;
    let own = files::identity(into, &file.metadata()?);
    let written = ready
        .write(&file, own.as_ref())
        .and_then(|()| file.sync_all());
    if written.is_err() {
        fs::remove_file(into)?;
    }
    Ok(written?)
}
