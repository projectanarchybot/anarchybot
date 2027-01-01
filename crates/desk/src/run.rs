//! The program of the window and the icon: `anarchy-bot icon`. It lives while the icon is on or
//! the window is open, and wakes only when something is said to it.

use std::{
    ffi::OsString,
    fs::File,
    future::{self, Future},
    io,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use anarchy_platform::{
    local::{self, Line, Listener},
    program, start_outside_service,
};
use tokio::{
    io::{BufReader, WriteHalf},
    sync::{mpsc, oneshot},
    time::sleep,
};

use crate::{
    choice::{self, Choice},
    menu::{Pick, State},
    talk::{self, Answer, Ask, Hello, Live},
    tray::Tray,
    window::Window,
    words,
};

/// The word of the command line that runs it.
pub const VERB: &str = "icon";
const LOG: &str = "desk.log";
/// How long it waits to be asked something when it has no icon to show.
const FIRST_ASK: Duration = Duration::from_secs(15);

/// Why something of the program could not be done.
pub type Failed = Box<dyn std::error::Error + Send + Sync>;

/// What this asks of the program around it.
pub trait Program: Send + Sync + 'static {
    /// Starts the server when it does not run, and waits until it answers.
    ///
    /// # Errors
    ///
    /// Fails when it does not start.
    fn start(&self) -> Result<(), Failed>;

    /// A link to it that enters once.
    ///
    /// # Errors
    ///
    /// Fails when there is none to be had.
    fn link(&self) -> Result<String, Failed>;

    /// Stops the server.
    fn stop(&self) -> impl Future<Output = Result<(), Failed>> + Send;
}

