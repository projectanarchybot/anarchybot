//! The door of the extension: the browser of a person, linked by a code as a device of its own,
//! from which they give a tab to their bot. Its key opens this door and nothing else, and ending
//! the device in "Acesso" closes it.

use std::{collections::HashMap, sync::Arc, time::Instant};

use anarchy_core::{ActivityState, Ask, CoreError, Ending, Event, Shared, Tab, Wanted, Who};
use anarchy_store::{Agent, AgentId, Color, ConversationId, EntryKind, Role, Shape};
use axum::{
    extract::{
        State, WebSocketUpgrade,
        ws::{CloseFrame, Message, Utf8Bytes, WebSocket},
    },
    http::HeaderMap,
    response::Response,
};
use futures_util::{SinkExt as _, StreamExt as _, stream::SplitSink};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::{
    sync::{broadcast, mpsc, oneshot, watch},
    time::{interval_at, timeout},
};

use crate::{
    App,
    access::{self, PAIR_LASTS},
    contract,
    places::Pairing,
    record,
    session::Session,
    wire::{Doing, Payload, frame},
};

/// The biggest thing the extension sends: a page told, or a picture of it.
const LARGEST: usize = 8 * 1024 * 1024;
/// Before the key is shown, only a key or a code is.
const LARGEST_HELLO: usize = 1024;
/// What the extension has to say who it is in.
const HELLO_WITHIN: std::time::Duration = std::time::Duration::from_secs(10);
const KEY_BYTES: usize = 32;

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Said {
    Link {
        code: String,
    },
    Hello {
        key: String,
    },
    /// Gives the tab at `url`, with what is wanted of it, in the words of the person.
    Give {
        url: String,
        text: String,
    },
    /// Keeps the page for later.
    Keep {
        url: String,
        title: String,
    },
    /// Learns that the person visited the page, on a site they chose, into their list `list`.
    Learn {
        list: String,
        url: String,
        title: String,
    },
    Take {
        why: Why,
    },
    Answer {
        id: u64,
        value: Value,
    },
}

/// The contract the first thing said is of, apart from the rest of it.
#[derive(Deserialize)]
struct Greeting {
    #[serde(default = "contract::unsaid")]
    contract: u32,
}

/// Whether the extension that said `first` is older than what is still taken.
fn too_old(first: &str) -> bool {
    let said = serde_json::from_str::<Greeting>(first);
    said.is_ok_and(|said| said.contract < contract::LEAST)
}

/// Why the extension takes the tab from the bot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Why {
    /// "Take over", or the tab or the panel was closed.
    Person,
    /// The person pressed or typed in the page.
    Touched,
    /// The tab went to another page.
    Left,
}

#[derive(Debug, Serialize)]
struct Face<'a> {
    name: &'a str,
    shape: Shape,
    color: Color,
}

