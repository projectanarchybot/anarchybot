//! Finding programs and folders.
//!
//! Tools installed with npm are `.cmd` files, which only `cmd.exe` can run, and it reads
//! arguments as commands. So what such a file would start is started instead, without it.

use std::{
    env,
    ffi::{OsStr, OsString},
    fs, io, iter,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Output},
};

const PROGRAMS: [&str; 2] = ["exe", "cmd"];
const SCRIPTS: [&str; 3] = ["js", "cjs", "mjs"];

/// Where Windows keeps what starts when the person signs in, and which of those they turned off
/// in its settings. The installer writes the same value.
const RUN: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str =
    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const VALUE: &str = "anarchy-bot";
/// The longest line Windows runs from there.
const LONGEST_RUN: usize = 260;
/// Keeps a console from flashing on the screen.
const NO_WINDOW: u32 = 0x0800_0000;

/// What to run for a program given by name or path, with the arguments that go before the others.
///
/// # Errors
///
/// Fails when there is no such program, or it could only be run by `cmd.exe`.
pub fn resolve(program: &Path) -> io::Result<(PathBuf, Vec<OsString>)> {
    let found = find(program).ok_or(io::ErrorKind::NotFound)?;
    if has_extension(&found, &["exe", "com"]) {
        return Ok((found, Vec::new()));
    }
    let text = fs::read_to_string(&found)?;
    behind(&found, &text).ok_or_else(|| {
        io::Error::other("only cmd.exe could run this file: give the program it starts")
    })
}

/// What a `.cmd` made by npm starts: `"%_prog%" "%dp0%\…\tool.js" %*`, or a program of its own
/// in place of both.
fn behind(shim: &Path, text: &str) -> Option<(PathBuf, Vec<OsString>)> {
    let folder = shim.parent()?;
    let line = text
        .lines()
        .rev()
        .find(|line| line.trim_end().ends_with("%*"))?;
    let (before, rest) = ["\"%dp0%\\", "\"%~dp0\\"]
        .iter()
        .find_map(|start| line.rsplit_once(start))?;
    let target = folder.join(rest.split_once('"')?.0);
    if !target.is_file() {
        return None;
    }
    if has_extension(&target, &["exe"]) {
        return Some((target, Vec::new()));
    }
    if !has_extension(&target, &SCRIPTS) {
        return None;
    }
    // Options of Node, when the script asks for some.
    let options = before
        .rsplit_once("\"%_prog%\"")
        .map_or("", |(_, options)| options);
    let mut args: Vec<OsString> = options.split_whitespace().map(OsString::from).collect();
    args.push(target.into());
    let beside = folder.join("node.exe");
    let node = beside
        .is_file()
        .then_some(beside)
        .or_else(|| find(Path::new("node.exe")))?;
    Some((node, args))
}

/// Where the program named would be found in `PATH`, or the path itself, with the extension it
/// may be run by.
#[must_use]
pub fn find(program: &Path) -> Option<PathBuf> {
    if program.components().count() > 1 {
        return runnable(program);
    }
    // A folder written relative to where one is would not be the same for every agent.
    env::split_paths(&env::var_os("PATH")?)
        .filter(|folder| folder.is_absolute())
        .find_map(|folder| runnable(&folder.join(program)))
}

fn runnable(path: &Path) -> Option<PathBuf> {
    if has_extension(path, &["exe", "com", "cmd", "bat"]) && path.is_file() {
        return Some(path.to_owned());
    }
    PROGRAMS.iter().find_map(|extension| {
        let mut name = path.as_os_str().to_owned();
        name.push(".");
        name.push(extension);
        Some(PathBuf::from(name)).filter(|path| path.is_file())
    })
}

fn has_extension(path: &Path, any: &[&str]) -> bool {
    path.extension()
        .is_some_and(|extension| any.iter().any(|one| extension.eq_ignore_ascii_case(one)))
}

