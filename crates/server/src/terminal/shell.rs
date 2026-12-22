//! The shell of one terminal: how it starts, how its bytes go in and out, and how it ends with
//! everything it started. The pseudo terminal comes from `pty-process`, which keeps inside it the
//! `unsafe` of making the shell the leader of its own session.

use std::{path::Path, sync::Arc, time::Duration};

use anarchy_engine::inherited_env;
use nix::{
    sys::signal::{Signal, kill, killpg},
    unistd::Pid,
};
use pty_process::{Command, OwnedReadPty, OwnedWritePty, Size};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Child,
    sync::{mpsc, watch},
    time::{sleep, timeout},
};

use super::{Terminal, Terminals};

/// Read at once.
const PIECE: usize = 16 * 1024;
/// How long the last output of a shell that ended has to come.
const LAST_WORDS: Duration = Duration::from_millis(100);
/// How long the programs have to leave before they are killed.
const GRACE: Duration = Duration::from_millis(200);
/// How long ending every terminal may take.
pub(super) const ENDING: Duration = Duration::from_secs(2);
/// Looks for what was started while the rest was being killed.
const ROUNDS: usize = 5;

pub(super) struct Shell {
    read: OwnedReadPty,
    write: OwnedWritePty,
    child: Child,
}

pub(super) fn spawn(program: &Path, folder: &Path, size: Size) -> pty_process::Result<Shell> {
    let (pty, pts) = pty_process::open()?;
    pty.resize(size)?;
    let child = Command::new(program)
        .current_dir(folder)
        .env_clear()
        .envs(inherited_env())
        .env("TERM", "xterm-256color")
        .env("COLORTERM", "truecolor")
        .kill_on_drop(true)
        .spawn(pts)?;
    let (read, write) = pty.into_split();
    Ok(Shell { read, write, child })
}

/// Runs a shell until it ends or is stopped, and then ends what is left of it.
pub(super) async fn run(
    shell: Shell,
    terminals: Arc<Terminals>,
    terminal: Arc<Terminal>,
    typed: mpsc::Receiver<Vec<u8>>,
    sizes: watch::Receiver<Size>,
) {
    let Shell {
        mut read,
        write,
        mut child,
    } = shell;
    // Taken before anything waits for it. It leads its session, so the number names that too.
    let leader = child
        .id()
        .and_then(|id| i32::try_from(id).ok())
        .map(Pid::from_raw);
    let typing = tokio::spawn(type_in(write, typed, sizes));
    let mut piece = vec![0; PIECE];
    loop {
        tokio::select! {
            () = terminal.stop.cancelled() => break,
            _ = child.wait() => {
                while let Ok(Ok(read @ 1..)) = timeout(LAST_WORDS, read.read(&mut piece)).await {
                    if !show(&terminal, &piece[..read]).await {
                        break;
                    }
                }
                break;
            }
            // Reading fails once no program holds the terminal anymore.
            got = read.read(&mut piece) => match got {
                Ok(got @ 1..) if show(&terminal, &piece[..got]).await => {}
                _ => break,
            },
        }
    }
    typing.abort();
    // Out of the list first: whoever is told that it ended must not find it there.
    terminals.forget(&terminal);
    terminal.screen().end();
    if let Some(leader) = leader {
        hang_up(leader).await;
    }
    // Failing means it was already waited for.
    let _ = child.wait().await;
}

/// Keeps a piece of output and hands it to whoever watches, as fast as they take it: a slow one
/// slows the program that writes. `false` when the terminal was stopped meanwhile.
async fn show(terminal: &Terminal, piece: &[u8]) -> bool {
    let watchers = terminal.screen().keep(piece);
    for watcher in watchers {
        let handed = terminal
            .stop
            .run_until_cancelled(timeout(super::STUCK, watcher.hand(piece)))
            .await;
        match handed {
            None => return false,
            Some(Ok(true)) => {}
            // It comes back by itself, and is shown what is kept.
            Some(_) => terminal.screen().drop_watcher(&watcher),
        }
    }
    true
}

async fn type_in(
    mut pty: OwnedWritePty,
    mut typed: mpsc::Receiver<Vec<u8>>,
    mut sizes: watch::Receiver<Size>,
) {
    let mut waiting = Vec::new();
    loop {
        tokio::select! {
            changed = sizes.changed() => {
                if changed.is_err() {
                    break;
                }
                let size = *sizes.borrow_and_update();
                if let Err(error) = pty.resize(size) {
                    tracing::debug!(%error, "could not resize a terminal");
                }
            }
            wrote = pty.write(&waiting), if !waiting.is_empty() => match wrote {
                Ok(wrote) => drop(waiting.drain(..wrote)),
                Err(_) => break,
            },
            next = typed.recv(), if waiting.is_empty() => match next {
                Some(next) => waiting = next,
                None => break,
            },
        }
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
