//! What a terminal showed: the end of it, kept to be seen again after a reload, and who is
//! watching it now. Each watcher takes only so much before it says it showed it, so the server
//! never holds more than a fixed amount.

use std::{collections::VecDeque, sync::Arc};

use axum::body::Bytes;
use tokio::sync::{Semaphore, mpsc};

/// The output kept of each terminal.
const KEPT: usize = 256 * 1024;
/// How much a watcher may be given beyond what it said it showed.
const WINDOW: usize = 256 * 1024;
const MOST_WATCHERS: usize = 4;

#[derive(Default)]
pub(super) struct Screen {
    kept: VecDeque<u8>,
    /// The start was dropped.
    cut: bool,
    watchers: Vec<Watcher>,
    watched: u64,
    ended: bool,
}

#[derive(Clone)]
pub(super) struct Watcher {
    id: u64,
    out: mpsc::UnboundedSender<Bytes>,
    window: Arc<Semaphore>,
}

/// The end of a watcher. The first piece it receives is what was kept, which may be empty.
pub(crate) struct Watching {
    pub(crate) out: mpsc::UnboundedReceiver<Bytes>,
    window: Arc<Semaphore>,
}

impl Watching {
    /// Where it is said how many bytes of what came after the first piece were shown.
    pub(crate) fn window(&self) -> Window {
        Window(Arc::clone(&self.window))
    }
}

pub(crate) struct Window(Arc<Semaphore>);

impl Window {
    pub(crate) fn showed(&self, bytes: usize) {
        // Never more room than at the start, whatever is said.
        let taken = WINDOW.saturating_sub(self.0.available_permits());
        self.0.add_permits(bytes.min(taken));
    }
}

/// A watcher that goes away lets the program it was slowing go on.
impl Drop for Window {
    fn drop(&mut self) {
        self.0.close();
    }
}

impl Watcher {
    /// Waits for room and gives it a piece. `false` when it is gone.
    pub(super) async fn hand(&self, piece: &[u8]) -> bool {
        let Ok(bytes) = u32::try_from(piece.len()) else {
            return false;
        };
        let Ok(room) = self.window.acquire_many(bytes).await else {
            return false;
        };
        room.forget();
        self.out.send(Bytes::copy_from_slice(piece)).is_ok()
    }
}

impl Screen {
    pub(super) fn watch(&mut self) -> Watching {
        let (out, receiver) = mpsc::unbounded_channel();
        let window = Arc::new(Semaphore::new(WINDOW));
        let _ = out.send(self.replay());
        // Once it ended, what was kept is all there is, and the sender is dropped right here.
        if !self.ended {
            if self.watchers.len() >= MOST_WATCHERS {
                self.watchers.remove(0);
            }
            self.watched += 1;
            self.watchers.push(Watcher {
                id: self.watched,
                out,
                window: Arc::clone(&window),
            });
        }
        Watching {
            out: receiver,
            window,
        }
    }

    /// Keeps a piece, and says who is to be given it.
    pub(super) fn keep(&mut self, piece: &[u8]) -> Vec<Watcher> {
        self.kept.extend(piece);
        let excess = self.kept.len().saturating_sub(KEPT);
        if excess > 0 {
            self.kept.drain(..excess);
            self.cut = true;
        }
        self.watchers.retain(|one| !one.out.is_closed());
        self.watchers.clone()
    }

    pub(super) fn drop_watcher(&mut self, watcher: &Watcher) {
        self.watchers.retain(|one| one.id != watcher.id);
    }

    /// Lets every watcher go, after what it was already given.
    pub(super) fn end(&mut self) {
        self.ended = true;
        self.watchers.clear();
    }

    /// What is kept, from the start of a line when the start was dropped, so that it does not begin
    /// in the middle of a sequence.
    fn replay(&self) -> Bytes {
        let (first, second) = self.kept.as_slices();
        let mut all = [first, second].concat();
        if self.cut
            && let Some(line) = all.iter().position(|byte| *byte == b'\n')
        {
            all.drain(..=line);
        }
        all.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_the_end_and_starts_it_at_a_line() {
        let mut screen = Screen::default();
        screen.keep(b"short\n");
        assert_eq!(&screen.replay()[..], b"short\n");

        screen.keep(&[b'a'; KEPT]);
        screen.keep(b"the rest of it\nwhole\n");

        assert_eq!(&screen.replay()[..], b"whole\n");
        assert_eq!(screen.kept.len(), KEPT);
    }
}