/// Where the Chromiums of Windows install themselves, in the order they are preferred.
const BROWSERS: [(&str, &str); 6] = [
    ("ProgramFiles", r"Google\Chrome\Application\chrome.exe"),
    ("ProgramFiles(x86)", r"Google\Chrome\Application\chrome.exe"),
    ("LOCALAPPDATA", r"Google\Chrome\Application\chrome.exe"),
    (
        "ProgramFiles(x86)",
        r"Microsoft\Edge\Application\msedge.exe",
    ),
    ("ProgramFiles", r"Microsoft\Edge\Application\msedge.exe"),
    ("LOCALAPPDATA", r"Chromium\Application\chrome.exe"),
];

/// Windows has what the browser this program downloads needs.
#[must_use]
pub fn browser_lacks(_sandbox: bool) -> Vec<String> {
    Vec::new()
}

#[must_use]
pub fn can_prepare_browser() -> bool {
    false
}

/// # Errors
///
/// There is never anything to prepare here.
pub fn prepare_browser(_folder: &Path) -> io::Result<()> {
    Ok(())
}

/// The Chromium asked for, or the first of the machine.
#[must_use]
pub fn browser(asked: Option<&Path>) -> Option<PathBuf> {
    if let Some(asked) = asked {
        return find(asked);
    }
    BROWSERS.iter().find_map(|(folder, program)| {
        let program = Path::new(&env::var_os(folder)?).join(program);
        Some(program).filter(|program| program.is_file())
    })
}

/// Whether a window opened here reaches the eyes of someone: the program runs as the person.
#[must_use]
pub fn has_screen() -> bool {
    true
}

/// Opens an address in the browser of the person. No shell reads it.
///
/// # Errors
///
/// Fails when it cannot be asked.
pub fn open_in_browser(address: &str) -> io::Result<()> {
    Command::new(of_system("rundll32.exe")?)
        .args(["url.dll,FileProtocolHandler", address])
        .spawn()
        .map(drop)
}

/// Runs `program` with `start` when the person signs in, or no longer does. The program with no
/// window beside it is run, when there is one. Nothing runs `stop`: Windows ends it itself. Nothing
/// runs `icon` either: `start` shows it, with the screen already there.
///
/// # Errors
///
/// Fails when the registry cannot be written, or the line is longer than Windows runs.
pub fn autostart(
    on: bool,
    program: &Path,
    start: &[OsString],
    _stop: &[OsString],
    _icon: &[OsString],
) -> io::Result<()> {
    if !on {
        if query(RUN)?.status.success() {
            registry(&["delete", RUN, "/v", VALUE, "/f"])?;
        }
        return Ok(());
    }
    let windowless = program.with_file_name("anarchy-botw.exe");
    let program = if windowless.is_file() {
        &windowless
    } else {
        program
    };
    let line = run_line(program, start);
    if line.encode_utf16().count() > LONGEST_RUN {
        return Err(io::Error::other(
            "too many options to start with Windows: write them in options.txt",
        ));
    }
    registry(&["add", RUN, "/v", VALUE, "/t", "REG_SZ", "/d", &line, "/f"])?;
    // Turned off in the settings of Windows before, it would stay off.
    if query(APPROVED)?.status.success() {
        registry(&["delete", APPROVED, "/v", VALUE, "/f"])?;
    }
    Ok(())
}

/// Whether it starts when the person signs in.
///
/// # Errors
///
/// Fails when the registry cannot be asked.
pub fn starts_with_computer() -> io::Result<bool> {
    if !query(RUN)?.status.success() {
        return Ok(false);
    }
    let approved = query(APPROVED)?;
    let said = String::from_utf8_lossy(&approved.stdout);
    Ok(!approved.status.success() || !turned_off(&said))
}

/// Windows marks one turned off in its settings with an odd first byte.
fn turned_off(said: &str) -> bool {
    let bytes = said
        .lines()
        .find_map(|line| line.split_once("REG_BINARY"))
        .map(|(_, bytes)| bytes.trim());
    let first = bytes.and_then(|bytes| bytes.get(..2));
    first
        .and_then(|first| u8::from_str_radix(first, 16).ok())
        .is_some_and(|first| first % 2 == 1)
}

