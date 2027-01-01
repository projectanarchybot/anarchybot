//! The shell of one terminal: how its bytes go in and out. How it starts and how it ends with
//! everything it started differ between systems.

#[cfg_attr(unix, path = "unix.rs")]
#[cfg_attr(windows, path = "windows.rs")]
mod system;

mod apart;

use std::{sync::Arc, time::Duration};

use tokio::{
    sync::{mpsc, watch},
    time::timeout,
};

pub(crate) use apart::serve_apart;
pub(super) use system::spawn;
use system::{Input, Shell};

use super::{Terminal, Terminals};

/// Read at once.
const PIECE: usize = 16 * 1024;
/// How long the last output of a shell that ended has to come.
const LAST_WORDS: Duration = Duration::from_millis(100);
/// How long the programs have to leave before they are killed.
const GRACE: Duration = Duration::from_millis(200);
/// How long ending every terminal may take.
pub(super) const ENDING: Duration = Duration::from_secs(2);

/// The size of the window, in characters.
#[derive(Debug, Clone, Copy)]
pub(super) struct Size {
    pub(super) rows: u16,
    pub(super) cols: u16,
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
    let typing = tokio::spawn(type_in(write, typed, sizes));
    let mut piece = vec![0; PIECE];
    loop {
        tokio::select! {
            () = terminal.stop.cancelled() => break,
            () = child.wait() => {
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
    child.end().await;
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
    mut pty: Input,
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
