//! The call a tab is in: what is told of it goes out as frames, and the sound of its microphone
//! comes in as binary ones. The sound is heard and forgotten, never kept nor written to the log.

use std::sync::Arc;

use anarchy_core::{
    CallControl, CallGuest, CallNews, CallState, Caller, CoreError, HEARD_RATE, SpokenLanguage,
};
use anarchy_store::{AgentId, CallId};
use axum::body::Bytes;
use serde::Serialize;
use tokio::{sync::mpsc, time::Instant};
use tokio_util::sync::{CancellationToken, DropGuard};

use crate::{
    hub::Sender,
    session::Session,
    wire::{CallCommand, Payload, frame},
};

/// The first byte of a binary frame says what the rest is.
const MICROPHONE: u8 = 1;
const SPEECH: u8 = 2;
/// What the person shows, a JPEG; nothing after it ends the showing.
const PICTURE: u8 = 3;
/// The biggest picture a page sends, which it makes small first.
const LARGEST_PICTURE: usize = 400 * 1024;
const JPEG: [u8; 3] = [0xFF, 0xD8, 0xFF];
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
    State {
        state: &'static str,
    },
    Heard {
        text: String,
        done: bool,
    },
    Sentence {
        number: u32,
        text: String,
    },
    Shown {
        markdown: String,
    },
    Hush,
    EndingSoon {
        minutes: u64,
    },
    Moved,
    Ended {
        why: &'static str,
    },
    /// Recording for `ms` so far, or not recording.
    Recording {
        #[serde(skip_serializing_if = "Option::is_none")]
        ms: Option<u64>,
    },
    NotRecorded,
    Site,
    /// Who was brought into the call, and who speaks.
    Cast {
        speaker: AgentId,
        guests: Vec<CallGuest>,
    },
}

impl Session {
    pub(crate) async fn in_call(
        &mut self,
        command: CallCommand,
    ) -> Result<Option<Payload>, CoreError> {
        let app = Arc::clone(&self.app);
        let core = &app.core;
        let holder = self.who.browser.clone();
        let (id, control) = match command {
            CallCommand::Start {
                conversation_id,
                language,
                phone,
            } => {
                let caller = self.caller(language, phone);
                let (id, news) = core.start_call(conversation_id, caller).await?;
                self.hold(id.clone(), news);
                return Ok(Some(Payload::CallId(id)));
            }
            CallCommand::Answer {
                ring_id,
                language,
                phone,
            } => {
                let caller = self.caller(language, phone);
                let (id, news) = core.answer_ring(&ring_id, caller).await?;
                self.hold(id.clone(), news);
                return Ok(Some(Payload::CallId(id)));
            }
            CallCommand::Decline { ring_id } => {
                core.decline_ring(&ring_id, &self.who.person).await?;
                return Ok(None);
            }
            CallCommand::Take {
                call_id,
                language,
                phone,
            } => {
                let caller = self.caller(language, phone);
                let news = core.take_call(&call_id, caller)?;
                self.hold(call_id, news);
                return Ok(None);
            }
            CallCommand::Back { call_id } => {
                let news = core
                    .return_to_call(&call_id, &holder, self.tab.id())
                    .await?;
                self.hold(call_id, news);
                return Ok(None);
            }
            CallCommand::HangUp { call_id } => (call_id, CallControl::HangUp),
            CallCommand::Played {
                call_id,
                sentence,
                done,
            } => (call_id, CallControl::Played { sentence, done }),
            CallCommand::CardShown {
                call_id,
                approval_id,
            } => (call_id, CallControl::CardShown(approval_id)),
            CallCommand::Record { call_id, on } => (call_id, CallControl::Record(on)),
            CallCommand::Hold { call_id, held } => (call_id, CallControl::Hold(held)),
            CallCommand::Invite { call_id, agent_id } => {
                core.invite_to_call(&call_id, &holder, &self.who.person, agent_id)
                    .await?;
                return Ok(None);
            }
            CallCommand::Dismiss { call_id, agent_id } => (call_id, CallControl::Dismiss(agent_id)),
        };
        core.control_call(&id, &holder, control).await?;
        Ok(None)
    }

    /// Who calls from this tab.
    fn caller(&self, language: SpokenLanguage, phone: bool) -> Caller {
        Caller {
            person: self.who.person.clone(),
            holder: self.who.browser.clone(),
            by: self.who.other_than_owner(),
            language,
            tab: self.tab.id(),
            phone,
        }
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

    /// Takes a frame of the microphone or of what is shown. `false` for one no page of ours
    /// sends.
    pub(crate) fn sound(&mut self, frame: Bytes) -> bool {
        let Some((&kind, rest)) = frame.split_first() else {
            return false;
        };
        match kind {
            MICROPHONE if rest.len() <= LARGEST_FRAME => self.hear(rest),
            PICTURE
                if rest.len() <= LARGEST_PICTURE
                    && (rest.is_empty() || rest.starts_with(&JPEG)) =>
            {
                // One sent after the call ended is dropped.
                if let Some(held) = &self.call {
                    self.app.core.show_in_call(&held.id, self.tab.id(), rest);
                }
            }
            _ => return false,
        }
        true
    }

    fn hear(&mut self, sound: &[u8]) {
        // One sent after the call ended, or too fast, is dropped.
        if let Some(held) = &mut self.call {
            let now = Instant::now();
            let since = now.duration_since(held.taken_at).as_secs_f64();
            held.allowed = PACE.min(held.allowed + since * PACE);
            held.taken_at = now;
            let bytes = f64::from(u32::try_from(sound.len()).unwrap_or(u32::MAX));
            if held.allowed >= bytes {
                held.allowed -= bytes;
                self.app
                    .core
                    .hear_in_call(&held.id, self.tab.id(), sound.to_vec());
            }
        }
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
            CallNews::Moved => News::Moved,
            CallNews::Ended(end) => News::Ended { why: end.name() },
            CallNews::Recording(ms) => News::Recording { ms },
            CallNews::NotRecorded => News::NotRecorded,
            CallNews::Site => News::Site,
            CallNews::Cast { speaker, guests } => News::Cast { speaker, guests },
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
