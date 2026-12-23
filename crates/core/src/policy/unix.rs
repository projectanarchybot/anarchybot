//! How paths and shell lines are read on Unix.

use std::{
    borrow::Cow,
    fs,
    io::ErrorKind,
    path::{Component, Path, PathBuf},
};

/// Links followed before a path is taken as one that cannot be known.
const MOST_LINKS: u32 = 40;

/// What a command line may hold, beside letters and digits, and still mean only what it says.
pub(super) const PLAIN: &str = " ._/@:=,+-";

/// Whether a pattern names a place by a way only this system has.
pub(super) fn names_another_place(_pattern: &str) -> bool {
    false
}

/// Every path that begins at a root says where it is.
pub(super) fn on_drive<'a>(_from: &Path, path: &'a str) -> Cow<'a, str> {
    path.into()
}

/// Where `full`, the folder and the `_asked` path together, really leads.
pub(super) fn real(full: &Path, _asked: &str) -> Option<PathBuf> {
    let mut real = PathBuf::new();
    let mut links = 0;
    follow(&mut real, full, &mut links)?;
    Some(real)
}

fn follow(real: &mut PathBuf, path: &Path, links: &mut u32) -> Option<()> {
    for part in path.components() {
        match part {
            Component::RootDir => *real = PathBuf::from("/"),
            Component::CurDir => {}
            // Right after following links, so it leaves where they led.
            Component::ParentDir => {
                real.pop();
            }
            Component::Normal(name) => {
                real.push(name);
                match fs::symlink_metadata(&*real) {
                    Ok(found) if found.is_symlink() => {
                        *links += 1;
                        if *links > MOST_LINKS {
                            return None;
                        }
                        let target = fs::read_link(&*real).ok()?;
                        real.pop();
                        follow(real, &target, links)?;
                    }
                    Ok(_) => {}
                    Err(error)
                        if matches!(
                            error.kind(),
                            ErrorKind::NotFound | ErrorKind::NotADirectory
                        ) => {}
                    Err(_) => return None,
                }
            }
            Component::Prefix(_) => return None,
        }
    }
    Some(())
}