impl<'a> From<&'a Agent> for Face<'a> {
    fn from(agent: &'a Agent) -> Self {
        Self {
            name: &agent.profile.name,
            shape: agent.profile.shape,
            color: agent.profile.color,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
enum Failure {
    NoBot,
    /// No bot is let into the page.
    Page,
    Other,
}

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Told<'a> {
    Linked {
        key: &'a str,
    },
    /// The key or the code is not good: the extension forgets what it has.
    Refused,
    /// In, with the bot that takes a tab, when there is one.
    Ready {
        bot: Option<Face<'a>>,
    },
    Given {
        bot: Face<'a>,
        conversation: &'a ConversationId,
    },
    Doing {
        activity: Option<Doing>,
    },
    Ask {
        id: u64,
        wanted: &'a Wanted,
    },
    /// The tab is no longer the bot's.
    Ended,
    Kept,
    Failed {
        why: Failure,
    },
}

/// The tab this connection gave, and what is under way in it.
struct Held {
    tab: Arc<Tab>,
    asked: mpsc::Receiver<Ask>,
    ended: watch::Receiver<Option<Ending>>,
    conversation: ConversationId,
    agent: AgentId,
    /// The bot is at work there, and not waiting for the person.
    working: bool,
    pending: HashMap<u64, oneshot::Sender<Value>>,
    asks: u64,
}

impl From<Shared> for Held {
    fn from(shared: Shared) -> Self {
        Self {
            ended: shared.tab.ended(),
            tab: shared.tab,
            asked: shared.asked,
            conversation: shared.conversation,
            agent: shared.agent.id,
            // Until it is told otherwise: its turn is about to begin.
            working: true,
            pending: HashMap::new(),
            asks: 0,
        }
    }
}

/// What happens to the tab of a connection.
enum Moved {
    Asked(u64, Wanted),
    Ended(Ending),
}

/// The next thing asked of the tab of this connection, or its end. Never, without one.
async fn tab_moved(held: &mut Option<Held>) -> Moved {
    let Some(held) = held else {
        return std::future::pending().await;
    };
    tokio::select! {
        biased;
        ended = held.ended.wait_for(Option::is_some) => {
            let why = ended.ok().and_then(|why| *why);
            Moved::Ended(why.unwrap_or(Ending::Person))
        }
        Some(ask) = held.asked.recv() => {
            held.asks += 1;
            held.pending.insert(held.asks, ask.reply);
            Moved::Asked(held.asks, ask.wanted)
        }
    }
}

/// Lets go of a tab. Taking it from a bot at work stops it; one that only went elsewhere is told
/// so by its tool, and goes on.
async fn release(app: &App, held: Option<Held>, why: Ending) {
    let Some(held) = held else { return };
    held.tab.end(why);
    if why == Ending::Person
        && held.working
        && let Err(error) = app.core.stop(held.conversation, held.agent).await
    {
        tracing::warn!(%error, "could not stop a bot whose tab was taken back");
    }
}

impl Session {
    /// The code to type in the extension, with the address the person is at.
    pub(crate) fn link_extension(&self, request: u64) {
        let code = self
            .app
            .access
            .pair_extension(self.who.person.clone(), Instant::now());
        let paired = code.map(|code| {
            Some(Payload::Pairing(Pairing {
                code,
                seconds: PAIR_LASTS.as_secs(),
                url: Some(self.at.origin.clone()),
            }))
        });
        self.answer(request, paired.map_err(|_| CoreError::Crypto.into()));
    }
}

pub(crate) async fn socket(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Response {
    let tracked = app.tasks.token();
    upgrade
        .max_message_size(LARGEST)
        .max_frame_size(LARGEST)
        .on_upgrade(move |socket| async move {
            let stop = app.stop.clone();
            stop.run_until_cancelled(serve(app, socket, access::described(&headers)))
                .await;
            drop(tracked);
        })
}

type Sink = SplitSink<WebSocket, Message>;

async fn tell(sink: &mut Sink, told: &Told<'_>) -> bool {
    sink.send(Message::Text(frame(told))).await.is_ok()
}

/// Who the first thing said shows this to be. A code makes a new device.
async fn entered(app: &App, sink: &mut Sink, first: &str, described: String) -> Option<Who> {
    let said = (first.len() <= LARGEST_HELLO)
        .then(|| serde_json::from_str(first).ok())
        .flatten();
    let key = match said? {
        Said::Hello { key } => key,
        Said::Link { code } => {
            let person = app.access.link_extension(&code, Instant::now()).ok()?;
            let key = access::random_hex::<KEY_BYTES>().ok()?;
            let added = app
                .core
                .add_extension(access::hash(&key), described.clone(), person.clone())
                .await;
            let (kind, browser) = (EntryKind::Entered, added.ok()?);
            record::entered(app, kind, person, browser, described, "").await;
            if !tell(sink, &Told::Linked { key: &key }).await {
                return None;
            }
            key
        }
        _ => return None,
    };
    let who = app.core.extension(access::hash(&key)).await.ok()??;
    // Whoever only reads, or is a guest of one group, has no bot to give a browser to.
    (who.role >= Role::Member).then_some(who)
}

async fn serve(app: Arc<App>, socket: WebSocket, described: String) {
    let (mut sink, mut stream) = socket.split();
    let first = timeout(HELLO_WITHIN, stream.next()).await;
    let Ok(Some(Ok(Message::Text(first)))) = first else {
        return;
    };
    // Not told `refused`, after which it would forget its key: it is still linked once it is new.
    if too_old(&first) {
        let close = CloseFrame {
            code: contract::TOO_OLD,
            reason: Utf8Bytes::default(),
        };
        let _ = sink.send(Message::Close(Some(close))).await;
        return;
    }
    let Some(who) = entered(&app, &mut sink, &first, described).await else {
        tell(&mut sink, &Told::Refused).await;
        return;
    };
    // Cancelled when the device is ended, its person removed or their role changed.
    let ended = app.viewers.of(&who.browser);
    let bot = app.core.bot_for(&who.person).await.ok().flatten();
    let bot = bot.as_ref().map(Face::from);
    if !tell(&mut sink, &Told::Ready { bot }).await {
        return;
    }
    let mut events = app.core.watch();
    let mut held: Option<Held> = None;
    let every = app.ping_every;
    let mut ping = interval_at(tokio::time::Instant::now() + every, every);
    // A browser that answers no ping is gone.
    let silence = every * 5 / 2;
    let mut heard = Instant::now();
    loop {
        let told = tokio::select! {
            received = stream.next() => {
                heard = Instant::now();
                match received {
                    Some(Ok(Message::Text(text))) => match serde_json::from_str(&text) {
                        Ok(said) => obey(&app, &who, &mut sink, &mut held, said).await,
                        Err(_) => break,
                    },
                    Some(Ok(Message::Ping(_) | Message::Pong(_))) => true,
                    _ => break,
                }
            }
            moved = tab_moved(&mut held) => match moved {
                Moved::Asked(id, wanted) => {
                    tell(&mut sink, &Told::Ask { id, wanted: &wanted }).await
                }
                Moved::Ended(why) => {
                    release(&app, held.take(), why).await;
                    tell(&mut sink, &Told::Ended).await
                }
            },
            event = events.recv() => match event {
                Ok(event) => follow(&mut sink, &mut held, event).await,
                Err(broadcast::error::RecvError::Lagged(_)) => true,
                Err(broadcast::error::RecvError::Closed) => break,
            },
            () = ended.cancelled() => {
                tell(&mut sink, &Told::Refused).await;
                break;
            }
            _ = ping.tick() => {
                let alive = heard.elapsed() <= silence;
                alive && sink.send(Message::Ping(Vec::new().into())).await.is_ok()
            }
        };
        if !told {
            break;
        }
    }
    // Closing the panel or the browser takes the tab back at once.
    release(&app, held, Ending::Person).await;
}

/// Does what the extension says. `false` ends the connection.
async fn obey(app: &App, who: &Who, sink: &mut Sink, held: &mut Option<Held>, said: Said) -> bool {
    match said {
        Said::Give { url, text } => {
            // The one given before is let go as it is replaced.
            release(app, held.take(), Ending::Person).await;
            let (person, device) = (who.person.clone(), who.browser.to_string());
            match app.core.give_tab(person, device, url, text).await {
                Ok(Some(shared)) => {
                    let given = Told::Given {
                        bot: Face::from(&shared.agent),
                        conversation: &shared.conversation,
                    };
                    let told = tell(sink, &given).await;
                    *held = Some(Held::from(shared));
                    told
                }
                Ok(None) => tell(sink, &failed(Failure::NoBot)).await,
                Err(error) => tell(sink, &failed(failure(&error))).await,
            }
        }
        Said::Keep { url, title } => {
            match app.core.save_page(who.person.clone(), url, &title).await {
                Ok(()) => tell(sink, &Told::Kept).await,
                Err(error) => tell(sink, &failed(failure(&error))).await,
            }
        }
        Said::Learn { list, url, title } => {
            let learned = app.core.learn_page(who.person.clone(), list, url, &title);
            match learned.await {
                Ok(()) => tell(sink, &Told::Kept).await,
                Err(error) => tell(sink, &failed(failure(&error))).await,
            }
        }
        // Its end is then told as any other.
        Said::Take { why } => {
            if let Some(held) = held {
                match why {
                    // Pressed while the bot waits for the person, it is the person's part.
                    Why::Touched if !held.working => {}
                    Why::Left => held.tab.end(Ending::Left),
                    Why::Person | Why::Touched => held.tab.end(Ending::Person),
                }
            }
            true
        }
        Said::Answer { id, value } => {
            let reply = held.as_mut().and_then(|held| held.pending.remove(&id));
            if let Some(reply) = reply {
                // One given up on is no longer waited for.
                let _ = reply.send(value);
            }
            true
        }
        Said::Link { .. } | Said::Hello { .. } => false,
    }
}

fn failed(why: Failure) -> Told<'static> {
    Told::Failed { why }
}

fn failure(error: &CoreError) -> Failure {
    match error {
        CoreError::Invalid(_) => Failure::Page,
        error => {
            tracing::warn!(%error, "could not do what the extension asked");
            Failure::Other
        }
    }
}

/// Tells the panel what the bot of its tab is doing.
async fn follow(sink: &mut Sink, held: &mut Option<Held>, event: Event) -> bool {
    let Event::Activities {
        conversation_id,
        activities,
        ..
    } = event
    else {
        return true;
    };
    let Some(held) = held
        .as_mut()
        .filter(|held| held.conversation == conversation_id)
    else {
        return true;
    };
    let activity = activities
        .into_iter()
        .find(|one| one.agent_id == held.agent);
    held.working = activity
        .as_ref()
        .is_some_and(|one| matches!(one.state, ActivityState::Working { .. }));
    let activity = activity.map(Doing::from);
    tell(sink, &Told::Doing { activity }).await
}

#[cfg(test)]
mod tests {
    use super::too_old;

    #[test]
    fn only_an_extension_of_a_contract_no_longer_taken_is_too_old() {
        assert!(too_old(r#"{"type":"hello","key":"k","contract":0}"#));
        assert!(!too_old(r#"{"type":"hello","key":"k"}"#));
        assert!(!too_old(r#"{"type":"link","code":"c","contract":1}"#));
    }
}
