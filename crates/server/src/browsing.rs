//! The socket of the browser of a conversation, apart from the one of the conversations: pictures
//! go out as binary frames, one at a time, and what the person does comes in. What they type is
//! passed on to the page and nothing else.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use anarchy_browser::{Area, Did, Frame, Input, Seen, Size, View, Viewer};
use anarchy_core::{Who, bot_of_profile};
use anarchy_engine::Deed;
use anarchy_store::{BrowserId, ConversationId};
use axum::extract::ws::{Message, WebSocket};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use tokio::time::{Instant, interval_at};
use tokio_util::sync::CancellationToken;

use crate::{App, roles, wire};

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
    },
    Text {
        text: String,
    },
    NotAddress,
    /// The role of who asked does not allow it.
    Refused,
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
    }))
}

/// The picture on its way to the screen, and the newest one that came meanwhile. A slow screen
/// never piles them up.
#[derive(Default)]
struct Pictures {
    on_the_way: Option<Arc<Frame>>,
    next: Option<Arc<Frame>>,
}

impl Pictures {
    /// What to send now, if anything.
    fn came(&mut self, viewer: &Viewer, frame: Arc<Frame>) -> Option<Message> {
        if self.on_the_way.is_some() {
            if let Some(dropped) = self.next.replace(frame) {
                viewer.received(&dropped);
            }
            return None;
        }
        let message = Message::Binary(frame.jpeg.clone());
        self.on_the_way = Some(frame);
        Some(message)
    }

    fn shown(&mut self, viewer: &Viewer) -> Option<Message> {
        if let Some(shown) = self.on_the_way.take() {
            viewer.received(&shown);
        }
        let next = self.next.take()?;
        self.came(viewer, next)
    }
}

/// Whose browser the window shows, to hide from who takes part the one of somebody else: with it
/// they would act as that person. Who only looks sees what the conversation shows.
#[derive(Default)]
struct Shows {
    profile: Option<String>,
    another: bool,
}

impl Shows {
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
    another: bool,
    command: Command,
) -> Option<Message> {
    if another {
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
    let done = match command {
        Command::Size(size) => {
            viewer.resize(size).await;
            Ok(())
        }
        Command::Shown => return pictures.shown(viewer),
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
        Command::Input { input } => viewer.input(input).await,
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
            let message = tokio::select! {
                seen = viewer.next() => match seen {
                    Seen::View(view) => {
                        shows.note(&app, &who, view.agent.as_deref()).await;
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
                                let another = shows.another;
                                obey(&app, &conversation, &mut viewer, &mut pictures, &who, another, command).await
                            }
                            Err(_) => break,
                        },
                        Some(Ok(Message::Ping(_) | Message::Pong(_))) => None,
                        _ => break,
                    }
                }
                _ = ping.tick() => {
                    if heard.elapsed() > silence {
                        break;
                    }
                    Some(Message::Ping(Default::default()))
                }
            };
            if let Some(message) = message
                && sink.send(message).await.is_err()
            {
                break;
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
