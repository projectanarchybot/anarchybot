//! One tab on the socket: a task writes what the hub hands over, and another reads what the tab
//! asks and does it, one thing at a time.

use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use anarchy_core::Who;
use anarchy_store::{ConversationId, counting};
use axum::{
    body::Bytes,
    extract::ws::{CloseFrame, Message, Utf8Bytes, WebSocket, close_code},
};
use futures_util::{
    SinkExt, StreamExt,
    stream::{SplitSink, SplitStream},
};
use serde::Deserialize;
use tokio::{
    sync::mpsc,
    time::{Instant, interval_at, timeout},
};
use tokio_util::sync::CancellationToken;

use crate::{
    App,
    access::Place,
    contract,
    hub::{Inbox, Out, Tab},
    session::Session,
    wire::{Command, Numbered, Request},
};

/// Frames written together before the socket is flushed.
const BATCH: usize = 64;
/// How long a new connection has to say where it stands.
const START_WITHIN: Duration = Duration::from_secs(10);
/// How long the last frames have to leave.
const GOODBYE: Duration = Duration::from_secs(1);
/// A request of a tab that takes this long goes to the log.
const SLOW: Duration = Duration::from_millis(500);

#[derive(Deserialize)]
struct Kind<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
}

pub(crate) async fn serve(
    app: Arc<App>,
    socket: WebSocket,
    tab: Tab,
    inbox: Inbox,
    who: Who,
    at: Place,
) {
    let (sink, stream) = socket.split();
    let Inbox {
        out,
        unread,
        gone,
        stale,
    } = inbox;
    let ping_every = app.ping_every;
    // Time for two pings to be answered, and a little more.
    let tab_is_gone_after = ping_every * 5 / 2;
    let writer = tokio::spawn(write(sink, out, unread, gone.clone(), ping_every));
    let stream = Incoming {
        stream,
        silence: tab_is_gone_after,
    };
    let mut session = Session::new(app, tab, who, at);
    let code = read(&mut session, stream, stale, &gone).await;
    session.close(code);
    drop(session);
    let _ = timeout(GOODBYE, writer).await;
    gone.cancel();
}

async fn write(
    mut sink: SplitSink<WebSocket, Message>,
    mut out: mpsc::UnboundedReceiver<Out>,
    unread: Arc<AtomicUsize>,
    gone: CancellationToken,
    ping_every: Duration,
) {
    let writing = async {
        let mut ping = interval_at(Instant::now() + ping_every, ping_every);
        let mut batch = Vec::with_capacity(BATCH);
        loop {
            tokio::select! {
                count = out.recv_many(&mut batch, BATCH) => if count == 0 {
                    break;
                },
                _ = ping.tick() => {
                    sink.send(Message::Ping(Bytes::new())).await?;
                    continue;
                }
            }
            for next in batch.drain(..) {
                match next {
                    Out::Frame(frame) => {
                        unread.fetch_sub(frame.len(), Ordering::Relaxed);
                        sink.feed(Message::Text(frame)).await?;
                    }
                    Out::Sound(sound) => {
                        unread.fetch_sub(sound.len(), Ordering::Relaxed);
                        sink.feed(Message::Binary(sound.into())).await?;
                    }
                    Out::Close(code) => {
                        let reason = Utf8Bytes::default();
                        let goodbye = code.map(|code| CloseFrame { code, reason });
                        return sink.send(Message::Close(goodbye)).await;
                    }
                }
            }
            sink.flush().await?;
        }
        sink.close().await
    };
    tokio::select! {
        () = gone.cancelled() => {}
        // Failing means the connection fell, which the reader learns below.
        _ = writing => {}
    }
    gone.cancel();
}

/// Does what the tab asks until the connection ends. Returns why the server ends it.
///
/// Only waiting for the tab is ever cut short: what was asked is done to the end, even when the
/// connection falls meanwhile.
async fn read(
    session: &mut Session,
    mut incoming: Incoming,
    mut stale: mpsc::UnboundedReceiver<ConversationId>,
    gone: &CancellationToken,
) -> Option<u16> {
    let first = tokio::select! {
        () = gone.cancelled() => return None,
        first = timeout(START_WITHIN, incoming.next()) => first,
    };
    let Ok(first) = first else {
        return Some(close_code::POLICY);
    };
    let text = match first {
        Ok(Said::Text(text)) => text,
        Ok(Said::Sound(_)) => return Some(close_code::POLICY),
        Err(code) => return code,
    };
    let Ok(Command::Start {
        run,
        open,
        project_id,
        zone,
        contract,
    }) = serde_json::from_str(&text)
    else {
        return Some(close_code::POLICY);
    };
    if contract < contract::LEAST {
        return Some(contract::TOO_OLD);
    }
    if !session.start(run, open, project_id, zone).await {
        return Some(close_code::ERROR);
    }
    loop {
        let next = tokio::select! {
            // A session that was ended has nothing more done for it.
            biased;
            () = gone.cancelled() => return None,
            Some(first) = stale.recv() => {
                let mut outdated = vec![first];
                while let Ok(another) = stale.try_recv() {
                    if !outdated.contains(&another) {
                        outdated.push(another);
                    }
                }
                if !session.refresh(&outdated).await {
                    return Some(close_code::ERROR);
                }
                continue;
            }
            next = incoming.next() => next,
        };
        let text = match next {
            Ok(Said::Text(text)) => text,
            Ok(Said::Sound(sound)) => {
                if !session.sound(sound) {
                    return Some(close_code::POLICY);
                }
                continue;
            }
            Err(code) => return code,
        };
        let Ok(Request { request, command }) = serde_json::from_str(&text) else {
            // One with a number is answered: a tab that is cut would only send it again.
            let Ok(Numbered { request }) = serde_json::from_str(&text) else {
                return Some(close_code::POLICY);
            };
            session.refuse_unknown(request);
            continue;
        };
        if matches!(command, Command::Start { .. }) {
            return Some(close_code::POLICY);
        }
        let began = Instant::now();
        let ((), questions) = counting(session.handle(request, command)).await;
        let took = began.elapsed();
        if took >= SLOW {
            // Only what it was, since the rest is what the person wrote.
            let kind = serde_json::from_str(&text).map_or("", |Kind { kind }| kind);
            tracing::warn!(kind, ?took, questions, "a request of a tab took long");
        }
    }
}

/// A frame with something in it.
enum Said {
    Text(Utf8Bytes),
    /// What a microphone takes, in a call.
    Sound(Bytes),
}

struct Incoming {
    stream: SplitStream<WebSocket>,
    /// A tab that says nothing for this long, not even to answer a ping, is gone.
    silence: Duration,
}

impl Incoming {
    /// The next frame with something in it, or why there will be none.
    async fn next(&mut self) -> Result<Said, Option<u16>> {
        loop {
            // Pings and pongs count as signs of life.
            match timeout(self.silence, self.stream.next()).await {
                Ok(Some(Ok(Message::Text(text)))) => return Ok(Said::Text(text)),
                Ok(Some(Ok(Message::Binary(sound)))) => return Ok(Said::Sound(sound)),
                Ok(Some(Ok(Message::Ping(_) | Message::Pong(_)))) => {}
                Ok(Some(Ok(Message::Close(_))) | None) => return Err(None),
                // A frame too big or out of the protocol.
                Ok(Some(Err(_))) => return Err(Some(close_code::POLICY)),
                Err(_) => return Err(None),
            }
        }
    }
}
