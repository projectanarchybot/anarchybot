//! A bot going round: the same use of a tool with the same outcome, over and over, or two of them
//! taking turns. It is told once, at its next step; going on, its turn ends.
//!
//! Waiting on purpose is not going round: what grows or changes comes back different, and a use
//! that is made to wait, or takes long to end, begins the count anew.

use std::{
    collections::{HashMap, VecDeque},
    hash::{DefaultHasher, Hash, Hasher},
    time::{Duration, Instant},
};

use anarchy_engine::{Action, Deed, ToolCall};

/// The same use this many times in a row is going round.
const SAME: usize = 5;
/// And so are two taking turns this many times.
const PAIRS: usize = 4;
/// Uses of the round after it was told of it that end the turn: the one it may already have asked
/// for when it was told is let be.
const MORE: u8 = 2;
/// Words of a command that waits.
const WAITS: [&str; 4] = ["sleep", "wait", "start-sleep", "inotifywait"];

/// What to do about a use of a tool, with the steps that go round.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Round {
    Warn(String),
    Stop(String),
}

struct Open {
    asked: u64,
    waits: bool,
    since: Instant,
}

/// The latest uses of tools of one turn.
#[derive(Default)]
pub(crate) struct Rounds {
    open: HashMap<String, Open>,
    /// The latest, oldest first, each by what it asked and got, and what it is shown as.
    last: VecDeque<(u64, String)>,
    /// Set once it was told: the uses that went round, and how often they came back since.
    told: Option<(Vec<u64>, u8)>,
}

impl Rounds {
    pub(crate) fn began(&mut self, call: &ToolCall) {
        let mut asked = DefaultHasher::new();
        call.tool.hash(&mut asked);
        call.input.to_string().hash(&mut asked);
        let waits = match &call.action {
            Action::Command { command, .. } => command
                .split(|letter: char| !(letter.is_alphanumeric() || letter == '-'))
                .any(|word| WAITS.iter().any(|one| word.eq_ignore_ascii_case(one))),
            Action::Browser { deed, .. } => *deed == Deed::Wait,
            _ => false,
        };
        let open = Open {
            asked: asked.finish(),
            waits,
            since: Instant::now(),
        };
        self.open.insert(call.id.clone(), open);
    }

    /// Takes in a use that ended with `result`, shown as `name`. A use that took `long` waited.
    pub(crate) fn ended(
        &mut self,
        id: &str,
        result: Option<u64>,
        long: Duration,
        name: impl FnOnce() -> String,
    ) -> Option<Round> {
        let used = self.open.remove(id)?;
        let Some(result) = result.filter(|_| !used.waits && used.since.elapsed() < long) else {
            self.last.clear();
            return None;
        };
        let mut key = DefaultHasher::new();
        (used.asked, result).hash(&mut key);
        let key = key.finish();
        let name = name();
        if let Some((keys, more)) = &mut self.told {
            if keys.contains(&key) {
                *more += 1;
                if *more >= MORE {
                    return Some(Round::Stop(name));
                }
            } else {
                // It moved on.
                keys.clear();
            }
        }
        self.last.push_back((key, name));
        if self.last.len() > 2 * PAIRS {
            self.last.pop_front();
        }
        let (keys, names) = self.round()?;
        match &mut self.told {
            // Told already, and it began another.
            Some((told, _)) if told.is_empty() => Some(Round::Stop(names)),
            Some(_) => None,
            None => {
                self.told = Some((keys, 0));
                self.last.clear();
                Some(Round::Warn(names))
            }
        }
    }

    /// The uses that go round at the end of the latest, and how they are shown.
    fn round(&self) -> Option<(Vec<u64>, String)> {
        let mut latest = self.last.iter().rev();
        let (key, name) = latest.next()?;
        if self.last.len() >= SAME && latest.take(SAME - 1).all(|(other, _)| other == key) {
            return Some((vec![*key], name.clone()));
        }
        let (other, second) = self.last.iter().rev().nth(1)?;
        let turns = self.last.len() == 2 * PAIRS
            && other != key
            && self
                .last
                .iter()
                .rev()
                .zip([*key, *other].into_iter().cycle())
                .all(|((one, _), expected)| *one == expected);
        turns.then(|| (vec![*key, *other], format!("{second} · {name}")))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const LONG: Duration = Duration::from_secs(30);

    fn used(rounds: &mut Rounds, command: &str, result: u64) -> Option<Round> {
        let call = ToolCall {
            id: "1".to_owned(),
            tool: "Bash".to_owned(),
            input: json!({ "command": command }),
            action: Action::Command {
                command: command.to_owned(),
                cwd: None,
                escalated: false,
            },
            reason: None,
        };
        rounds.began(&call);
        rounds.ended("1", Some(result), LONG, || command.to_owned())
    }

    #[test]
    fn the_same_five_times_warns_once_and_going_on_stops() {
        let mut rounds = Rounds::default();
        let told: Vec<_> = (0..7).map(|_| used(&mut rounds, "cat a", 1)).collect();

        assert_eq!(told[..4], [None, None, None, None]);
        assert_eq!(told[4], Some(Round::Warn("cat a".to_owned())));
        assert_eq!(told[5], None);
        assert_eq!(told[6], Some(Round::Stop("cat a".to_owned())));
    }

    #[test]
    fn two_taking_turns_four_times_are_noticed() {
        let mut rounds = Rounds::default();
        let told: Vec<_> = ["a", "b"]
            .into_iter()
            .cycle()
            .take(8)
            .map(|command| used(&mut rounds, command, 1))
            .collect();

        assert_eq!(told[..7], [None, None, None, None, None, None, None]);
        assert_eq!(told[7], Some(Round::Warn("a · b".to_owned())));
    }

    #[test]
    fn what_changes_or_waits_is_not_going_round() {
        let mut growing = Rounds::default();
        let mut waiting = Rounds::default();
        for size in 0..12 {
            assert_eq!(used(&mut growing, "wc -l log", size), None);
            assert_eq!(used(&mut waiting, "ls out", 1), None);
            assert_eq!(used(&mut waiting, "sleep 5", 1), None);
        }
    }
}
