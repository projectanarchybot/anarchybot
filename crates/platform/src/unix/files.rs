//! Files only the server may read, and the other things systems disagree on about files.

use std::{
    borrow::Cow,
    fs::{self, DirBuilder, File, Metadata, OpenOptions, Permissions},
    io,
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    process::Stdio,
    time::{Duration, SystemTime},
};

use tokio::process::Command;

use crate::env::inherited;

/// Removes `folder/name` with all in it. It is done by `find`, which in a container runs as whom
/// the folder belongs to.
///
/// # Errors
///
/// Fails when `folder` is there and it cannot be removed.
pub async fn erase(find: &Path, folder: &Path, name: &str) -> io::Result<()> {
    let erased = Command::new(find)
        .arg(folder)
        .args(["-mindepth", "1", "-maxdepth", "1", "-name", name])
        .args(["-exec", "rm", "-rf", "{}", "+"])
        .env_clear()
        .envs(inherited())
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await?;
    // With no folder there is nothing to erase.
    if !erased.success() && tokio::fs::try_exists(folder).await? {
        return Err(io::Error::other("it could not be erased"));
    }
    Ok(())
}

/// The real path, with every link followed.
///
/// # Errors
///
/// Fails when the path leads to nothing.
pub fn canonicalize(path: &Path) -> io::Result<PathBuf> {
    fs::canonicalize(path)
}

/// A path as it is typed and shown.
#[must_use]
pub fn slashed(path: &str) -> Cow<'_, str> {
    Cow::Borrowed(path)
}

/// Opens so that a file made this way is only for whoever runs the server.
#[must_use]
pub fn private_options() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.mode(0o600);
    options
}

/// Makes a folder, and those above it that are missing, only for whoever runs the server.
///
/// # Errors
///
/// Fails when it cannot be made.
pub fn create_private_folder(folder: &Path) -> io::Result<()> {
    DirBuilder::new().recursive(true).mode(0o700).create(folder)
}

/// # Errors
///
/// Fails when the mode cannot be changed.
pub fn set_mode(path: &Path, mode: u32) -> io::Result<()> {
    fs::set_permissions(path, Permissions::from_mode(mode))
}

/// Makes what was written to a file last through a power failure.
///
/// # Errors
///
/// Fails when the file cannot be opened or flushed.
pub fn sync(file: &Path) -> io::Result<()> {
    File::open(file)?.sync_all()
}

/// Makes a rename last through a power failure.
///
/// # Errors
///
/// Fails when the folder cannot be opened or flushed.
pub fn sync_folder_of(file: &Path) -> io::Result<()> {
    file.parent().map_or(Ok(()), sync)
}

/// Holds a folder for one at a time, until what is returned is dropped: another waits.
///
/// # Errors
///
/// Fails when the folder cannot be opened or locked.
pub fn lock_folder(folder: &Path) -> io::Result<File> {
    let turn = File::open(folder)?;
    turn.lock()?;
    Ok(turn)
}

/// When a file or anything about it last changed. The change time also moves when a time of
/// modification is set back.
#[must_use]
pub fn changed_at(metadata: &Metadata) -> Option<SystemTime> {
    let seconds = u64::try_from(metadata.ctime()).ok()?;
    let nanos = u32::try_from(metadata.ctime_nsec()).ok()?;
    Some(SystemTime::UNIX_EPOCH + Duration::new(seconds, nanos))
}

/// # Errors
///
/// Fails when the link cannot be made.
pub fn symlink(target: &Path, link: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

/// A second name of the file that holds a sign-in shares it.
pub const SHARES_SIGN_INS: bool = true;

/// Has at `ours` the file at `theirs`, which holds a sign-in that is renewed now and then. A
/// newer one written over ours stays.
///
/// # Errors
///
/// Fails when the link cannot be made.
pub fn share_account(theirs: &Path, ours: &Path) -> io::Result<()> {
    match fs::symlink_metadata(ours) {
        Ok(found) if !found.is_symlink() => return Ok(()),
        Ok(_) => fs::remove_file(ours)?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    symlink(theirs, ours)
}

/// Who besides the person and the system may read what is in a folder, when that is worth a
/// warning. Here the folders of the server are made private, whatever is above them.
#[must_use]
pub fn others_who_read(_folder: &Path) -> Option<String> {
    None
}

/// What tells a file from every other, however it is reached.
pub type Identity = (u64, u64);

#[must_use]
pub fn identity(_path: &Path, metadata: &Metadata) -> Option<Identity> {
    Some((metadata.dev(), metadata.ino()))
}

/// Whether a file is one that may be run.
#[must_use]
pub fn runs(metadata: &Metadata) -> bool {
    metadata.permissions().mode() & 0o111 != 0
}
