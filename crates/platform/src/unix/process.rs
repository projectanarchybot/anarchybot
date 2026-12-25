//! A program and everything it starts, ended together: here, a process group.

use std::{ffi::OsString, io, os::unix::process::CommandExt, path::Path, process::ExitStatus};

use nix::{
    sys::signal::{Signal, kill, killpg},
    unistd::Pid,
};
use tokio::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command};

use crate::Listed;

/// Killed when dropped.
#[derive(Debug)]
pub struct Tree {
    child: Child,
    /// The process group, until it is killed.
    group: Option<Pid>,
}

impl Tree {
    /// # Errors
    ///
    /// Fails when the program cannot be started.
    pub fn spawn(mut command: Command) -> io::Result<Self> {
        let child = command.process_group(0).kill_on_drop(true).spawn()?;
        let group = child
            .id()
            .and_then(|id| i32::try_from(id).ok())
            .map(Pid::from_raw);
        Ok(Self { child, group })
    }

    /// The pipes that were asked for, once.
    pub fn take_pipes(&mut self) -> Option<(ChildStdin, ChildStdout, ChildStderr)> {
        Some((
            self.child.stdin.take()?,
            self.child.stdout.take()?,
            self.child.stderr.take()?,
        ))
    }

    /// How the program itself ended, if it did.
    ///
    /// # Errors
    ///
    /// Fails when it cannot be asked.
    pub fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.child.try_wait()
    }

    /// Waits for the program itself, not for what it started.
    ///
    /// # Errors
    ///
    /// Fails when it cannot be waited for.
    pub async fn wait(&mut self) -> io::Result<ExitStatus> {
        self.child.wait().await
    }

    /// The process of the program itself, while it was not waited for.
    #[must_use]
    pub fn id(&self) -> Option<u32> {
        self.child.id()
    }

    /// Kills the program and all it started.
    pub fn kill(&mut self) {
        if let Some(group) = self.group.take() {
            // An error means that nothing of the group is left.
            let _ = killpg(group, Signal::SIGKILL);
        }
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        self.kill();
    }
}

/// A program of the server itself, ended when dropped.
pub type Helper = Child;

/// Starts a helper with pipes to talk to it.
///
/// # Errors
///
/// Fails when it cannot be started.
pub fn helper(mut command: Command) -> io::Result<(Helper, ChildStdin, ChildStdout)> {
    let mut child = command.kill_on_drop(true).spawn()?;
    let pipes = child.stdin.take().zip(child.stdout.take());
    let (input, output) = pipes.ok_or_else(|| io::Error::other("a pipe is missing"))?;
    Ok((child, input, output))
}

/// Starts a program that is to go on after this one, out of the group the terminal signals.
pub(crate) fn spawn_apart(command: &mut std::process::Command) -> io::Result<std::process::Child> {
    command.process_group(0).spawn()
}

/// Keeps a program from opening a window of its own. There is no such window here.
pub fn without_window(_command: &mut Command) {}

/// What this program starts ends by itself here, when the pipes it reads are closed.
///
/// # Errors
///
/// Never here.
pub fn end_all_with_this() -> io::Result<()> {
    Ok(())
}

/// Every process of this machine that can be seen.
///
/// # Errors
///
/// Fails when the system does not tell.
#[cfg(target_os = "linux")]
pub fn list() -> io::Result<Vec<Listed>> {
    /// Ticks of the clock in a second, the same on every Linux there is.
    const TICKS: u64 = 100;
    let uptime = std::fs::read_to_string("/proc/uptime")?;
    let uptime: u64 = uptime
        .split('.')
        .next()
        .and_then(|seconds| seconds.parse().ok())
        .ok_or_else(|| io::Error::other("no uptime"))?;
    let listed = std::fs::read_dir("/proc")?.filter_map(|entry| {
        let entry = entry.ok()?;
        let pid: u32 = entry.file_name().to_str()?.parse().ok()?;
        // One that ended meanwhile is left out.
        let stat = std::fs::read_to_string(entry.path().join("stat")).ok()?;
        // The name, between parentheses, may hold anything.
        let mut fields = stat.rsplit_once(')')?.1.split_ascii_whitespace();
        let state = fields.next()?;
        let parent = fields.next()?.parse().ok()?;
        let group = fields.next()?.parse().ok();
        // The 22nd of the line: when it started, in ticks since the machine did.
        let started: u64 = fields.nth(16)?.parse().ok()?;
        let line = std::fs::read(entry.path().join("cmdline")).ok()?;
        let command = String::from_utf8_lossy(&line).replace('\0', " ");
        let command = command.trim().to_owned();
        (state != "Z" && !command.is_empty()).then(|| Listed {
            pid,
            parent,
            group,
            seconds: uptime.saturating_sub(started / TICKS),
            command,
        })
    });
    Ok(listed.collect())
}

/// Every process of this machine that can be seen.
///
/// # Errors
///
/// Fails when the system does not tell.
#[cfg(not(target_os = "linux"))]
pub fn list() -> io::Result<Vec<Listed>> {
    let told = std::process::Command::new("ps")
        .args(["-A", "-o", "pid=,ppid=,pgid=,etime=,command="])
        .output()?;
    let lines = String::from_utf8_lossy(&told.stdout);
    Ok(lines.lines().filter_map(listed).collect())
}

/// One line of `ps`, whose time is `[[days-]hours:]minutes:seconds`.
#[cfg(not(target_os = "linux"))]
fn listed(line: &str) -> Option<Listed> {
    let mut fields = line.split_ascii_whitespace();
    let pid = fields.next()?.parse().ok()?;
    let parent = fields.next()?.parse().ok()?;
    let group = fields.next()?.parse().ok();
    let time = fields.next()?;
    let (days, time) = time.split_once('-').unwrap_or(("0", time));
    let mut seconds = 0;
    for part in time.split(':') {
        seconds = seconds * 60 + part.parse::<u64>().ok()?;
    }
    Some(Listed {
        pid,
        parent,
        group,
        seconds: seconds + days.parse::<u64>().ok()? * 24 * 60 * 60,
        command: fields.collect::<Vec<_>>().join(" "),
    })
}

/// Ends these processes at once.
pub fn end(pids: &[u32]) {
    for pid in pids.iter().filter_map(|pid| i32::try_from(*pid).ok()) {
        // An error means that it ended by itself.
        let _ = kill(Pid::from_raw(pid), Signal::SIGKILL);
    }
}

/// Puts `program` in the place of this process, which keeps its number for whoever watches it.
///
/// # Errors
///
/// Fails when it cannot be run. It does not come back otherwise.
pub fn restart(program: &Path, args: &[OsString]) -> io::Result<()> {
    Err(std::process::Command::new(program).args(args).exec())
}
