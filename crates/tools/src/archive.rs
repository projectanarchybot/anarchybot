//! The archives makers publish, a `.tar.gz` or a `.zip`: one file taken out of one, or all of it
//! unpacked. No name inside says where anything is written outside the folder asked for. A `.zip`
//! a person sends is only listed and read, one file at a time, within bounds.

mod looked;
mod packed;
mod zipped;

use std::{
    fs::{self, File},
    io::{self, Read},
    ops::ControlFlow,
    path::{Component, Path, PathBuf},
};

use anarchy_platform::files;

/// What one archive may hold.
const MOST_BYTES: u64 = 3 * 1000 * 1000 * 1000;
const MOST_ENTRIES: usize = 100_000;
const FOLDER_MODE: u32 = 0o755;
const PROGRAM_MODE: u32 = 0o755;
const FILE_MODE: u32 = 0o644;

pub use looked::{Entry, EntryKind, LARGEST_ENTRY, Refusal, contents, read};

/// What is done with a file once it is found.
pub type Take<'a> = &'a mut dyn FnMut(&mut dyn Read) -> io::Result<()>;

/// What one entry is.
enum Kind {
    File {
        runs: bool,
    },
    Folder,
    /// A link to what it names, beside it.
    Link(PathBuf),
    /// Notes of the format itself, which are no file.
    Note,
    Other,
}

/// Sees one entry: its name, what it is and what is in it.
type Visit<'a> = &'a mut dyn FnMut(&Path, Kind, &mut dyn Read) -> io::Result<ControlFlow<()>>;

fn walk(archive: &Path, visit: Visit<'_>) -> io::Result<()> {
    let zip = archive
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("zip"));
    let file = File::open(archive)?;
    if zip {
        zipped::walk(file, visit)
    } else {
        packed::walk(file, visit)
    }
}

/// Hands `take` the file called `name` inside `archive`, wherever it is in it.
///
/// # Errors
///
/// Fails when the archive cannot be read, has no such file, or `take` does.
pub fn entry(archive: &Path, name: &str, take: Take<'_>) -> io::Result<()> {
    let mut found = false;
    walk(archive, &mut |path, kind, content| {
        if matches!(kind, Kind::File { .. }) && path.file_name() == Some(name.as_ref()) {
            found = true;
            take(content)?;
            return Ok(ControlFlow::Break(()));
        }
        Ok(ControlFlow::Continue(()))
    })?;
    if found {
        Ok(())
    } else {
        Err(io::ErrorKind::NotFound.into())
    }
}

/// Unpacks all of `archive` into `into`, which is made and must be empty. Nothing is written
/// outside it, and a link only leads to what is inside.
///
/// # Errors
///
/// Fails when the archive cannot be read, holds what may not be unpacked, or cannot be written.
/// What was written stays, for the caller to remove.
pub fn unpack(archive: &Path, into: &Path) -> io::Result<()> {
    make_folder(into)?;
    let mut entries = 0;
    let mut room = MOST_BYTES;
    // Made after every file, so that no file is ever written through one.
    let mut links = Vec::new();
    walk(archive, &mut |path, kind, content| {
        entries += 1;
        if entries > MOST_ENTRIES {
            return Err(refused("too many files"));
        }
        if matches!(kind, Kind::Note) {
            return Ok(ControlFlow::Continue(()));
        }
        let name = inside(path)?;
        if name.as_os_str().is_empty() {
            return Ok(ControlFlow::Continue(()));
        }
        let at = into.join(&name);
        if let Some(folder) = at.parent() {
            make_folders(into, folder)?;
        }
        match kind {
            Kind::Folder => make_folders(into, &at)?,
            Kind::File { runs } => {
                let mut file = File::options().write(true).create_new(true).open(&at)?;
                let written = io::copy(&mut content.take(room + 1), &mut file)?;
                room = room
                    .checked_sub(written)
                    .ok_or_else(|| refused("too large"))?;
                files::set_mode(&at, if runs { PROGRAM_MODE } else { FILE_MODE })?;
            }
            Kind::Link(target) => links.push((name, target)),
            Kind::Note | Kind::Other => return Err(refused("what is not a file")),
        }
        Ok(ControlFlow::Continue(()))
    })?;
    for (name, target) in links {
        link(into, &name, &target)?;
    }
    Ok(())
}

fn refused(what: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("the archive has {what}"),
    )
}

/// The name of an entry as a path that stays below the folder.
fn inside(path: &Path) -> io::Result<PathBuf> {
    let mut name = PathBuf::new();
    for part in path.components() {
        match part {
            // A colon would name a hidden part of a file on Windows.
            Component::Normal(part) if !part.to_string_lossy().contains(':') => name.push(part),
            Component::CurDir => {}
            _ => return Err(refused("a name that leads elsewhere")),
        }
    }
    Ok(name)
}

fn make_folder(folder: &Path) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    files::set_mode(folder, FOLDER_MODE)
}

/// Makes each folder from `into` down to `folder`, none of which may be a link.
fn make_folders(into: &Path, folder: &Path) -> io::Result<()> {
    let below = folder.strip_prefix(into).map_err(io::Error::other)?;
    let mut at = into.to_owned();
    for part in below.components() {
        at.push(part);
        match fs::symlink_metadata(&at) {
            Ok(found) if found.is_dir() => {}
            Ok(_) => return Err(refused("a folder where something else is")),
            Err(error) if error.kind() == io::ErrorKind::NotFound => make_folder(&at)?,
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

/// A link is only made when what it names stays inside: `..` only at the start, and no more of
/// them than there are folders above it. Those resolve on real folders, and what follows them is
/// either real or a link that was made by the same rule.
fn link(into: &Path, name: &Path, target: &Path) -> io::Result<()> {
    let folder = name.parent().unwrap_or(Path::new(""));
    let mut above = folder.components().count();
    let mut went_down = false;
    for part in target.components() {
        match part {
            Component::ParentDir if !went_down && above > 0 => above -= 1,
            Component::Normal(_) => went_down = true,
            Component::CurDir => {}
            _ => return Err(refused("a link that leads elsewhere")),
        }
    }
    make_folders(into, &into.join(folder))?;
    files::symlink(target, &into.join(name))
}

#[cfg(test)]
mod tests;
