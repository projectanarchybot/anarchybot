//! The socket of the browser of a conversation, apart from the one of the conversations: pictures
//! go out as binary frames, a few at a time and never queued, and what the person does comes in.
//! What they type is passed on to the page and nothing else.

use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use anarchy_browser::{Area, Did, Frame, Input, Replay, Seen, Size, Step, TabSeen, View, Viewer};
use anarchy_core::{Who, bot_of_profile};
use anarchy_engine::Deed;
use anarchy_store::{AgentId, BrowserId, ConversationId, TaughtId};
use axum::extract::ws::{Message, WebSocket};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use tokio::time::{Instant, interval_at, sleep_until};
use tokio_util::sync::CancellationToken;

use crate::{App, roles, wire};

/// A line on which a picture takes longer than this to be shown has room for one more on its way.
const FAR: Duration = Duration::from_millis(80);
/// Slower than this gets smaller pictures of what moves, and faster than `FAST`, large ones again.
const SLOW: Duration = Duration::from_millis(100);
const FAST: Duration = Duration::from_millis(60);
/// Smaller pictures also take less time: what was chosen is kept for a while.
const KEPT_FOR: Duration = Duration::from_secs(5);
/// How long a page is still before one clear picture of it is taken.
const STILL: Duration = Duration::from_millis(200);

/// Who is watching, by the browser they signed in with, to stop them when its session ends.
#[derive(Default)]
pub(crate) struct Viewers(Mutex<HashMap<BrowserId, CancellationToken>>);

impl Viewers {
    fn of(&self, browser: &BrowserId) -> CancellationToken {
        // Nothing done under this lock can panic halfway.
        let mut watching = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        watching.entry(browser.clone()).or_default().clone()
    }

    pub(crate) fn end_browser(&self, browser: &BrowserId) {
        let mut watching = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(stop) = watching.remove(browser) {
            stop.cancel();
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub(crate) enum Command {
    /// The size the picture is looked at in.
    Size(Size),
    /// The last picture is on the screen.
    Shown,
    Take,
    Give,
    Go {
        url: String,
    },
    Back,
    Forward,
    Reload,
    /// Asks for the page as text.
    Read,
    /// Asks for what is selected in the page.
    Copy,
    NewTab,
    SwitchTab {
        id: String,
    },
    CloseTab {
        id: String,
    },
    /// Fetches everything at the site shown, advertising included, or no longer.
    Whole {
        on: bool,
    },
    /// Begins to note what the person does, to be repeated.
    Teach,
    /// Ends it: kept under a name, or thrown away without one.
    Taught {
        name: Option<String>,
    },
    /// Repeats what the person taught the bot.
    Repeat {
        id: TaughtId,
    },
    StopRepeat,
    Forget {
        id: TaughtId,
    },
    /// The answer to what a repeating waits a yes for.
    Allow {
        yes: bool,
    },
    Input {
        input: Input,
    },
}

#[derive(Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum Told<'a> {
    State {
        agent_id: Option<&'a str>,
        url: &'a str,
        title: &'a str,
        can_back: bool,
        can_forward: bool,
        loading: bool,
        held: bool,
        open: bool,
        width: u32,
        height: u32,
        mark: Option<Area>,
        log: Vec<Line<'a>>,
        tabs: &'a [TabSeen],
        whole: bool,
        replay: Option<&'a Replay>,
    },
    /// What was noted of what is being shown. None once it ends.
    Teaching {
        steps: Option<&'a [Step]>,
    },
    /// What the person taught the bot of this page.
    Learned {
        agent_id: &'a str,
        learned: Vec<Learnt>,
    },
    Copied {
        text: String,
    },
    TooManyTabs,
    Text {
        text: String,
    },
    NotAddress,
    /// The role of who asked does not allow it.
    Refused,
}

#[derive(Serialize)]
struct Learnt {
    id: TaughtId,
    name: String,
    steps: Vec<Step>,
}

fn teaching(viewer: &Viewer) -> Message {
    let steps = viewer.lesson();
    Message::Text(wire::frame(&Told::Teaching { steps }))
}

/// What the person taught a bot, to be listed.
async fn learned(app: &App, agent: &AgentId, who: &Who) -> Option<Message> {
    let taught = app.core.taught(who.person.clone(), agent.clone()).await;
    let taught = taught
        .inspect_err(|error| tracing::warn!(%error, "could not read what was taught"))
        .ok()?;
    let learned = taught
        .into_iter()
        .map(|(one, steps)| Learnt {
            id: one.id,
            name: one.name,
            steps,
        })
        .collect();
    let agent_id = &agent.to_string();
    let told = Told::Learned { agent_id, learned };
    Some(Message::Text(wire::frame(&told)))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Line<'a> {
    deed: Deed,
    on: &'a str,
    ok: Option<bool>,
    after_ms: u128,
}

impl<'a> From<&'a Did> for Line<'a> {
    fn from(did: &'a Did) -> Self {
        Self {
            deed: did.deed,
            on: &did.on,
            ok: did.ok,
            after_ms: did.after.as_millis(),
        }
    }
}

fn state(view: &View) -> Message {
    Message::Text(wire::frame(&Told::State {
        agent_id: view.agent.as_deref().map(bot_of_profile),
        url: &view.place.url,
        title: &view.place.title,
        can_back: view.place.back,
        can_forward: view.place.forward,
        loading: view.loading,
        held: view.held,
        open: view.open,
        width: view.size.width,
        height: view.size.height,
        mark: view.mark,
        log: view.log.iter().map(Line::from).collect(),
        tabs: &view.tabs,
        whole: view.whole,
        replay: view.replay.as_ref(),
    }))
}

/// The pictures on their way to the screen, and the newest one that came meanwhile. A slow screen
/// never piles them up.
#[derive(Default)]
struct Pictures {
    /// When each one not yet shown was sent, the oldest first.
    sent: VecDeque<Instant>,
    /// Those sent that the browser was not told of yet: until it is, it takes no more.
    owed: VecDeque<Arc<Frame>>,
    next: Option<Arc<Frame>>,
    /// How long one takes to be shown, evened out.
    takes: Duration,
    /// Whether what moves is pictured smaller, and since when.
    light: bool,
    since: Option<Instant>,
    /// When the page last changed, while no clear picture followed.
    moved: Option<Instant>,
    /// When the last clear one was taken, which is not a change of the page.
    cleared: Option<Instant>,
}

impl Pictures {
    fn room(&self) -> usize {
        if self.takes > FAR { 3 } else { 2 }
    }

