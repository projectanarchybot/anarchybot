//! Who a turn answers and what it has read since, which tells whether what a bot does next can
//! be taken as what the person asked for.

use std::sync::atomic::{AtomicBool, Ordering};

use anarchy_engine::ToolCall;
use anarchy_store::StartedTurn;

use crate::adjusting::brings_outside;

#[derive(Debug)]
pub(crate) struct TurnAsked {
    /// The turn answers a message a person wrote.
    pub(crate) person_wrote: bool,
    /// Somebody may be at the app the request came from: not in a routine or a flow.
    pub(crate) attended: bool,
    /// What the person wrote, empty when they wrote nothing.
    pub(crate) words: String,
    /// Something from outside was read in this turn, so that what follows may not be what the
    /// person meant. Set here and nowhere else.
    read_outside: AtomicBool,
}

impl TurnAsked {
    /// `name` is of the bot, whose own messages are not outside data.
    pub(crate) fn of(turn: Option<&StartedTurn>, name: &str) -> Self {
        let person_wrote = turn.is_some_and(|turn| {
            !turn.routine
                && turn.step.is_none()
                && turn.errand.is_none()
                && turn.wake.is_none()
                && turn.news.iter().any(|line| line.by_person)
        });
        let read_outside = turn.is_some_and(|turn| {
            turn.files.iter().any(|file| file.is_new)
                || turn.news.iter().any(|line| {
                    !line.by_person && line.author.as_deref().is_some_and(|author| author != name)
                })
        });
        let words = turn
            .into_iter()
            .flat_map(|turn| &turn.news)
            .filter(|line| line.by_person)
            .map(|line| line.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        Self {
            person_wrote,
            attended: turn.is_some_and(|turn| !turn.routine && turn.step.is_none()),
            words,
            read_outside: AtomicBool::new(read_outside),
        }
    }

    /// Notes what a use of any tool of this turn reads.
    pub(crate) fn saw(&self, call: &ToolCall) {
        if brings_outside(call) {
            self.read_outside.store(true, Ordering::Relaxed);
        }
    }

    pub(crate) fn read_outside(&self) -> bool {
        self.read_outside.load(Ordering::Relaxed)
    }
}