fn query(key: &str) -> io::Result<Output> {
    Command::new(of_system("reg.exe")?)
        .args(["query", key, "/v", VALUE])
        .creation_flags(NO_WINDOW)
        .output()
}

fn registry(args: &[&str]) -> io::Result<()> {
    let done = Command::new(of_system("reg.exe")?)
        .args(args)
        .creation_flags(NO_WINDOW)
        .output()?;
    if done.status.success() {
        Ok(())
    } else {
        let said = String::from_utf8_lossy(&done.stderr);
        Err(io::Error::other(format!("reg.exe: {}", said.trim())))
    }
}

fn of_system(program: &str) -> io::Result<PathBuf> {
    let system = env::var_os("SystemRoot").ok_or(io::ErrorKind::NotFound)?;
    Ok(Path::new(&system).join("System32").join(program))
}

/// The line Windows runs: the program, always quoted, and its words.
fn run_line(program: &Path, words: &[OsString]) -> String {
    let mut line = format!("\"{}\"", program.display());
    for word in words {
        line.push(' ');
        line.push_str(&argument(word));
    }
    line
}

/// As a Windows program reads its command line back.
fn argument(word: &OsStr) -> String {
    let word = word.to_string_lossy();
    if !word.is_empty() && !word.contains([' ', '\t', '"']) {
        return word.into_owned();
    }
    let mut quoted = String::from('"');
    let mut slashes = 0;
    for c in word.chars() {
        // Backslashes mean themselves, except before a quote, where each takes another.
        if c == '"' {
            quoted.extend(iter::repeat_n('\\', slashes + 1));
        }
        slashes = if c == '\\' { slashes + 1 } else { 0 };
        quoted.push(c);
    }
    quoted.extend(iter::repeat_n('\\', slashes));
    quoted.push('"');
    quoted
}

