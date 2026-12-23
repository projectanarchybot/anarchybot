//! Finding programs and folders.
//!
//! Tools installed with npm are `.cmd` files, which only `cmd.exe` can run, and it reads
//! arguments as commands. So what such a file would start is started instead, without it.

use std::{
    env,
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
    process::Command,
};

const PROGRAMS: [&str; 2] = ["exe", "cmd"];
const SCRIPTS: [&str; 3] = ["js", "cjs", "mjs"];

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

/// The Chromium asked for, or the first of the machine: nothing is ever downloaded.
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

/// Opens an address in the browser of the person. No shell reads it.
///
/// # Errors
///
/// Fails when it cannot be asked.
pub fn open_in_browser(address: &str) -> io::Result<()> {
    let system = env::var_os("SystemRoot").ok_or(io::ErrorKind::NotFound)?;
    Command::new(Path::new(&system).join(r"System32\rundll32.exe"))
        .args(["url.dll,FileProtocolHandler", address])
        .spawn()
        .map(drop)
}

/// Here the installer offers it, and Windows turns it on and off.
///
/// # Errors
///
/// Always.
pub fn autostart(
    _on: bool,
    _program: &Path,
    _start: &[OsString],
    _stop: &[OsString],
) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "on Windows, the installer offers to start with it",
    ))
}

/// The program of Tailscale: in `PATH`, or where its installer puts it.
#[must_use]
pub fn tailscale() -> Option<PathBuf> {
    find(Path::new("tailscale.exe")).or_else(|| {
        let program = Path::new(&env::var_os("ProgramFiles")?).join(r"Tailscale\tailscale.exe");
        program.is_file().then_some(program)
    })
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
