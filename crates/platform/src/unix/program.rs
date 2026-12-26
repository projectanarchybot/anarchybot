//! Finding programs and folders.

use std::{
    env,
    ffi::OsString,
    io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

pub use super::autostart::{autostart, starts_with_computer};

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

/// In the order they are preferred. A packaged Chromium may be kept from the folder of its
/// profile, so the others come first.
const BROWSERS: [&str; 6] = [
    "google-chrome",
    "google-chrome-stable",
    "microsoft-edge",
    "microsoft-edge-stable",
    "chromium",
    "chromium-browser",
];

#[cfg(target_os = "macos")]
const APPLICATIONS: [&str; 3] = [
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
    "/Applications/Chromium.app/Contents/MacOS/Chromium",
];
#[cfg(not(target_os = "macos"))]
const APPLICATIONS: [&str; 0] = [];

/// The Chromium asked for, or the first of the machine: nothing is ever downloaded.
#[must_use]
pub fn browser(asked: Option<&Path>) -> Option<PathBuf> {
    let there = |program: PathBuf| Some(program).filter(|program| program.is_file());
    match asked {
        Some(asked) => find(asked).and_then(there),
        None => BROWSERS
            .iter()
            .find_map(|name| find(Path::new(name)))
            .or_else(|| APPLICATIONS.iter().map(PathBuf::from).find_map(there)),
    }
}

/// Opens an address or a file as a click on it would.
///
/// # Errors
///
/// Fails when the system cannot open it.
pub fn open_in_browser(what: &str) -> io::Result<()> {
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let opened = Command::new(opener)
        .arg(what)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .status()?;
    if opened.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("{opener} could not open it")))
    }
}

/// The program of Tailscale: in `PATH`, or inside its app.
#[must_use]
pub fn tailscale() -> Option<PathBuf> {
    let app = cfg!(target_os = "macos")
        .then(|| PathBuf::from("/Applications/Tailscale.app/Contents/MacOS/Tailscale"));
    find(Path::new("tailscale")).or_else(|| app.filter(|program| program.is_file()))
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

/// A line for the person to type in their shell: variables set for one program, and its words.
#[must_use]
pub fn command_line(variables: &[(&str, &str)], program: &str, words: &[&str]) -> String {
    let set = variables
        .iter()
        .map(|(name, value)| format!("{name}={}", quoted(value)));
    let said = [program].into_iter().chain(words.iter().copied());
    set.chain(said.map(quoted)).collect::<Vec<_>>().join(" ")
}

/// As a shell reads it back.
fn quoted(word: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "/._-".contains(c);
    if !word.is_empty() && word.chars().all(plain) {
        return word.to_owned();
    }
    format!("'{}'", word.replace('\'', r"'\''"))
}

/// The language of the system, as the person's shell says it.
#[must_use]
pub fn language() -> Option<String> {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|name| env::var(name).ok().filter(|value| !value.is_empty()))
}

/// Gives the terminal to `program`, which takes the place of this one.
///
/// # Errors
///
/// Fails when it cannot be run. It does not come back otherwise.
pub fn hand_terminal_to(program: &Path, args: &[OsString]) -> io::Result<()> {
    super::process::restart(program, args)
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
