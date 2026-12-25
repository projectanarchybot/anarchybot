//! The sleep of Linux and macOS, held by a program of the system for as long as it runs `cat`,
//! which ends when the pipe this program writes to is closed: by dropping it, or by the system
//! when this program is no more, however that happened.

use std::{
    io::{self, BufRead, BufReader, Read, Write},
    os::unix::process::CommandExt,
    process::{Child, ChildStdin, Command, Stdio},
};

use crate::{Hold, Power};

/// Why it is held, shown by the systems that list what holds them.
const WHY: &str = "The server has to stay reachable";

#[derive(Debug)]
pub(crate) struct System;

impl System {
    /// On Linux a server that runs for no person, as a service of the machine, has no folder of
    /// a session, and what holds its sleep is for whoever keeps the machine.
    pub(crate) fn here() -> Option<Self> {
        let session = cfg!(target_os = "macos") || std::env::var_os("XDG_RUNTIME_DIR").is_some();
        session.then_some(Self)
    }
}

impl Power for System {
    #[cfg(target_os = "linux")]
    fn on_battery(&self) -> bool {
        supplied_by_battery(std::path::Path::new("/sys/class/power_supply"))
    }

    #[cfg(not(target_os = "linux"))]
    fn on_battery(&self) -> bool {
        Command::new("pmset")
            .args(["-g", "ps"])
            .output()
            .is_ok_and(|told| String::from_utf8_lossy(&told.stdout).contains("'Battery Power'"))
    }

    fn hold(&self) -> io::Result<Box<dyn Hold>> {
        Ok(Box::new(Held {
            system: holder(of_system())?,
            desktop: holder_of_desktop(),
        }))
    }
}

struct Held {
    system: Holder,
    /// GNOME suspends by itself without looking at what logind is asked, and is asked too.
    desktop: Option<Holder>,
}

impl Hold for Held {
    fn holds(&mut self) -> bool {
        // The desktop may not have been there yet, when this started with the computer.
        if !self.desktop.as_mut().is_some_and(Holder::runs) {
            self.desktop = holder_of_desktop();
        }
        self.system.runs()
    }
}

#[cfg(target_os = "linux")]
fn of_system() -> Command {
    let mut command = Command::new("systemd-inhibit");
    command.args(["--what=sleep", "--mode=block", "--who=anarchy-bot"]);
    command.arg(format!("--why={WHY}")).arg("--no-ask-password");
    command
}

#[cfg(not(target_os = "linux"))]
fn of_system() -> Command {
    let mut command = Command::new("caffeinate");
    // Only the sleep for lack of use: the screen still turns off.
    command.arg("-i");
    command
}

/// Nothing where there is no such desktop, and no program of it.
fn holder_of_desktop() -> Option<Holder> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let mut command = Command::new("gnome-session-inhibit");
    command.args(["--inhibit", "suspend", "--app-id", "anarchy-bot"]);
    command.args(["--reason", WHY]);
    holder(command).ok()
}

struct Holder {
    child: Child,
    /// Closing it is what ends the holder.
    input: Option<ChildStdin>,
}

impl Holder {
    fn runs(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
}

impl Drop for Holder {
    fn drop(&mut self) {
        self.input = None;
        // It ends by itself, and is waited for so that nothing of it is left.
        let _ = self.child.wait();
    }
}

/// Starts `command` to run `cat`, and waits for `cat` to answer: it only runs once the system
/// took what was asked.
fn holder(mut command: Command) -> io::Result<Holder> {
    command
        .arg("cat")
        // What a terminal signals to this program does not end the holder before it.
        .process_group(0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn()?;
    let mut input = child.stdin.take();
    let mut answer = String::new();
    if let (Some(input), Some(output)) = (input.as_mut(), child.stdout.take()) {
        // One that already ended is told by the answer that does not come.
        let _ = writeln!(input, "held");
        BufReader::new(output).read_line(&mut answer)?;
    }
    if answer.trim() == "held" {
        return Ok(Holder { child, input });
    }
    drop(input);
    let mut said = String::new();
    if let Some(mut errors) = child.stderr.take() {
        errors.read_to_string(&mut said)?;
    }
    child.wait()?;
    Err(io::Error::other(said.trim().to_owned()))
}

/// A battery of the computer itself being used up, with nothing that supplies it plugged in.
#[cfg(target_os = "linux")]
fn supplied_by_battery(supplies: &std::path::Path) -> bool {
    let mut discharging = false;
    for supply in std::fs::read_dir(supplies).into_iter().flatten().flatten() {
        let said = |name: &str| {
            let text = std::fs::read_to_string(supply.path().join(name));
            text.map(|text| text.trim().to_owned()).unwrap_or_default()
        };
        match said("type").as_str() {
            // A mouse or a keyboard has a battery of its own.
            "Battery" if said("scope") != "Device" => {
                discharging |= said("status") == "Discharging"
            }
            "Mains" if said("online") == "1" => return false,
            _ => {}
        }
    }
    discharging
}

#[cfg(test)]
mod tests {
    use anyhow::{Result, ensure};

    use super::*;

    #[test]
    fn a_holder_is_there_only_once_what_it_runs_answers() -> Result<()> {
        // `env` runs what it is given, as the programs that hold do.
        let mut held = holder(Command::new("env"))?;
        ensure!(held.runs());
        // One that runs nothing, as one the system refused.
        ensure!(holder(Command::new("false")).is_err());
        Ok(())
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_battery_counts_only_while_it_is_what_supplies() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let supply = |name: &str, files: &[(&str, &str)]| -> Result<()> {
            let supply = folder.path().join(name);
            std::fs::create_dir_all(&supply)?;
            for (file, text) in files {
                std::fs::write(supply.join(file), format!("{text}\n"))?;
            }
            Ok(())
        };
        ensure!(!supplied_by_battery(folder.path()));
        // The battery of a mouse is not the computer's.
        let mouse = [
            ("type", "Battery"),
            ("scope", "Device"),
            ("status", "Discharging"),
        ];
        supply("mouse", &mouse)?;
        ensure!(!supplied_by_battery(folder.path()));
        supply("BAT0", &[("type", "Battery"), ("status", "Discharging")])?;
        supply("AC", &[("type", "Mains"), ("online", "0")])?;
        ensure!(supplied_by_battery(folder.path()));
        supply("AC", &[("type", "Mains"), ("online", "1")])?;
        ensure!(!supplied_by_battery(folder.path()));
        Ok(())
    }
}
