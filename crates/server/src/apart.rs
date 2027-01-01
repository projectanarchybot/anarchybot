//! The account of the bots on a server of Windows, which has no `setpriv`: a second service runs
//! as that account, and the server asks it to run what the bots use. A copy of this program in a
//! folder of its own, named after what it stands for, carries what is said between the two, so that
//! the server starts, hears and ends it as it would the program itself.
//!
//! Neither service may do more than a plain program: nothing of one is handed to the other but
//! bytes. Who may ask is who reads the settings of that folder, which only the system, the two
//! accounts and who takes care of the machine may.

mod environment;
pub(crate) mod relay;
mod runner;
pub(crate) mod wire;

use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::ExitCode,
};

use anarchy_platform::{SETTINGS, relayed};

/// The one of them that is the service of the account of the bots.
const SERVICE: &str = "hands";

/// What the installer wrote of the account of the bots.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Settings {
    /// Where its service listens, on this machine alone.
    pub(crate) port: u16,
    pub(crate) key: Vec<u8>,
    pub(crate) home: PathBuf,
}

impl Settings {
    pub(crate) fn beside(program: &Path) -> io::Result<Self> {
        let text = fs::read_to_string(program.with_file_name(SETTINGS))?;
        Self::read(&text).ok_or_else(|| io::Error::other("the settings of the bots are not whole"))
    }

    fn read(text: &str) -> Option<Self> {
        let (mut port, mut key, mut home) = (None, None, None);
        for line in text.trim_start_matches('\u{feff}').lines() {
            match line.trim().split_once('=') {
                Some(("PORT", value)) => port = value.parse().ok(),
                Some(("KEY", value)) => key = bytes(value),
                Some(("HOME", value)) => home = Some(PathBuf::from(value)),
                _ => {}
            }
        }
        Some(Self {
            port: port?,
            key: key?,
            home: home?,
        })
    }
}

/// A key written in pairs of hexadecimal digits, of no fewer than 32 bytes.
fn bytes(written: &str) -> Option<Vec<u8>> {
    if written.len() < 64 || !written.len().is_multiple_of(2) || !written.is_ascii() {
        return None;
    }
    (0..written.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&written[at..at + 2], 16).ok())
        .collect()
}

/// When this program is one of those copies, does what it stands for and says how it ended.
#[must_use]
pub fn run_apart() -> Option<ExitCode> {
    let program = env::current_exe().ok()?;
    if !relayed(&program) {
        return None;
    }
    let name = program.file_stem()?.to_str()?.to_ascii_lowercase();
    let done = if name == SERVICE {
        runner::service(&program).map(|()| 0)
    } else {
        relay::stand_for(&program, &name)
    };
    match done {
        // Ending here, not by returning: a thread may still wait for what is never typed.
        Ok(code) => std::process::exit(code),
        Err(error) => {
            eprintln!("anarchy-bot: {error}");
            Some(ExitCode::FAILURE)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_without_a_whole_key_are_not_used() {
        let key = "ab".repeat(32);
        let whole = format!("\u{feff}PORT=4320\r\nKEY={key}\r\nHOME=/bots\r\n");

        let read = Settings::read(&whole);

        assert_eq!(
            read.map(|read| (read.port, read.key.len())),
            Some((4320, 32))
        );
        for broken in [
            format!("PORT=4320\nKEY={}\nHOME=/bots", "ab".repeat(8)),
            format!("PORT=4320\nKEY={}\nHOME=/bots", "zz".repeat(32)),
            format!("KEY={key}\nHOME=/bots"),
            format!("PORT=4320\nKEY={key}"),
            String::new(),
        ] {
            assert_eq!(Settings::read(&broken), None, "{broken:?}");
        }
    }
}
