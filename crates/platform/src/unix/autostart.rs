//! Starting with the computer, for the person alone and with no administrator: a unit of systemd
//! of theirs, or on macOS a `LaunchAgent`. Both run `start` when they sign in, with the `PATH`
//! and in the folder of whoever asked, so that the tools are found as they are in a terminal.
//! On Linux the icon by the clock is also started by the desktop itself, which knows the screen.

use std::{
    env,
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
    process::Command,
};

const UNIT: &str = "anarchy-bot.service";
const AGENT: &str = "com.anarchy-bot";

/// What is run, where and with which `PATH`.
struct Run<'a> {
    program: &'a Path,
    start: &'a [OsString],
    stop: &'a [OsString],
    folder: PathBuf,
    path: String,
}

impl Run<'_> {
    fn words<'a>(&'a self, args: &'a [OsString]) -> impl Iterator<Item = String> + 'a {
        std::iter::once(self.program.as_os_str())
            .chain(args.iter().map(OsString::as_os_str))
            .map(|word| word.to_string_lossy().into_owned())
    }
}

/// Runs `program` with `start` when the person signs in, and with `stop` when asked to end; or
/// no longer does. `icon` is what the desktop runs once the screen is there.
///
/// # Errors
///
/// Fails when the file cannot be written, or systemd refuses it.
pub fn autostart(
    on: bool,
    program: &Path,
    start: &[OsString],
    stop: &[OsString],
    icon: &[OsString],
) -> io::Result<()> {
    let run = Run {
        program,
        start,
        stop,
        folder: env::current_dir()?,
        path: env::var("PATH").unwrap_or_default(),
    };
    let file = file()?;
    if cfg!(target_os = "macos") {
        return set(on, &file, || agent(&run));
    }
    set(on, &config()?.join("autostart/anarchy-bot.desktop"), || {
        entry(&run, icon)
    })?;
    if on {
        set(on, &file, || unit(&run))?;
        systemd(&["daemon-reload"])?;
        systemd(&["enable", UNIT])
    } else if file.exists() {
        systemd(&["disable", UNIT])?;
        set(on, &file, || unit(&run))?;
        systemd(&["daemon-reload"])
    } else {
        Ok(())
    }
}

/// Whether it starts when the person signs in.
///
/// # Errors
///
/// Fails when the system does not say.
pub fn starts_with_computer() -> io::Result<bool> {
    let written = file()?.try_exists()?;
    if !written || cfg!(target_os = "macos") {
        return Ok(written);
    }
    let asked = Command::new("systemctl")
        .args(["--user", "is-enabled", "--quiet", UNIT])
        .status()?;
    Ok(asked.success())
}

/// The file that has it start: the `LaunchAgent` of macOS, or the unit of systemd.
fn file() -> io::Result<PathBuf> {
    if cfg!(target_os = "macos") {
        return Ok(home()?.join(format!("Library/LaunchAgents/{AGENT}.plist")));
    }
    Ok(config()?.join("systemd/user").join(UNIT))
}

/// Where the settings of the person are kept.
fn config() -> io::Result<PathBuf> {
    let home = home()?;
    Ok(env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home.join(".config")))
}

fn home() -> io::Result<PathBuf> {
    env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::other("no home folder"))
}

/// Writes the file, or removes it.
fn set(on: bool, file: &Path, text: impl FnOnce() -> String) -> io::Result<()> {
    if on {
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        return fs::write(file, text());
    }
    match fs::remove_file(file) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn systemd(args: &[&str]) -> io::Result<()> {
    let status = Command::new("systemctl")
        .arg("--user")
        .args(args)
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "systemctl --user {} failed",
            args.join(" ")
        )))
    }
}

fn unit(run: &Run<'_>) -> String {
    // As systemd reads a word back: `%` names things of its own, and in a command `$` too.
    let kept = |word: &str| {
        word.replace('\\', r"\\")
            .replace('"', "\\\"")
            .replace('%', "%%")
    };
    let line = |args: &[OsString]| {
        let words: Vec<_> = run
            .words(args)
            .map(|word| format!("\"{}\"", kept(&word).replace('$', "$$")))
            .collect();
        words.join(" ")
    };
    format!(
        "[Unit]\nDescription=anarchy-bot\n\n[Service]\nType=forking\nEnvironment=\"PATH={}\"\n\
         WorkingDirectory={}\nExecStart={}\nExecStop={}\n\n[Install]\nWantedBy=default.target\n",
        kept(&run.path),
        run.folder.to_string_lossy().replace('%', "%%"),
        line(run.start),
        line(run.stop),
    )
}

/// What the desktop runs at sign-in. A word is quoted as its own rules ask, and then written as
/// every value of such a file is.
fn entry(run: &Run<'_>, icon: &[OsString]) -> String {
    let quoted: Vec<_> = run
        .words(icon)
        .map(|word| {
            let inside = word
                .replace('\\', r"\\")
                .replace('"', "\\\"")
                .replace('`', "\\`")
                .replace('$', "\\$")
                .replace('%', "%%");
            format!("\"{inside}\"").replace('\\', r"\\")
        })
        .collect();
    format!(
        "[Desktop Entry]\nType=Application\nName=anarchy-bot\nExec={}\nIcon=anarchy-bot\n\
         Terminal=false\nNoDisplay=true\n",
        quoted.join(" ")
    )
}

fn agent(run: &Run<'_>) -> String {
    let kept = |word: &str| {
        word.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let words: String = run
        .words(run.start)
        .map(|word| format!("    <string>{}</string>\n", kept(&word)))
        .collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
         \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n<dict>\n\
         \x20 <key>Label</key>\n  <string>{AGENT}</string>\n\
         \x20 <key>ProgramArguments</key>\n  <array>\n{words}  </array>\n\
         \x20 <key>WorkingDirectory</key>\n  <string>{}</string>\n\
         \x20 <key>EnvironmentVariables</key>\n  <dict>\n\
         \x20   <key>PATH</key>\n    <string>{}</string>\n  </dict>\n\
         \x20 <key>RunAtLoad</key>\n  <true/>\n\
         \x20 <key>AbandonProcessGroup</key>\n  <true/>\n\
         </dict>\n</plist>\n",
        kept(&run.folder.to_string_lossy()),
        kept(&run.path),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_system_reads_the_words_back_as_they_are() {
        let start = [
            "start".into(),
            "--data".into(),
            r#"/a & "b" 100% $HOME"#.into(),
        ];
        let run = Run {
            program: Path::new("/opt/anarchy bot/anarchy-bot"),
            start: &start,
            stop: &start[..1],
            folder: "/home/someone".into(),
            path: "/usr/bin".to_owned(),
        };

        let unit = unit(&run);
        let agent = agent(&run);
        let entry = entry(&run, &["icon".into(), r"a $b \c".into()]);

        assert!(unit.contains(
            r#"ExecStart="/opt/anarchy bot/anarchy-bot" "start" "--data" "/a & \"b\" 100%% $$HOME""#
        ));
        assert!(unit.contains(r#"ExecStop="/opt/anarchy bot/anarchy-bot" "start""#));
        assert!(agent.contains(r#"<string>/a &amp; "b" 100% $HOME</string>"#));
        assert!(entry.contains(r#"Exec="/opt/anarchy bot/anarchy-bot" "icon" "a \\$b \\\\c""#));
    }
}
