//! Finding programs and folders.

use std::{
    env,
    ffi::OsString,
    io,
    path::{Path, PathBuf},
};

/// What to run for a program given by name or path, with the arguments that go before the others.
///
/// # Errors
///
/// Here the system finds it by itself, and this never fails.
pub fn resolve(program: &Path) -> io::Result<(PathBuf, Vec<OsString>)> {
    Ok((program.to_owned(), Vec::new()))
}

/// Where the program named would be found in `PATH`, or the path itself.
#[must_use]
pub fn find(program: &Path) -> Option<PathBuf> {
    if program.components().count() > 1 {
        return Some(program.to_owned());
    }
    env::split_paths(&env::var_os("PATH")?)
        .map(|folder| folder.join(program))
        .find(|path| path.is_file())
}

#[must_use]
pub fn default_shell() -> PathBuf {
    env::var_os("SHELL").map_or_else(|| "/bin/sh".into(), PathBuf::from)
}

#[must_use]
pub fn home_folder() -> Option<PathBuf> {
    env::var_os("HOME").map(PathBuf::from)
}

/// Where the server keeps its things when not told.
#[must_use]
pub fn default_data() -> Option<PathBuf> {
    let folder = |found: Option<PathBuf>| found.filter(|path| path.is_absolute());
    folder(env::var_os("XDG_DATA_HOME").map(PathBuf::from))
        .or_else(|| folder(home_folder()).map(|home| home.join(".local/share")))
        .map(|base| base.join("anarchy-bot"))
}

/// A line for the person to type in their shell: a variable set for one program, and its words.
#[must_use]
pub fn command_line(variable: Option<(&str, &str)>, program: &str, words: &str) -> String {
    let program = quoted(program);
    match variable {
        Some((name, value)) => format!("{name}={} {program} {words}", quoted(value)),
        None => format!("{program} {words}"),
    }
}

/// As a shell reads it back.
fn quoted(word: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "/._-".contains(c);
    if !word.is_empty() && word.chars().all(plain) {
        return word.to_owned();
    }
    format!("'{}'", word.replace('\'', r"'\''"))
}

/// Libraries are looked for in no folder an agent can write to, so there is nothing to do here.
pub fn leave_start_folder() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_quoted_for_the_shell() {
        assert_eq!(quoted("/data/accounts/a-1"), "/data/accounts/a-1");
        assert_eq!(quoted("/my data/it's"), r"'/my data/it'\''s'");
    }
}
