//! The variables of the server that what it starts may see. Everything else, secrets included,
//! has to be passed on purpose.

use std::{ffi::OsString, path::PathBuf, sync::OnceLock};

pub use crate::system::env::{GIT, GIT_SETTINGS, moved_home, own_home};

/// Of those, the ones that hold nothing: where programs are and how the person writes.
const PLAIN: &[&str] = &["PATH", "LANG", "LC_ALL", "LC_CTYPE", "TZ"];

/// What means the same on every system.
const COMMON: &[&str] = &[
    "PATH",
    "LANG",
    "LC_ALL",
    "LC_CTYPE",
    "TZ",
    "CLAUDE_CONFIG_DIR",
    "CODEX_HOME",
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "NO_PROXY",
    "NODE_EXTRA_CA_CERTS",
    "SSL_CERT_DIR",
    "SSL_CERT_FILE",
];

/// A folder of programs of ours, looked in after every other.
static ALSO: OnceLock<PathBuf> = OnceLock::new();

/// What is started from here on looks for programs in `folder` too, after all the rest, so that
/// nothing put there takes the place of what the system has. Said once, as the server starts.
pub fn also_look_in(folder: PathBuf) {
    let _ = ALSO.set(folder);
}

/// What anything started on behalf of the person inherits from the server, and nothing else.
pub fn inherited() -> impl Iterator<Item = (&'static str, OsString)> {
    present(COMMON.iter().chain(crate::system::env::OWN))
}

/// What a program of the person that is none of ours gets: where it finds its things and speaks
/// its language, and nothing of what the server or its tools hold.
pub fn of_a_program() -> impl Iterator<Item = (&'static str, OsString)> {
    present(PLAIN.iter().chain(crate::system::env::OWN))
        .filter(|(name, _)| !name.starts_with("CLAUDE"))
}

/// Those of `names` that are set, with their values.
pub fn present<'a>(
    names: impl IntoIterator<Item = &'a &'static str>,
) -> impl Iterator<Item = (&'static str, OsString)> {
    names.into_iter().filter_map(|name| {
        let value = std::env::var_os(name)?;
        Some((*name, with_also(name, value, ALSO.get())))
    })
}

fn with_also(name: &str, value: OsString, also: Option<&PathBuf>) -> OsString {
    let Some(also) = also.filter(|_| name == "PATH") else {
        return value;
    };
    let folders = std::env::split_paths(&value).chain([also.clone()]);
    std::env::join_paths(folders).unwrap_or(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_of_ours_is_looked_in_after_all_the_others_and_only_for_programs() {
        let also = PathBuf::from("ours");
        let path = with_also("PATH", OsString::from("first"), Some(&also));
        let folders: Vec<_> = std::env::split_paths(&path).collect();
        assert_eq!(folders, [PathBuf::from("first"), also.clone()]);
        assert_eq!(
            with_also("HOME", "h".into(), Some(&also)),
            OsString::from("h")
        );
    }
}
