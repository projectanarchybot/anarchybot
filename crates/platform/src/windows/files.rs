//! Files only the server may read, and the other things systems disagree on about files.
//!
//! There are no modes here. What keeps other people out is the list of who may do what, which
//! files take from the folder they are in: the default data folder, in `%LOCALAPPDATA%`, is the
//! person's alone. For a folder of their choosing the list is read, and who else may look is told.

use std::{
    borrow::Cow,
    env,
    fs::{self, Metadata, OpenOptions},
    io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, SystemTime},
};

/// Times a folder is tried: the system holds one for a moment after the processes in it end.
const TRIES: u32 = 20;

/// Removes `folder/name` with all in it. The `find` of Unix is not used here.
///
/// # Errors
///
/// Fails when it is there and cannot be removed.
pub async fn erase(_find: &Path, folder: &Path, name: &str) -> io::Result<()> {
    let folder = folder.join(name);
    let mut left = TRIES;
    loop {
        match tokio::fs::remove_dir_all(&folder).await {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(_) if left > 0 => left -= 1,
            done => return done,
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// The real path, with every link and junction followed, in the form `C:\…` when that says the
/// same as the long one.
///
/// # Errors
///
/// Fails when the path leads to nothing.
pub fn canonicalize(path: &Path) -> io::Result<PathBuf> {
    dunce::canonicalize(path)
}

/// A path as it is typed and shown: the system takes either slash, and the screen knows one.
#[must_use]
pub fn slashed(path: &str) -> Cow<'_, str> {
    if path.contains('\\') {
        Cow::Owned(path.replace('\\', "/"))
    } else {
        Cow::Borrowed(path)
    }
}

#[must_use]
pub fn private_options() -> OpenOptions {
    OpenOptions::new()
}

/// # Errors
///
/// Fails when it cannot be made.
pub fn create_private_folder(folder: &Path) -> io::Result<()> {
    fs::create_dir_all(folder)
}

/// There is no mode to set: a file takes who may read it from its folder.
///
/// # Errors
///
/// Never fails.
pub fn set_mode(_path: &Path, _mode: u32) -> io::Result<()> {
    Ok(())
}

/// Makes what was written to a file last through a power failure.
///
/// # Errors
///
/// Fails when the file cannot be opened or flushed.
pub fn sync(file: &Path) -> io::Result<()> {
    // Flushing takes the right to write.
    OpenOptions::new().write(true).open(file)?.sync_all()
}

/// A folder cannot be flushed here; the file system keeps renames in its journal.
///
/// # Errors
///
/// Never fails.
pub fn sync_folder_of(_file: &Path) -> io::Result<()> {
    Ok(())
}

/// When a file last changed. The time of a change of name alone is not to be had here.
#[must_use]
pub fn changed_at(metadata: &Metadata) -> Option<SystemTime> {
    metadata.modified().ok().max(metadata.created().ok())
}

/// Takes a right that a person has only with developer mode on, or as administrator.
///
/// # Errors
///
/// Fails when the link cannot be made.
pub fn symlink(target: &Path, link: &Path) -> io::Result<()> {
    let from = link.parent().unwrap_or(link);
    if from.join(target).is_dir() {
        std::os::windows::fs::symlink_dir(target, link)
    } else {
        std::os::windows::fs::symlink_file(target, link)
    }
}

/// Has at `ours` the file at `theirs`, which holds a sign-in that is renewed now and then.
///
/// A second name for the same file needs no right, and Codex writes a renewed sign-in into the
/// file it has, so both names see it. It only works within one drive; a symbolic link is tried
/// otherwise. Should Codex ever write a new file over ours instead, that one stays while newer.
///
/// # Errors
///
/// Fails when neither link can be made.
pub fn share_account(theirs: &Path, ours: &Path) -> io::Result<()> {
    let written = |path: &Path| fs::metadata(path).and_then(|found| found.modified());
    let theirs_written = match written(theirs) {
        Ok(at) => at,
        // Signed out there, so here too.
        Err(error) if error.kind() == io::ErrorKind::NotFound => return remove(ours),
        Err(error) => return Err(error),
    };
    if written(ours).is_ok_and(|at| at > theirs_written) {
        return Ok(());
    }
    remove(ours)?;
    fs::hard_link(theirs, ours).or_else(|_| symlink(theirs, ours))
}

fn remove(file: &Path) -> io::Result<()> {
    match fs::remove_file(file) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Who besides the person and the system may read what is in a folder, when that is worth a
/// warning.
#[must_use]
pub fn others_who_read(folder: &Path) -> Option<String> {
    match access_list(folder) {
        Ok(list) => {
            let others = readers(&list);
            (!others.is_empty()).then(|| others.join(", "))
        }
        Err(_) => Some("whoever its permissions allow, which could not be read".to_owned()),
    }
}

/// The list of who may do what, as `icacls` saves it: in a form that is the same in every
/// language of the system.
fn access_list(folder: &Path) -> io::Result<String> {
    let system = env::var_os("SystemRoot").ok_or(io::ErrorKind::NotFound)?;
    let saved = env::temp_dir().join(format!("anarchy-acl-{}", std::process::id()));
    let done = Command::new(Path::new(&system).join(r"System32\icacls.exe"))
        .arg(folder)
        .arg("/save")
        .arg(&saved)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    let read = fs::read(&saved);
    remove(&saved)?;
    if !done.success() {
        return Err(io::Error::other("icacls failed"));
    }
    let units: Vec<u16> = read?
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect();
    Ok(String::from_utf16_lossy(&units))
}

/// The groups of many people that an access list lets read, from its descriptor:
/// `D:(A;OICI;FA;;;SY)(A;;0x1200a9;;;BU)`.
fn readers(list: &str) -> Vec<&'static str> {
    const MANY: [(&str, &str); 7] = [
        ("WD", "Everyone"),
        ("AU", "Authenticated Users"),
        ("BU", "Users"),
        ("IU", "Interactive Users"),
        ("AN", "Anonymous"),
        ("BG", "Guests"),
        ("DU", "Domain Users"),
    ];
    let mut found = Vec::new();
    for entry in list.split('(').skip(1) {
        let fields: Vec<_> = entry.split(')').next().unwrap_or("").split(';').collect();
        let [kind, _, rights, _, _, who] = fields.as_slice() else {
            continue;
        };
        // One only handed down to what is inside still lets that be read.
        let allows = *kind == "A" && reads(rights);
        let group = MANY.iter().find(|(short, _)| short == who);
        if let Some((_, name)) = group.filter(|_| allows)
            && !found.contains(name)
        {
            found.push(*name);
        }
    }
    found
}

/// Whether a set of rights includes reading a file or listing a folder.
fn reads(rights: &str) -> bool {
    if let Some(hex) = rights.strip_prefix("0x") {
        // Read data, generic read and generic all.
        return u32::from_str_radix(hex, 16).is_ok_and(|mask| mask & 0x9000_0001 != 0);
    }
    let codes = rights.as_bytes().chunks(2);
    codes
        .into_iter()
        .any(|code| matches!(code, b"GA" | b"GR" | b"FA" | b"FR" | b"CC"))
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result, ensure};

    use super::*;

    #[test]
    fn only_lists_that_let_many_read_are_told() {
        let alone = "data\r\nD:PAI(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;FA;;;S-1-5-21-1-2-3-4)";

        assert_eq!(readers(alone), Vec::<&str>::new());
        assert_eq!(
            readers("D:(A;;0x1200a9;;;BU)(A;;FR;;;WD)"),
            ["Users", "Everyone"]
        );
        assert_eq!(readers("D:(A;OICIIO;GR;;;AU)"), ["Authenticated Users"]);
        // Denied, or only to write.
        assert_eq!(
            readers("D:(D;;FA;;;WD)(A;;FW;;;BU)(A;;0x2;;;AU)"),
            Vec::<&str>::new()
        );
    }

    #[test]
    fn a_folder_opened_to_everyone_is_noticed() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let data = folder.path().join("data");
        fs::create_dir(&data)?;
        assert_eq!(others_who_read(&data), None, "a folder of the person's own");

        let granted = Command::new("icacls")
            .arg(&data)
            .args(["/grant", "*S-1-1-0:(OI)(CI)R"])
            .stdout(Stdio::null())
            .status()?;
        ensure!(granted.success());

        let told = others_who_read(&data).context("nothing told")?;
        assert!(told.contains("Everyone"), "{told}");
        Ok(())
    }

    #[test]
    fn a_sign_in_renewed_in_place_is_seen_by_both() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let (theirs, ours) = (folder.path().join("theirs"), folder.path().join("ours"));
        fs::write(&theirs, "first")?;

        share_account(&theirs, &ours)?;
        fs::write(&ours, "renewed")?;

        assert_eq!(fs::read_to_string(&theirs)?, "renewed");
        // Signing in again there makes another file, which takes the place of ours.
        fs::remove_file(&theirs)?;
        fs::write(&theirs, "again")?;
        share_account(&theirs, &ours)?;
        assert_eq!(fs::read_to_string(&ours)?, "again");
        // And signing out there signs out here.
        fs::remove_file(&theirs)?;
        share_account(&theirs, &ours)?;
        assert!(!ours.exists());
        Ok(())
    }
}