    /// What to send now, if anything.
    fn came(&mut self, viewer: &Viewer, frame: Arc<Frame>) -> Option<Message> {
        if self.cleared.is_none_or(|at| at.elapsed() > STILL / 2) {
            self.moved = Some(Instant::now());
        }
        if self.sent.len() >= self.room() {
            if let Some(dropped) = self.next.replace(frame) {
                viewer.received(&dropped);
            }
            return None;
        }
        Some(self.send(viewer, frame))
    }

    fn send(&mut self, viewer: &Viewer, frame: Arc<Frame>) -> Message {
        let message = Message::Binary(frame.jpeg.clone());
        self.sent.push_back(Instant::now());
        if self.sent.len() < self.room() {
            viewer.received(&frame);
        } else {
            self.owed.push_back(frame);
        }
        message
    }

    async fn shown(&mut self, viewer: &Viewer) -> Option<Message> {
        if let Some(at) = self.sent.pop_front() {
            let took = at.elapsed();
            self.takes = match self.takes.is_zero() {
                true => took,
                false => (self.takes * 3 + took) / 4,
            };
        }
        if let Some(owed) = self.owed.pop_front() {
            viewer.received(&owed);
        }
        let light = if self.light {
            self.takes >= FAST
        } else {
            self.takes > SLOW
        };
        if light != self.light && self.since.is_none_or(|at| at.elapsed() > KEPT_FOR) {
            self.light = light;
            self.since = Some(Instant::now());
            if let Err(error) = viewer.lighter(light).await {
                tracing::debug!(%error, "could not change the pictures");
            }
        }
        eprintln!(
            "PROBE {} shown sent={} owed={} next={} takes={:?} light={}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|at| at.as_millis() % 1_000_000)
                .unwrap_or_default(),
            self.sent.len(),
            self.owed.len(),
            self.next.is_some(),
            self.takes,
            self.light
        );
        let next = self.next.take()?;
        Some(self.send(viewer, next))
    }

    /// When a clear picture of a still page is due, if one is.
    fn due(&self) -> Option<Instant> {
        self.moved.filter(|_| self.light).map(|at| at + STILL)
    }

