//! A shell on a pseudo terminal of Unix, which comes from `pty-process`: it keeps inside it the
//! `unsafe` of making the shell the leader of its own session.

use std::{io, path::Path};

use anarchy_platform::env::inherited;
use nix::{
    sys::signal::{Signal, kill, killpg},
    unistd::Pid,
};
use pty_process::{Command, OwnedReadPty, OwnedWritePty};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Child,
    time::sleep,
};

use super::{GRACE, Size};

/// Looks for what was started while the rest was being killed.
const ROUNDS: usize = 5;

pub(in super::super) struct Shell {
    pub(super) read: Output,
    pub(super) write: Input,
    pub(super) child: Process,
}

pub(super) struct Output(OwnedReadPty);

pub(super) struct Input(OwnedWritePty);

pub(super) struct Process {
    child: Child,
    /// It leads its session, so the number names that too.
    leader: Option<Pid>,
}

pub(in super::super) fn spawn(program: &Path, folder: &Path, size: Size) -> io::Result<Shell> {
    let (pty, pts) = pty_process::open().map_err(io::Error::other)?;
    pty.resize(window(size)).map_err(io::Error::other)?;
    let child = Command::new(program)
        .current_dir(folder)
        .env_clear()
        .envs(inherited())
        .env("TERM", "xterm-256color")
        .env("COLORTERM", "truecolor")
        .kill_on_drop(true)
        .spawn(pts)
        .map_err(io::Error::other)?;
    let (read, write) = pty.into_split();
    // Taken before anything waits for it.
    let leader = child
        .id()
        .and_then(|id| i32::try_from(id).ok())
        .map(Pid::from_raw);
    Ok(Shell {
        read: Output(read),
        write: Input(write),
        child: Process { child, leader },
    })
}

fn window(size: Size) -> pty_process::Size {
    pty_process::Size::new(size.rows, size.cols)
}

impl Output {
    pub(super) async fn read(&mut self, piece: &mut [u8]) -> io::Result<usize> {
        self.0.read(piece).await
    }
}

impl Input {
    pub(super) async fn write(&mut self, typed: &[u8]) -> io::Result<usize> {
        self.0.write(typed).await
    }

    pub(super) fn resize(&mut self, size: Size) -> io::Result<()> {
        self.0.resize(window(size)).map_err(io::Error::other)
    }
}

impl Process {
    /// Waits for the shell itself.
    pub(super) async fn wait(&mut self) {
        // Failing means it was already waited for.
        let _ = self.child.wait().await;
    }

    /// Ends the shell and all it started.
    pub(super) async fn end(&mut self) {
        if let Some(leader) = self.leader {
            hang_up(leader).await;
        }
        self.wait().await;
    }
}

/// Ends every process of the session of a shell: the jobs of an interactive shell are in groups of
/// their own, so ending its group alone would leave them behind.
async fn hang_up(leader: Pid) {
    if !signal_session(leader, Signal::SIGHUP) {
        return;
    }
    sleep(GRACE).await;
    for _ in 0..ROUNDS {
        if !signal_session(leader, Signal::SIGKILL) {
            return;
        }
        sleep(GRACE / 10).await;
    }
}

/// Whether anything of the session was still there.
fn signal_session(leader: Pid, signal: Signal) -> bool {
    // All there is to do where processes are not listed in `/proc`. An error means none is left.
    let group = killpg(leader, signal).is_ok();
    let Ok(processes) = std::fs::read_dir("/proc") else {
        return group;
    };
    let members = processes.filter_map(|entry| {
        let id: i32 = entry.ok()?.file_name().to_str()?.parse().ok()?;
        let stat = std::fs::read_to_string(format!("/proc/{id}/stat")).ok()?;
        is_alive_in(&stat, leader.as_raw()).then_some(Pid::from_raw(id))
    });
    let mut found = false;
    for member in members {
        found = true;
        // Failing means it just left.
        let _ = kill(member, signal);
    }
    found
}

/// Reads a `/proc/<pid>/stat`: after the name, which may hold anything, come the state, the
/// parent, the group and the session.
fn is_alive_in(stat: &str, session: i32) -> bool {
    let Some((_, rest)) = stat.rsplit_once(')') else {
        return false;
    };
    let mut fields = rest.split_whitespace();
    // A zombie only waits to be collected.
    let alive = fields.next() != Some("Z");
    alive && fields.nth(2).and_then(|field| field.parse().ok()) == Some(session)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_process_is_of_the_session_its_stat_says() {
        let stat = "42 (a) b) c) S 1 42 7 34816";

        assert!(is_alive_in(stat, 7));
        assert!(!is_alive_in(stat, 42));
        assert!(!is_alive_in("42 (gone) Z 1 42 7 0", 7));
        assert!(!is_alive_in("nonsense", 7));
    }
}
