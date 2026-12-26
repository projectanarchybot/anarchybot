//! The attached files on disk: one folder per conversation, under one root. The database says
//! which there are.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use anarchy_platform::files;

/// Agents may run as another user than the server, as in Docker: what keeps others away from
/// the files is the folder they are in, so their own mode does not deny anyone, whatever the
/// `umask`.
///
/// # Errors
///
/// Fails when the mode cannot be changed.
pub fn open_to_agents(path: &Path, mode: u32) -> io::Result<()> {
    files::set_mode(path, mode)
}

/// Makes the folder of a conversation, and those above it that are missing.
///
/// # Errors
///
/// Fails when it cannot be made.
pub fn make_folder(folder: &Path) -> io::Result<()> {
    if folder.is_dir() {
        return Ok(());
    }
    fs::create_dir_all(folder)?;
    open_to_agents(folder, 0o755)
}

/// Where, beside the folders of the conversations, the files that are in the bin wait, as
/// `.bin/conversation/file`. No conversation has a dot in its id.
pub const BIN_FILES: &str = ".bin";

/// The files of each conversation under `root`, those in the bin included, as
/// `conversation/file`. Where uploads arrive is left out. A root that does not exist has none.
///
/// # Errors
///
/// Fails when the folders cannot be read.
pub fn files_in(root: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = of_conversations(root)?;
    let binned = of_conversations(&root.join(BIN_FILES))?;
    files.extend(
        binned
            .into_iter()
            .map(|file| Path::new(BIN_FILES).join(file)),
    );
    Ok(files)
}

fn of_conversations(root: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for conversation in entries(root)? {
        let name = conversation.file_name();
        if name.to_string_lossy().starts_with('.') || !conversation.file_type()?.is_dir() {
            continue;
        }
        for file in entries(&conversation.path())? {
            files.push(Path::new(&name).join(file.file_name()));
        }
    }
    Ok(files)
}

/// What a folder has. One that does not exist has nothing.
///
/// # Errors
///
/// Fails when the folder cannot be read.
pub fn entries(folder: &Path) -> io::Result<Vec<fs::DirEntry>> {
    match fs::read_dir(folder) {
        Ok(entries) => entries.collect(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

/// The same content at `to`, without copying it when the file system can share it.
pub(crate) fn link_or_copy(from: &Path, to: &Path) -> io::Result<()> {
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder)?;
    }
    match fs::hard_link(from, to) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Err(error),
        Err(_) => fs::copy(from, to).map(drop),
    }
}