/// PowerShell, the newer one when installed.
#[must_use]
pub fn default_shell() -> PathBuf {
    let built_in = env::var_os("SystemRoot")
        .map(|root| Path::new(&root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe"))
        .filter(|path| path.is_file());
    find(Path::new("pwsh.exe"))
        .or(built_in)
        .or_else(|| env::var_os("COMSPEC").map(PathBuf::from))
        .unwrap_or_else(|| "cmd.exe".into())
}

#[must_use]
pub fn home_folder() -> Option<PathBuf> {
    env::var_os("USERPROFILE").map(PathBuf::from)
}

/// Where the server keeps its things when not told: a folder only the person may read.
#[must_use]
pub fn default_data() -> Option<PathBuf> {
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .map(|base| base.join("anarchy-bot"))
}

/// A line for the person to type in PowerShell: variables set for what comes next, a program
/// and its words.
#[must_use]
pub fn command_line(variables: &[(&str, &str)], program: &str, words: &[&str]) -> String {
    let plain = |word: &str| {
        let plain = |c: char| c.is_ascii_alphanumeric() || r"\/._-:".contains(c);
        !word.is_empty() && word.chars().all(plain)
    };
    let mut line: String = variables
        .iter()
        .map(|(name, value)| format!("$env:{name}={}; ", quoted(value)))
        .collect();
    if plain(program) {
        line.push_str(program);
    } else {
        line.extend(["& ", &quoted(program)]);
    }
    for word in words {
        line.push(' ');
        if plain(word) {
            line.push_str(word);
        } else {
            line.push_str(&quoted(word));
        }
    }
    line
}

/// As PowerShell reads it back.
fn quoted(word: &str) -> String {
    format!("'{}'", word.replace('\'', "''"))
}

/// The language of the system: what the person chose for dates and names.
#[must_use]
pub fn language() -> Option<String> {
    let said = of_system("reg.exe").ok().and_then(|reg| {
        let asked = Command::new(reg)
            .args([
                "query",
                r"HKCU\Control Panel\International",
                "/v",
                "LocaleName",
            ])
            .creation_flags(NO_WINDOW)
            .output();
        asked.ok()
    })?;
    let said = String::from_utf8_lossy(&said.stdout);
    let found = said.lines().find_map(|line| line.split_once("REG_SZ"));
    found.map(|(_, name)| name.trim().to_owned())
}

/// Gives the terminal to `program`, and ends as it ends. It may set this program aside while it
/// runs, which Windows lets it do.
///
/// # Errors
///
/// Fails when it cannot be run. It does not come back otherwise.
pub fn hand_terminal_to(program: &Path, args: &[OsString]) -> io::Result<()> {
    let ended = Command::new(program).args(args).status()?;
    std::process::exit(ended.code().unwrap_or(1));
}

/// Windows looks for some libraries in the folder a program is in, which must not be one an
/// agent writes to. The program moves to its own folder; paths given to it were made whole.
pub fn leave_start_folder() {
    if let Some(folder) = env::current_exe().ok().as_deref().and_then(Path::parent) {
        // Staying where it was is what happens without this.
        let _ = env::set_current_dir(folder);
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;

    #[test]
    fn the_line_that_starts_it_is_read_back_word_by_word() {
        let words = [
            "start".into(),
            "--data".into(),
            r"C:\My things\".into(),
            r#"a "quoted" \word"#.into(),
        ];

        let line = run_line(Path::new(r"C:\Program Files\anarchy-botw.exe"), &words);

        assert_eq!(
            line,
            r#""C:\Program Files\anarchy-botw.exe" start --data "C:\My things\\" "a \"quoted\" \word""#
        );
    }

    #[test]
    fn what_windows_turned_off_is_told_apart() {
        assert!(turned_off("    anarchy-bot    REG_BINARY    0300000000AB"));
        assert!(!turned_off("    anarchy-bot    REG_BINARY    020000000000"));
    }

    /// As npm 11 writes it.
    fn shim(target: &str) -> String {
        format!(
            "@ECHO off\r\nGOTO start\r\n:find_dp0\r\nSET dp0=%~dp0\r\nEXIT /b\r\n:start\r\n\
             SETLOCAL\r\nCALL :find_dp0\r\n\r\nIF EXIST \"%dp0%\\node.exe\" (\r\n  \
             SET \"_prog=%dp0%\\node.exe\"\r\n) ELSE (\r\n  SET \"_prog=node\"\r\n)\r\n\r\n\
             endLocal & goto #_undefined_# 2>NUL || title %COMSPEC% & {target} %*\r\n"
        )
    }

    #[test]
    fn what_npm_installs_runs_without_cmd() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let at = |name: &str| folder.path().join(name);
        fs::create_dir(at("node_modules"))?;
        for file in [
            "node.exe",
            r"node_modules\tool.js",
            r"node_modules\native.exe",
        ] {
            fs::write(at(file), "")?;
        }
        fs::write(
            at("script.cmd"),
            shim("\"%_prog%\"  \"%dp0%\\node_modules\\tool.js\""),
        )?;
        fs::write(
            at("native.cmd"),
            shim("\"%dp0%\\node_modules\\native.exe\""),
        )?;
        fs::write(at("other.cmd"), "@echo off\r\ncall something %*\r\n")?;

        let (node, args) = resolve(&at("script"))?;
        assert_eq!(node, at("node.exe"));
        assert_eq!(
            args.first().context("no script")?,
            at(r"node_modules\tool.js").as_os_str()
        );
        assert_eq!(
            resolve(&at("native.cmd"))?,
            (at(r"node_modules\native.exe"), Vec::new())
        );
        assert!(resolve(&at("other")).is_err());
        assert!(resolve(&at("missing")).is_err());
        Ok(())
    }

    #[test]
    fn a_line_to_type_keeps_every_character() {
        let line = command_line(
            &[("CODEX_HOME", r"C:\Ana's")],
            r"C:\Program Files\c.exe",
            &["login"],
        );

        assert_eq!(
            line,
            r"$env:CODEX_HOME='C:\Ana''s'; & 'C:\Program Files\c.exe' login"
        );
        assert_eq!(
            command_line(&[], "claude", &["auth", "login"]),
            "claude auth login"
        );
    }
}
