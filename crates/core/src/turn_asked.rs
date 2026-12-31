//! Who a turn answers and what it has read since, which tells whether what a bot does next can
//! be taken as what the person asked for.
//!
//! What a person let go without asking was said of their own requests. It never stands for one
//! that came from outside.

use std::sync::atomic::{AtomicBool, Ordering};

use anarchy_engine::{Action, ToolCall};
use anarchy_store::{Line, Reach, StartedTurn};

use crate::{adjusting::brings_outside, policy::needed, prompt::OUTSIDE_MARK};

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
    /// The request itself came from outside: an address called, a page or a mail that changed, a
    /// form, a message forwarded. Nothing of it changes anything without a yes.
    fed: bool,
    /// Runs by itself, as a step of an automation or of a form does.
    unattended: bool,
    /// Words of strangers were read in this turn: a page, an e-mail, an app, a new file.
    strangers: AtomicBool,
}

/// Whether what opened `turn` carries what came from outside. Of a person's turn only their last
/// message counts: an older one already had its own turn.
pub(crate) fn from_outside(turn: &StartedTurn) -> bool {
    let marked = |text: &str| text.contains(OUTSIDE_MARK);
    let said = |line: &&Line| line.by_person;
    let request = turn.news.iter().rev().find(said);
    // A meeting marks what colleagues say, which is not a request of anybody's.
    turn.meeting.is_none()
        && (turn
            .errand
            .as_ref()
            .is_some_and(|errand| errand.ceiling.fed)
            || turn.wake.as_deref().is_some_and(marked)
            || match request {
                Some(line) => marked(&line.text),
                None => turn.news.iter().any(|line| marked(&line.text)),
            })
}

/// Reading what a stranger may have written, which changes nothing by itself.
fn reads_strangers(call: &ToolCall) -> bool {
    match &call.action {
        Action::Fetch { .. } | Action::WebSearch { .. } | Action::Lookup { .. } => true,
        Action::Browser { deed, .. } => !deed.changes(),
        Action::Connector { tool, .. } => needed(tool) == Reach::Reads,
        _ => matches!(call.tool.as_str(), "mail_read" | "mail_find"),
    }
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
        let fed = turn.is_some_and(from_outside);
        let guard = turn.and_then(|turn| turn.step.as_ref()?.guard);
        let strangers = turn.is_some_and(|turn| turn.files.iter().any(|file| file.is_new));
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
            // What a step may do by itself is chosen with its guard, which is heeded apart.
            fed: fed && guard.is_none(),
            unattended: guard.is_some(),
            strangers: AtomicBool::new(strangers),
        }
    }

    /// Whether the request came from outside: then every change is asked.
    pub(crate) fn fed(&self) -> bool {
        self.fed
    }

    /// Whether what a person let go without asking still holds for a use that is `risky`, which
    /// reaches further than the folder or takes something away.
    pub(crate) fn leaves_hold(&self, risky: bool) -> bool {
        !(self.fed || self.unattended || risky && self.strangers.load(Ordering::Relaxed))
    }

    /// Notes what a use of any tool of this turn reads.
    pub(crate) fn saw(&self, call: &ToolCall) {
        if brings_outside(call) {
            self.read_outside.store(true, Ordering::Relaxed);
        }
        if reads_strangers(call) {
            self.strangers.store(true, Ordering::Relaxed);
        }
    }

    pub(crate) fn read_outside(&self) -> bool {
        self.read_outside.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use anarchy_engine::{Action, ToolCall};
    use serde_json::json;

    use super::*;

    fn used(tool: &str, action: Action) -> ToolCall {
        ToolCall {
            id: "1".to_owned(),
            tool: tool.to_owned(),
            input: json!({}),
            action,
            reason: None,
        }
    }

    // Catches: a yes for good, or a level, given in a person's own request letting an e-mail or a
    // page read on the way send, pay or delete by itself.
    #[test]
    fn after_the_words_of_a_stranger_what_reaches_outside_asks_again() {
        let strangers = [
            used(
                "WebFetch",
                Action::Fetch {
                    url: "https://example.com".to_owned(),
                },
            ),
            used(
                "mail_read",
                Action::Own {
                    about: String::new(),
                },
            ),
            used(
                "mcp__crm__search",
                Action::Connector {
                    connector: "crm".to_owned(),
                    tool: "search".to_owned(),
                },
            ),
        ];
        for call in &strangers {
            let asked = TurnAsked::of(None, "Lia");
            assert!(asked.leaves_hold(true));

            asked.saw(call);

            assert!(!asked.leaves_hold(true), "{}", call.tool);
            // What stays in the folder goes on as it did.
            assert!(asked.leaves_hold(false), "{}", call.tool);
        }
    }

    // Catches: reading the person's own project, or writing to an app, taking away what they let
    // the bot do.
    #[test]
    fn their_own_files_and_a_change_are_not_the_words_of_a_stranger() {
        let own = [
            used(
                "Read",
                Action::Read {
                    path: "a.txt".into(),
                },
            ),
            used(
                "mcp__crm__create",
                Action::Connector {
                    connector: "crm".to_owned(),
                    tool: "create".to_owned(),
                },
            ),
        ];
        let asked = TurnAsked::of(None, "Lia");
        for call in &own {
            asked.saw(call);
        }
        assert!(asked.leaves_hold(true));
    }
}
