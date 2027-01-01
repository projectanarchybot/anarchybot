//! The terminals of the person: real shells on the computer of the server, kept while it runs.
//! Only the socket of a browser that entered reaches them: no tool of an agent does.

mod screen;
mod shell;
pub(crate) mod socket;

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use anarchy_store::{BrowserId, ProjectId};
use tokio::{
    sync::{mpsc, watch},
    time::timeout,
};
use tokio_util::{sync::CancellationToken, task::TaskTracker};
use uuid::Uuid;

use screen::{Screen, Watching};
use shell::Size;
pub(crate) use shell::serve_apart;

/// Open at the same time, of everyone.
const MOST: usize = 8;
/// Pieces of what was typed that wait for the program to read them.
const TYPED_AHEAD: usize = 64;
/// A watcher that takes nothing for this long is dropped, and the program goes on.
const STUCK: Duration = Duration::from_secs(60);

pub(crate) struct Terminals {
    program: PathBuf,
    state: Mutex<State>,
    tasks: TaskTracker,
}

struct State {
    on: bool,
    /// Turned on by someone who is not at the computer of the server, or asked to be on for them.
    anywhere: bool,
    /// The server is stopping.
    closed: bool,
    open: Vec<Arc<Terminal>>,
    /// Browsers whose session was ended: what they still ask opens nothing.
    ended: HashSet<BrowserId>,
}

impl State {
    fn is_on(&self, here: bool) -> bool {
        self.on && (here || self.anywhere)
    }
}

pub(crate) struct Terminal {
    id: String,
    owner: BrowserId,
    project: ProjectId,
    screen: Mutex<Screen>,
    input: mpsc::Sender<Vec<u8>>,
    size: watch::Sender<Size>,
    stop: CancellationToken,
}

/// Why no terminal was opened.
#[derive(Debug)]
pub(crate) enum Unopened {
    Off,
    Full,
    Failed(std::io::Error),
}

impl Terminals {
    /// `on` at the computer of the server, and `anywhere` for who is not there too.
    pub(crate) fn new(program: PathBuf, on: bool, anywhere: bool) -> Arc<Self> {
        Arc::new(Self {
            program,
            state: Mutex::new(State {
                on,
                anywhere,
                closed: false,
                open: Vec::new(),
                ended: HashSet::new(),
            }),
            tasks: TaskTracker::new(),
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        // Nothing done under this lock can panic halfway.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether someone `here`, at the computer of the server, or elsewhere may have them.
    pub(crate) fn is_on(&self, here: bool) -> bool {
        self.state().is_on(here)
    }

    /// Turning them off ends every one.
    pub(crate) fn switch(&self, on: bool, anywhere: bool) {
        let mut state = self.state();
        state.on = on;
        state.anywhere = anywhere;
        if !on {
            end_where(&mut state, |_| true);
        }
    }

    /// Those a browser has in a project, the oldest first.
    pub(crate) fn list(&self, owner: &BrowserId, project: &ProjectId) -> Vec<String> {
        self.state()
            .open
            .iter()
            .filter(|one| one.owner == *owner && one.project == *project)
            .map(|one| one.id.clone())
            .collect()
    }

    /// Starts a shell in `folder`.
    pub(crate) fn open(
        self: &Arc<Self>,
        owner: &BrowserId,
        project: &ProjectId,
        folder: &Path,
        (cols, rows): (u16, u16),
        here: bool,
    ) -> Result<String, Unopened> {
        // Held while starting, so that the count and the switches are exact.
        let mut state = self.state();
        if !state.is_on(here) || state.closed || state.ended.contains(owner) {
            return Err(Unopened::Off);
        }
        if state.open.len() >= MOST {
            return Err(Unopened::Full);
        }
        let size = window(cols, rows);
        let shell = shell::spawn(&self.program, folder, size).map_err(Unopened::Failed)?;
        let (input, typed) = mpsc::channel(TYPED_AHEAD);
        let (size, sizes) = watch::channel(size);
        let terminal = Arc::new(Terminal {
            id: Uuid::new_v4().simple().to_string(),
            owner: owner.clone(),
            project: project.clone(),
            screen: Mutex::default(),
            input,
            size,
            stop: CancellationToken::new(),
        });
        state.open.push(Arc::clone(&terminal));
        let id = terminal.id.clone();
        self.tasks
            .spawn(shell::run(shell, Arc::clone(self), terminal, typed, sizes));
        Ok(id)
    }

    /// The terminal with this id, when it is of this browser.
    pub(crate) fn find(&self, owner: &BrowserId, id: &str) -> Option<Arc<Terminal>> {
        let state = self.state();
        let found = state
            .open
            .iter()
            .find(|one| one.id == id && one.owner == *owner);
        found.cloned()
    }

    pub(crate) fn close(&self, owner: &BrowserId, id: &str) {
        end_where(&mut self.state(), |one| one.id == id && one.owner == *owner);
    }

    /// A browser whose session ended loses its terminals at once.
    pub(crate) fn end_browser(&self, browser: &BrowserId) {
        let mut state = self.state();
        state.ended.insert(browser.clone());
        end_where(&mut state, |one| one.owner == *browser);
    }

    /// Ends every one, and waits until nothing of them is left.
    pub(crate) async fn shutdown(&self) {
        {
            let mut state = self.state();
            state.closed = true;
            end_where(&mut state, |_| true);
        }
        self.tasks.close();
        if timeout(shell::ENDING, self.tasks.wait()).await.is_err() {
            tracing::warn!("some terminals did not end in time");
        }
    }

    /// Takes out one whose shell ended by itself.
    fn forget(&self, terminal: &Terminal) {
        self.state().open.retain(|one| one.id != terminal.id);
    }
}

impl Terminal {
    fn screen(&self) -> MutexGuard<'_, Screen> {
        // Nothing done under this lock can panic halfway.
        self.screen.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Follows the terminal: what is kept of it first, then what comes.
    pub(crate) fn watch(&self) -> Watching {
        self.screen().watch()
    }

    /// Where what is typed goes.
    pub(crate) fn input(&self) -> &mpsc::Sender<Vec<u8>> {
        &self.input
    }

    pub(crate) fn resize(&self, cols: u16, rows: u16) {
        self.size.send_replace(window(cols, rows));
    }

    /// Cancelled when the terminal is ended from outside.
    pub(crate) fn stopped(&self) -> &CancellationToken {
        &self.stop
    }
}

fn end_where(state: &mut State, ends: impl Fn(&Terminal) -> bool) {
    state.open.retain(|one| {
        let ended = ends(one);
        if ended {
            one.stop.cancel();
        }
        !ended
    });
}

/// A window no program chokes on, whatever was asked.
fn window(cols: u16, rows: u16) -> Size {
    Size {
        rows: rows.clamp(1, 1000),
        cols: cols.clamp(2, 1000),
    }
}