    /// The clear picture, or none while others are still on their way.
    async fn clear(&mut self, viewer: &Viewer) -> Option<Message> {
        if self.sent.len() >= self.room() || self.next.is_some() {
            self.moved = Some(Instant::now());
            return None;
        }
        self.moved = None;
        eprintln!(
            "PROBE {} sharp asked sent={} owed={}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|at| at.as_millis() % 1_000_000)
                .unwrap_or_default(),
            self.sent.len(),
            self.owed.len()
        );
        let jpeg = viewer.sharp().await.ok()??;
        eprintln!(
            "PROBE {} sharp {}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|at| at.as_millis() % 1_000_000)
                .unwrap_or_default(),
            jpeg.len()
        );
        self.cleared = Some(Instant::now());
        self.sent.push_back(Instant::now());
        Some(Message::Binary(jpeg))
    }
}

/// Whose browser the window shows, to hide from who takes part the one of somebody else: with it
/// they would act as that person. Who only looks sees what the conversation shows.
#[derive(Default)]
struct Shows {
    profile: Option<String>,
    another: bool,
    /// The bot of a page the person may see, whose learning is listed.
    bot: Option<AgentId>,
}

impl Shows {
    /// Notes what the window now shows. True when the bot whose learning is listed changed.
    async fn note_bot(&mut self, app: &App, who: &Who, profile: Option<&str>) -> bool {
        self.note(app, who, profile).await;
        let shown = profile.filter(|_| !self.another);
        let bot = shown.and_then(|one| bot_of_profile(one).parse().ok());
        let changed = bot != self.bot;
        self.bot = bot;
        changed
    }

