//! What is shown while something taught is being repeated: the step it is at and what it waits
//! for, which the person says from where they watch.

use std::sync::Arc;

use serde::Serialize;
use tokio_util::sync::CancellationToken;

use super::Window;
use crate::pool::Browsers;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Replay {
    pub name: String,
    /// The one it is at, counted from 1.
    pub step: usize,
    pub total: usize,
    pub waiting: Option<Waiting>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "for", rename_all = "camelCase")]
pub enum Waiting {
    /// A yes or a no, for doing this.
    Yes { on: String },
    /// The person, to do something in it and give it back.
    You,
}

/// The replay under way in a conversation. It ends when dropped.
pub struct Replaying {
    window: Arc<Window>,
    stop: CancellationToken,
}

impl Browsers {
    /// Begins to repeat something here, unless something is being repeated already.
    #[must_use]
    pub fn replay(&self, conversation: &str, name: &str, total: usize) -> Option<Replaying> {
        let window = self.window(conversation);
        let stop = CancellationToken::new();
        {
            let mut state = window.state();
            if state.replay.is_some() {
                return None;
            }
            let replay = Replay {
                name: name.to_owned(),
                step: 1,
                total,
                waiting: None,
            };
            state.replay = Some((replay, stop.clone()));
        }
        window.tell();
        Some(Replaying { window, stop })
    }
}

impl Window {
    fn change_replay(&self, change: impl FnOnce(&mut Replay)) {
        if let Some((replay, _)) = &mut self.state().replay {
            change(replay);
        }
        self.tell();
    }

    pub(crate) fn stop_replay(&self) {
        if let Some((_, stop)) = &self.state().replay {
            stop.cancel();
        }
    }

    /// The person's answer to what the replay waits a yes for.
    pub(crate) fn answer(&self, yes: bool) {
        let waits = self
            .state()
            .replay
            .as_ref()
            .is_some_and(|(replay, _)| matches!(replay.waiting, Some(Waiting::Yes { .. })));
        if waits {
            self.answered.send_replace(Some(yes));
        }
    }
}

impl Replaying {
    pub fn at(&self, step: usize) {
        self.window.change_replay(|replay| {
            replay.step = step;
            replay.waiting = None;
        });
    }

    /// Done once the person stops it.
    pub async fn stopped(&self) {
        self.stop.cancelled().await;
    }

    #[must_use]
    pub fn is_stopped(&self) -> bool {
        self.stop.is_cancelled()
    }

    /// Whether the person says yes to what it is about to do.
    pub async fn ask(&self, on: String) -> bool {
        let mut answered = self.window.answered.subscribe();
        self.window.answered.send_replace(None);
        answered.mark_unchanged();
        self.window
            .change_replay(|replay| replay.waiting = Some(Waiting::Yes { on }));
        let yes = tokio::select! {
            found = answered.wait_for(Option::is_some) => found.is_ok_and(|yes| *yes == Some(true)),
            () = self.stop.cancelled() => false,
        };
        self.window.change_replay(|replay| replay.waiting = None);
        yes
    }

    /// Hands the browser to the person and waits for them to give it back. False when they stop.
    pub async fn yours(&self) -> bool {
        self.window
            .change_replay(|replay| replay.waiting = Some(Waiting::You));
        self.window.take_over();
        let mut held = self.window.held.subscribe();
        let back = tokio::select! {
            back = held.wait_for(|held| !held) => back.is_ok(),
            () = self.stop.cancelled() => false,
        };
        // It was asked for, so what was done in it is no surprise.
        self.window.take_news();
        self.window.change_replay(|replay| replay.waiting = None);
        back
    }
}

impl Drop for Replaying {
    fn drop(&mut self) {
        self.window.state().replay = None;
        self.window.tell();
    }
}
