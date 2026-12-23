//! The call a tab is in: what is told of it goes out as frames, and the sound of its microphone
//! comes in as binary ones. The sound is heard and forgotten, never kept nor written to the log.

use std::sync::Arc;

use anarchy_core::{CallControl, CallNews, CallState, Caller, CoreError, HEARD_RATE};
use anarchy_store::CallId;
use axum::body::Bytes;
use serde::Serialize;
use tokio::{sync::mpsc, time::Instant};
use tokio_util::sync::{CancellationToken, DropGuard};

use crate::{
    hub::Sender,
    session::Session,
    wire::{Command, Payload, frame},
};

/// The first byte of a binary frame says what the rest is.
const MICROPHONE: u8 = 1;
const SPEECH: u8 = 2;
/// A quarter of a second of microphone, far more than a frame of the page holds.
const LARGEST_FRAME: usize = 8 * 1024;
/// Bytes of sound a second, twice what a microphone makes.
const PACE: f64 = 4.0 * HEARD_RATE as f64;

/// The call a tab is in. Dropped, its news are let go of, and the call waits for another line.
pub(crate) struct Held {
    id: CallId,
    _line: DropGuard,
    /// Bytes of sound that may still be taken now.
    allowed: f64,
    taken_at: Instant,
}

#[derive(Serialize)]
#[serde(tag = "type", rename = "call", rename_all = "camelCase")]
struct Told<'a> {
    call_id: &'a CallId,
    #[serde(flatten)]
    news: News,
}

#[derive(Serialize)]
#[serde(
    tag = "news",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum News {
    State { state: &'static str },
    Heard { text: String, done: bool },
    Sentence { number: u32, text: String },
    Shown { markdown: String },
    Hush,
    EndingSoon { minutes: u64 },
    Ended { why: &'static str },
}

impl Session {
    pub(crate) async fn in_call(&mut self, command: Command) -> Result<Option<Payload>, CoreError> {
        let app = Arc::clone(&self.app);
        let core = &app.core;
        let holder = self.who.browser.clone();
        let (id, control) = match command {
            Command::CallStart {
                conversation_id,
                language,
            } => {
                let caller = Caller {
                    person: self.who.person.clone(),
                    holder,
                    by: self.who.other_than_owner(),
                    language,
                };
                let (id, news) = core.start_call(conversation_id, caller).await?;
                self.hold(id.clone(), news);
                return Ok(Some(Payload::CallId(id)));
            }
            Command::CallBack { call_id } => {
                let news = core.return_to_call(&call_id, &holder).await?;
                self.hold(call_id, news);
                return Ok(None);
            }
            Command::CallHangUp { call_id } => (call_id, CallControl::HangUp),
            Command::CallPlayed {
                call_id,
                sentence,
                done,
            } => (call_id, CallControl::Played { sentence, done }),
            Command::CallCardShown {
                call_id,
                approval_id,
            } => (call_id, CallControl::CardShown(approval_id)),
            _ => return Ok(None),
        };
        core.control_call(&id, &holder, control).await?;
        Ok(None)
    }

    fn hold(&mut self, id: CallId, news: mpsc::Receiver<CallNews>) {
        let line = CancellationToken::new();
        let told = tell(self.tab.sender(), id.clone(), news);
        self.app.spawn({
            let line = line.clone();
            async move {
                line.run_until_cancelled(told).await;
            }
        });
        self.call = Some(Held {
            id,
            _line: line.drop_guard(),
            allowed: PACE,
            taken_at: Instant::now(),
        });
    }

    /// Takes a frame of the microphone. `false` for one no page of ours sends.
    pub(crate) fn sound(&mut self, frame: Bytes) -> bool {
        let Some((&MICROPHONE, sound)) = frame.split_first() else {
            return false;
        };
        if sound.len() > LARGEST_FRAME {
            return false;
        }
        // One sent after the call ended, or too fast, is dropped.
        if let Some(held) = &mut self.call {
            let now = Instant::now();
            let since = now.duration_since(held.taken_at).as_secs_f64();
            held.allowed = PACE.min(held.allowed + since * PACE);
            held.taken_at = now;
            let bytes = f64::from(u32::try_from(sound.len()).unwrap_or(u32::MAX));
            if held.allowed >= bytes {
                held.allowed -= bytes;
                self.app.core.hear_in_call(&held.id, sound.to_vec());
            }
        }
        true
    }
}

async fn tell(tab: Sender, id: CallId, mut news: mpsc::Receiver<CallNews>) {
    while let Some(next) = news.recv().await {
        let news = match next {
            CallNews::Sound(sound) => {
                let mut frame = Vec::with_capacity(sound.len() + 1);
                frame.push(SPEECH);
                frame.extend(sound);
                tab.sound(frame);
                continue;
            }
            CallNews::State(state) => News::State {
                state: state_name(state),
            },
            CallNews::Heard { text, done } => News::Heard { text, done },
            CallNews::Sentence { number, text } => News::Sentence { number, text },
            CallNews::Shown(markdown) => News::Shown { markdown },
            CallNews::Hush => News::Hush,
            CallNews::EndingSoon { minutes } => News::EndingSoon { minutes },
            CallNews::Ended(end) => News::Ended { why: end.name() },
        };
        tab.send(frame(&Told { call_id: &id, news }));
    }
}

fn state_name(state: CallState) -> &'static str {
    match state {
        CallState::Calling => "calling",
        CallState::Listening => "listening",
        CallState::Thinking => "thinking",
        CallState::Speaking => "speaking",
        CallState::Asking => "asking",
        CallState::OnHold => "onHold",
    }
}
