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

/// The libraries of the system the browser this program downloads is linked with.
const BROWSER_LIBRARIES: [&str; 22] = [
    "libglib-2.0.so.0",
    "libnss3.so",
    "libnssutil3.so",
    "libnspr4.so",
    "libdbus-1.so.3",
    "libatk-1.0.so.0",
    "libatk-bridge-2.0.so.0",
    "libatspi.so.0",
    "libcups.so.2",
    "libcairo.so.2",
    "libpango-1.0.so.0",
    "libX11.so.6",
    "libxcb.so.1",
    "libXcomposite.so.1",
    "libXdamage.so.1",
    "libXext.so.6",
    "libXfixes.so.3",
    "libXrandr.so.2",
    "libgbm.so.1",
    "libexpat.so.1",
    "libxkbcommon.so.0",
    "libasound.so.2",
];
/// Where Ubuntu is told which programs may make the sandbox of a browser.
const PROFILE: &str = "/etc/apparmor.d/anarchy-bot-browser";
/// Run as root, once the person typed their password in the window of the system. `$1` is the
/// folder of the browsers this program downloads.
const PREPARE: &str = r#"set -e
if command -v apt-get >/dev/null; then
    export DEBIAN_FRONTEND=noninteractive
    apt-get update -qq
    t64=
    ! apt-cache show libasound2t64 >/dev/null 2>&1 || t64=t64
    apt-get install -y -qq --no-install-recommends libglib2.0-0$t64 libnss3 libnspr4 libdbus-1-3 \
        libatk1.0-0$t64 libatk-bridge2.0-0$t64 libatspi2.0-0$t64 libcups2$t64 libcairo2 \
        libpango-1.0-0 libx11-6 libxcb1 libxcomposite1 libxdamage1 libxext6 libxfixes3 libxrandr2 \
        libgbm1 libexpat1 libxkbcommon0 libasound2$t64 fonts-liberation
fi
if [ -f /etc/apparmor.d/abi/4.0 ]; then
    printf 'abi <abi/4.0>,\ninclude <tunables/global>\nprofile anarchy-bot-browser "%s/*/brave" flags=(unconfined) {\n  userns,\n}\n' "$1" >/etc/apparmor.d/anarchy-bot-browser
    apparmor_parser -r /etc/apparmor.d/anarchy-bot-browser
fi
"#;

/// What the downloaded browser needs of this system and does not find: libraries by name, and
/// `sandbox` where the system lets no program it was not told of make one.
#[must_use]
pub fn browser_lacks(sandbox: bool) -> Vec<String> {
    if cfg!(target_os = "macos") {
        return Vec::new();
    }
    let ldconfig = ["/sbin/ldconfig", "/usr/sbin/ldconfig"]
        .into_iter()
        .find(|path| Path::new(path).is_file());
    // Where the system does not say, opening the browser once it is here does.
    let listed = ldconfig.and_then(|path| Command::new(path).arg("-p").output().ok());
    let mut lacks = listed.map_or_else(Vec::new, |listed| {
        absent(&String::from_utf8_lossy(&listed.stdout))
    });
    let restricted = "/proc/sys/kernel/apparmor_restrict_unprivileged_userns";
    if sandbox
        && std::fs::read_to_string(restricted).is_ok_and(|value| value.trim() == "1")
        && !Path::new(PROFILE).exists()
    {
        lacks.push("sandbox".to_owned());
    }
    lacks
}

/// The libraries `ldconfig -p` does not list.
fn absent(listed: &str) -> Vec<String> {
    let there: Vec<&str> = listed
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .collect();
    if there.is_empty() {
        return Vec::new();
    }
    BROWSER_LIBRARIES
        .iter()
        .filter(|library| !there.contains(library))
        .map(|library| (*library).to_owned())
        .collect()
}

/// Whether [`ask_as_root`] can ask the person in a window of the system.
#[must_use]
pub fn can_ask_as_root() -> bool {
    cfg!(target_os = "linux") && has_screen() && find(Path::new("pkexec")).is_some()
}

/// Puts on the system what the browser of `folder` lacks. The system asks the person for the
/// password in its own window.
///
/// # Errors
///
/// Fails when the person says no, or the system could not be changed.
pub fn prepare_browser(folder: &Path) -> io::Result<()> {
    // It goes between quotes into a file the system reads as root.
    let folder = folder
        .to_str()
        .filter(|folder| !folder.contains(['"', '\\', '\n']))
        .ok_or(io::ErrorKind::InvalidInput)?;
    ask_as_root(PREPARE, &[folder])
}

/// Runs `script` as the owner of the system, which asks the person for the password in its own
/// window and says in `PKEXEC_UID` who asked.
///
/// # Errors
///
/// Fails when the person says no, or the script does.
pub fn ask_as_root(script: &str, arguments: &[&str]) -> io::Result<()> {
    let done = Command::new("pkexec")
        .args(["/bin/sh", "-c", script, "sh"])
        .args(arguments)
        .stdin(Stdio::null())
        .status()?;
    match done.success() {
        true => Ok(()),
        false => Err(io::Error::other("the system was not changed")),
    }
}

/// The Chromium asked for, or the first of the machine.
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

/// Whether a window opened here reaches the eyes of someone.
#[must_use]
pub fn has_screen() -> bool {
    cfg!(target_os = "macos")
        || ["DISPLAY", "WAYLAND_DISPLAY"]
            .iter()
            .any(|name| env::var_os(name).is_some_and(|value| !value.is_empty()))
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

    #[test]
    fn only_what_the_system_does_not_list_is_lacking() {
        let mut listed = String::from("1234 libs found in cache\n");
        for library in BROWSER_LIBRARIES {
            if library != "libnss3.so" {
                listed.push_str(&format!("\t{library} (libc6,x86-64) => /lib/{library}\n"));
            }
        }
        assert_eq!(absent(&listed), ["libnss3.so"]);
        // A system that lists nothing says nothing.
        assert!(absent("").is_empty());
    }
}