/// Starts the program of the window and the icon apart, with the options of the server. When one
/// already runs, the new one leaves at once.
///
/// # Errors
///
/// Fails when it cannot be started.
pub fn launch(program: &Path, options: &[OsString], data: &Path) -> io::Result<()> {
    let mut args = vec![VERB.into()];
    args.extend_from_slice(options);
    let mut child = start_outside_service(program, &args, File::create(data.join(LOG))?)?;
    // Taken in when it ends, so that none is left behind a server that goes on.
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// What the program hears.
// A system with no icon by the clock picks nothing from it.
#[cfg_attr(not(any(target_os = "linux", windows)), allow(dead_code))]
pub(crate) enum Said {
    Picked(Pick),
    /// Whether the desktop shows the icon.
    Shown(bool),
    Asked(Ask, oneshot::Sender<Answer>),
    /// What the server said on the line of this number, and `None` when that line ended.
    Server(u32, Option<Live>),
}

/// Runs it until nothing is left to show. Returns at once when one already runs for `data`.
///
/// # Errors
///
/// Fails when the data folder cannot be written.
pub async fn run<P: Program>(program: P, data: PathBuf) -> io::Result<()> {
    let listener = match Listener::listen(&data, talk::DESK).await {
        Ok(listener) => listener,
        Err(error) if error.kind() == io::ErrorKind::AddrInUse => return Ok(()),
        Err(error) => return Err(error),
    };
    let (said, mut heard) = mpsc::unbounded_channel();
    tokio::spawn(answer(listener, said.clone()));
    let mut desk = Desk {
        program: Arc::new(program),
        choice: Choice::read(&data),
        data,
        tray: Tray::new(words::words(), said.clone()),
        said,
        shown: true,
        state: State::Stopped,
        server: None,
        lines: 0,
        window: None,
    };
    desk.draw().await;
    desk.follow().await;
    // One started to open the window waits to be asked, even with no icon to keep it.
    let mut awaited = true;
    while desk.choice.icon || desk.window.is_some() || awaited {
        tokio::select! {
            Some(said) = heard.recv() => {
                awaited &= !matches!(said, Said::Asked(..));
                if !desk.take(said).await {
                    break;
                }
            }
            () = closed(&mut desk.window) => desk.window = None,
            () = sleep(FIRST_ASK), if awaited && !desk.choice.icon => awaited = false,
        }
    }
    if let Some(window) = desk.window.take() {
        window.close().await;
    }
    desk.tray.show(None).await;
    Ok(())
}

async fn closed(window: &mut Option<Window>) {
    match window {
        Some(window) => window.closed().await,
        None => future::pending().await,
    }
}

/// Hears who asks, one at a time, and answers with what was done.
async fn answer(mut listener: Listener, said: mpsc::UnboundedSender<Said>) {
    // Kept open until the program ends, which is what tells who asked it to quit.
    let mut quitting = Vec::new();
    while let Ok(line) = listener.accept().await {
        let mut line = BufReader::new(line);
        let Some(asked) = talk::hear::<Ask>(&mut line).await else {
            continue;
        };
        let quit = asked == Ask::Quit;
        let (reply, done) = oneshot::channel();
        if said.send(Said::Asked(asked, reply)).is_err() {
            break;
        }
        if let Ok(answer) = done.await {
            // Failing means who asked left.
            let _ = talk::say(line.get_mut(), &answer).await;
        }
        if quit {
            quitting.push(line);
        }
    }
    future::pending::<()>().await;
}

struct Desk<P> {
    program: Arc<P>,
    data: PathBuf,
    choice: Choice,
    tray: Tray,
    said: mpsc::UnboundedSender<Said>,
    /// Whether the desktop shows the icon.
    shown: bool,
    state: State,
    /// The line to the server, to tell it what changes here.
    server: Option<WriteHalf<Line>>,
    /// How many lines to it there have been: what comes late from an old one is not news.
    lines: u32,
    window: Option<Window>,
}

impl<P: Program> Desk<P> {
    /// `false` when it is to end.
    async fn take(&mut self, said: Said) -> bool {
        match said {
            Said::Picked(pick) => self.pick(pick).await,
            Said::Shown(shown) => {
                self.shown = shown;
                self.greet().await;
            }
            Said::Server(line, live) if line == self.lines => self.hear(live).await,
            Said::Server(..) => {}
            Said::Asked(Ask::Open { route }, reply) => {
                let answer = if self.open_window(&route).await {
                    Answer::Done
                } else {
                    Answer::UsualBrowser
                };
                // Failing means who asked left.
                let _ = reply.send(answer);
            }
            Said::Asked(Ask::Look, reply) => {
                let _ = reply.send(Answer::Done);
                self.choice = Choice::read(&self.data);
                self.draw().await;
                if self.server.is_some() {
                    self.greet().await;
                } else {
                    self.follow().await;
                }
            }
            Said::Asked(Ask::Quit, reply) => {
                if let Some(window) = self.window.take() {
                    window.close().await;
                }
                self.tray.show(None).await;
                let _ = reply.send(Answer::Done);
                return false;
            }
        }
        true
    }

    async fn draw(&mut self) {
        self.tray.show(self.choice.icon.then_some(self.state)).await;
    }

    /// Opens the line on which the server says what it is doing.
    async fn follow(&mut self) {
        let Ok(line) = local::connect(&self.data, talk::LIVE).await else {
            return;
        };
        let (read, write) = tokio::io::split(line);
        self.lines += 1;
        self.server = Some(write);
        let (number, said) = (self.lines, self.said.clone());
        tokio::spawn(async move {
            let mut read = BufReader::new(read);
            loop {
                let live = talk::hear::<Live>(&mut read).await;
                let last = live.is_none();
                if said.send(Said::Server(number, live)).is_err() || last {
                    break;
                }
            }
        });
        self.greet().await;
    }

    async fn greet(&mut self) {
        let hello = Hello { shown: self.shown };
        if let Some(server) = &mut self.server {
            // A server that is gone is heard of on the other half of the line.
            let _ = talk::say(server, &hello).await;
        }
    }

    async fn hear(&mut self, live: Option<Live>) {
        match live {
            Some(live) if live.stopped => {
                // The person stopped it all: the window has nothing left to show.
                if let Some(window) = self.window.take() {
                    window.close().await;
                }
                self.state = State::Stopped;
            }
            Some(live) => {
                self.state = State::On {
                    working: live.working,
                    waiting: live.waiting,
                };
            }
            None => {
                self.server = None;
                self.state = State::Stopped;
            }
        }
        self.draw().await;
    }

    async fn pick(&mut self, pick: Pick) {
        if pick == Pick::Stop && !self.state.busy() {
            if let Err(error) = self.program.stop().await {
                tracing::warn!(%error, "could not stop");
            }
            return;
        }
        if self.state == State::Stopped
            && let Err(error) = self.on_its_thread(P::start).await
        {
            tracing::warn!(%error, "could not start");
            return;
        }
        let route = pick.route();
        if !self.open_window(route).await
            && let Err(error) = self
                .on_its_thread(move |program| {
                    let address = program.link()? + route;
                    Ok(program::open_in_browser(&address)?)
                })
                .await
        {
            tracing::warn!(%error, "could not open it");
        }
    }

    /// Runs what waits for the system on a thread where waiting stops nothing else.
    async fn on_its_thread<T: Send + 'static>(
        &self,
        work: impl FnOnce(&P) -> Result<T, Failed> + Send + 'static,
    ) -> Result<T, Failed> {
        let program = Arc::clone(&self.program);
        tokio::task::spawn_blocking(move || work(&program)).await?
    }

    /// Shows the window at `route`. `false` when it is the usual browser that is to show it.
    async fn open_window(&mut self, route: &str) -> bool {
        if !self.choice.window || !program::has_screen() {
            return false;
        }
        if let Some(window) = &self.window
            && window.front(route).await
        {
            return true;
        }
        let Some(browser) = program::browser(None) else {
            return false;
        };
        let address = match self.on_its_thread(P::link).await {
            Ok(link) => link,
            Err(error) => {
                tracing::warn!(%error, "no link to open it with");
                return false;
            }
        };
        let explain = route.is_empty() && choice::to_tell(&self.data);
        let route = if explain { "#/janela" } else { route };
        let Some(window) = Window::open(&browser, &self.data, &(address + route)).await else {
            return false;
        };
        if explain {
            choice::was_told(&self.data);
        }
        self.window = Some(window);
        true
    }
}