    async fn note(&mut self, app: &App, who: &Who, profile: Option<&str>) {
        if who.role < roles::least_in_browser(&Command::Take) || self.profile.as_deref() == profile
        {
            return;
        }
        self.another = match profile {
            // When it cannot be told whose it is, it is not shown.
            Some(profile) => !matches!(app.core.browses_as(profile, &who.person).await, Ok(true)),
            None => false,
        };
        self.profile = profile.map(str::to_owned);
    }
}

/// Does what was asked. Returns what to answer, if anything.
async fn obey(
    app: &App,
    conversation: &ConversationId,
    viewer: &mut Viewer,
    pictures: &mut Pictures,
    who: &Who,
    shows: &Shows,
    command: Command,
) -> Option<Message> {
    if shows.another {
        match command {
            // What the screen says by itself is left unanswered.
            Command::Size(_) => return None,
            Command::Shown | Command::Give => {}
            _ => return Some(Message::Text(wire::frame(&Told::Refused))),
        }
    }
    if who.role < roles::least_in_browser(&command) {
        return Some(Message::Text(wire::frame(&Told::Refused)));
    }
    let agent = shows.bot.as_ref();
    let done = match command {
        Command::Size(size) => {
            viewer.resize(size).await;
            Ok(())
        }
        Command::Shown => return pictures.shown(viewer).await,
        Command::Take => {
            viewer.take_over();
            Ok(())
        }
        Command::Give => {
            if let Err(error) = app
                .core
                .give_browser_back(conversation, viewer, who.other_than_owner())
                .await
            {
                tracing::warn!(%error, "could not give the browser back");
            }
            Ok(())
        }
        Command::Go { url } => match viewer.go(&url).await {
            Ok(false) => return Some(Message::Text(wire::frame(&Told::NotAddress))),
            other => other.map(drop),
        },
        Command::Back => viewer.travel(-1).await,
        Command::Forward => viewer.travel(1).await,
        Command::Reload => viewer.reload(),
        Command::Read => match viewer.text().await {
            Ok(text) => return Some(Message::Text(wire::frame(&Told::Text { text }))),
            Err(error) => Err(error),
        },
        Command::Input { input } => {
            let noted = viewer.lesson().map(<[Step]>::len);
            let done = viewer.input(input).await;
            if viewer.lesson().map(<[Step]>::len) != noted {
                return Some(teaching(viewer));
            }
            done
        }
        Command::Teach => match viewer.teach().await {
            Ok(()) => return Some(teaching(viewer)),
            Err(error) => Err(error),
        },
        Command::Taught { name } => {
            let steps = viewer.taught().await.unwrap_or_default();
            if let (Some(name), Some(agent)) = (name, agent) {
                let person = who.person.clone();
                let kept = app.core.keep_taught(person, agent.clone(), &name, &steps);
                if let Err(error) = kept.await {
                    tracing::warn!(%error, "could not keep what was taught");
                }
                return learned(app, agent, who).await;
            }
            return Some(teaching(viewer));
        }
        Command::Repeat { id } => {
            if let Some(agent) = agent {
                let (conversation, person) = (conversation.clone(), who.person.clone());
                let repeating = app
                    .core
                    .repeat_taught(conversation, person, agent.clone(), id);
                if let Err(error) = repeating.await {
                    tracing::warn!(%error, "could not repeat");
                }
            }
            Ok(())
        }
        Command::StopRepeat => {
            viewer.stop_replay();
            Ok(())
        }
        Command::Allow { yes } => {
            viewer.answer(yes);
            Ok(())
        }
        Command::Forget { id } => {
            if let Err(error) = app.core.forget_taught(who.person.clone(), id).await {
                tracing::warn!(%error, "could not forget what was taught");
            }
            return match agent {
                Some(agent) => learned(app, agent, who).await,
                None => None,
            };
        }
        Command::Copy => match viewer.copy().await {
            Ok(text) => return Some(Message::Text(wire::frame(&Told::Copied { text }))),
            Err(error) => Err(error),
        },
        Command::NewTab => match viewer.new_tab().await {
            Ok(false) => return Some(Message::Text(wire::frame(&Told::TooManyTabs))),
            other => other.map(drop),
        },
        Command::SwitchTab { id } => viewer.switch_tab(&id).await,
        Command::CloseTab { id } => viewer.close_tab(&id).await,
        Command::Whole { on } => match viewer.site().await {
            Ok(Some(site)) => match app.core.keep_browser_whole(site, on).await {
                Ok(()) => viewer.whole_changed(),
                Err(error) => {
                    tracing::warn!(%error, "could not keep what is fetched at a site");
                    Ok(())
                }
            },
            other => other.map(drop),
        },
    };
    if let Err(error) = done {
        tracing::debug!(%error, "the browser did not do what the person asked");
    }
    None
}

pub(crate) async fn serve(
    app: Arc<App>,
    socket: WebSocket,
    mut viewer: Viewer,
    conversation: ConversationId,
    who: Who,
) {
    let ended = app.viewers.of(&who.browser);
    let (mut sink, mut stream) = socket.split();
    let mut pictures = Pictures::default();
    let mut shows = Shows::default();
    let ping_every = app.ping_every;
    let mut ping = interval_at(Instant::now() + ping_every, ping_every);
    // A browser that answers no ping is gone.
    let silence: Duration = ping_every * 5 / 2;
    let mut heard = Instant::now();
    let serving = async {
        loop {
            let mut also = None;
            let due = pictures.due();
            let message = tokio::select! {
                seen = viewer.next() => match seen {
                    Seen::View(view) => {
                        if shows.note_bot(&app, &who, view.agent.as_deref()).await
                            && let Some(bot) = &shows.bot
                        {
                            also = learned(&app, bot, &who).await;
                        }
                        Some(match shows.another {
                            true => state(&View {
                                size: view.size,
                                held: view.held,
                                ..View::default()
                            }),
                            false => state(&view),
                        })
                    }
                    Seen::Frame(frame) if shows.another => {
                        viewer.received(&frame);
                        None
                    }
                    Seen::Frame(frame) => pictures.came(&viewer, frame),
                },
                received = stream.next() => {
                    heard = Instant::now();
                    match received {
                        Some(Ok(Message::Text(text))) => match serde_json::from_str(&text) {
                            Ok(command) => {
                                obey(&app, &conversation, &mut viewer, &mut pictures, &who, &shows, command).await
                            }
                            Err(_) => break,
                        },
                        Some(Ok(Message::Ping(_) | Message::Pong(_))) => None,
                        _ => break,
                    }
                }
                () = sleep_until(due.unwrap_or_else(Instant::now)), if due.is_some() => {
                    pictures.clear(&viewer).await
                }
                _ = ping.tick() => {
                    if heard.elapsed() > silence {
                        break;
                    }
                    Some(Message::Ping(Default::default()))
                }
            };
            for message in [message, also].into_iter().flatten() {
                if sink.send(message).await.is_err() {
                    return;
                }
            }
        }
    };
    // Ended from outside, it is dropped where it is: nothing more goes in or out.
    tokio::select! {
        () = serving => {}
        () = ended.cancelled() => {}
        () = app.stop.cancelled() => {}
    }
}
