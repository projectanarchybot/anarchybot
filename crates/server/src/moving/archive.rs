//! The one file of a move, written as it is read: a `.tar.gz` with the database, the attached
//! files beside it and the projects, in the shape a backup has.

use std::{
    fs::File,
    io::{self, Read, Write},
    path::Path,
};

use flate2::{Compression, write::GzEncoder};
use tar::{Builder, EntryType, Header};

use super::{
    Ready,
    place::{Carried, Top},
    walk::{Found, Kind, Left, Own, walk},
};

/// What the program on the new machine runs as may write them, and nothing else is asked.
const FOLDER_MODE: u32 = 0o755;
const RUNS_MODE: u32 = 0o755;
const FILE_MODE: u32 = 0o644;

/// Writes the whole archive into `into`, which is slow to take it: nothing is held but what is on
/// its way.
pub(super) fn write(ready: &Ready, into: impl Write, own: Own<'_>) -> io::Result<()> {
    let mut tar = Builder::new(GzEncoder::new(into, Compression::fast()));
    let stem = format!("anarchy-{}", ready.stamp);
    add_file(
        &mut tar,
        Path::new(&format!("{stem}.db")),
        &ready.database.0,
        0,
    )?;
    let attached = format!("{stem}.files");
    for file in &ready.attachments {
        let name = Path::new(&attached).join(file);
        match add_file(&mut tar, &name, &ready.files.join(file), 0) {
            // Removed meanwhile.
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            done => done?,
        }
    }
    let projects = Path::new("projects");
    add_folder(&mut tar, projects, 0)?;
    let mut left = Left::default();
    for top in &ready.places.tops {
        add_top(
            &mut tar,
            &projects.join(&top.name),
            top,
            ready,
            own,
            &mut left,
        )?;
    }
    tar.into_inner()?.finish()?.flush()
}

fn add_top(
    tar: &mut Builder<impl Write>,
    name: &Path,
    top: &Top,
    ready: &Ready,
    own: Own<'_>,
    left: &mut Left,
) -> io::Result<()> {
    // The folder of the projects is there already.
    if !top.name.is_empty() {
        add_folder(tar, name, 0)?;
    }
    if top.carried != Carried::Whole {
        return Ok(());
    }
    let mut add = |found: Found<'_>| {
        let name = name.join(found.below);
        match found.kind {
            Kind::Folder => add_folder(tar, &name, found.changed),
            Kind::Link(target) => {
                let mut header = header(EntryType::Symlink, 0o777, found.changed);
                tar.append_link(&mut header, name, target)
            }
            Kind::File { path, bytes, runs } => {
                let mode = if runs { RUNS_MODE } else { FILE_MODE };
                add_open(tar, &name, File::open(path)?, bytes, mode, found.changed)
            }
        }
    };
    walk(&top.path, &ready.kept, own, left, &mut add)
}

fn header(kind: EntryType, mode: u32, changed: i64) -> Header {
    let mut header = Header::new_gnu();
    header.set_entry_type(kind);
    header.set_mode(mode);
    header.set_mtime(u64::try_from(changed).unwrap_or(0));
    header.set_uid(0);
    header.set_gid(0);
    header.set_size(0);
    header
}

fn add_folder(tar: &mut Builder<impl Write>, name: &Path, changed: i64) -> io::Result<()> {
    let mut header = header(EntryType::Directory, FOLDER_MODE, changed);
    tar.append_data(&mut header, name, io::empty())
}

fn add_file(
    tar: &mut Builder<impl Write>,
    name: &Path,
    path: &Path,
    changed: i64,
) -> io::Result<()> {
    let file = File::open(path)?;
    let bytes = file.metadata()?.len();
    add_open(tar, name, file, bytes, FILE_MODE, changed)
}

/// Exactly `bytes` of it, whatever happens to the file while it is read: what it lost is zeros,
/// and what it grew by is left.
fn add_open(
    tar: &mut Builder<impl Write>,
    name: &Path,
    file: File,
    bytes: u64,
    mode: u32,
    changed: i64,
) -> io::Result<()> {
    let mut header = header(EntryType::Regular, mode, changed);
    header.set_size(bytes);
    tar.append_data(&mut header, name, file.chain(io::repeat(0)).take(bytes))
}
