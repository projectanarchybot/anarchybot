//! Who speaks next in a meeting, when it moves on and when it ends. Only what is kept of the
//! meeting goes in: nothing a model wrote is read here.
//!
//! The one named by the person goes first, else the owner of the topic, else the first hand up,
//! else the chair.

use crate::AgentId;

/// One who asked to speak.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Hand {
    pub(super) agent: AgentId,
    /// The person named them.
    pub(super) named: bool,
}

/// The topic the meeting is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Topic {
    pub(super) owner: Option<AgentId>,
    /// Its first turn was given.
    pub(super) opened: bool,
}

/// The meeting at the moment a turn is to be given.
#[derive(Debug, Clone)]
pub(super) struct Floor {
    pub(super) chair: AgentId,
    /// Who can speak now, in the order they sit.
    pub(super) present: Vec<AgentId>,
    /// Who asked to speak, the named ones first, each in the order they asked. Only of the topic.
    pub(super) hands: Vec<Hand>,
    /// The person said something that no bot answered yet.
    pub(super) heard: bool,
    /// Absent when the agenda is over.
    pub(super) topic: Option<Topic>,
    pub(super) turns: u32,
    pub(super) limit: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Next {
    Speak(AgentId),
    /// The topic is over: on to the one after it.
    Move,
    /// The turn that writes the record, which is the last one.
    Close(AgentId),
    /// It ends with no more turns.
    End,
}

/// Who conducts now: the chair, or whoever sits first when the chair cannot.
fn conductor(floor: &Floor) -> Option<&AgentId> {
    if floor.present.contains(&floor.chair) {
        Some(&floor.chair)
    } else {
        floor.present.first()
    }
}

pub(super) fn next(floor: &Floor) -> Next {
    let Some(conductor) = conductor(floor) else {
        return Next::End;
    };
    if floor.turns >= floor.limit {
        return Next::End;
    }
    // The last turn there is goes to the record.
    if floor.turns + 1 == floor.limit {
        return Next::Close(conductor.clone());
    }
    let here = |agent: &&AgentId| floor.present.contains(agent);
    let hand = floor.hands.iter().map(|hand| &hand.agent).find(here);
    let named = floor
        .hands
        .iter()
        .filter(|hand| hand.named)
        .map(|hand| &hand.agent)
        .find(here);
    if let Some(named) = named {
        return Next::Speak(named.clone());
    }
    let owner = floor
        .topic
        .as_ref()
        .and_then(|topic| topic.owner.as_ref())
        .filter(here);
    if floor.heard {
        return Next::Speak(owner.or(hand).unwrap_or(conductor).clone());
    }
    let Some(topic) = &floor.topic else {
        return Next::Close(conductor.clone());
    };
    if !topic.opened {
        return Next::Speak(owner.or(hand).unwrap_or(conductor).clone());
    }
    match hand {
        Some(hand) => Next::Speak(hand.clone()),
        None => Next::Move,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(name: &str) -> AgentId {
        name.parse().unwrap_or_else(|_| AgentId::random())
    }

    fn agents(names: &[&str]) -> Vec<AgentId> {
        names.iter().map(|name| agent(name)).collect()
    }

    fn hands(list: &[(&str, bool)]) -> Vec<Hand> {
        list.iter()
            .map(|&(name, named)| Hand {
                agent: agent(name),
                named,
            })
            .collect()
    }

    fn topic(owner: Option<&str>, opened: bool) -> Option<Topic> {
        Some(Topic {
            owner: owner.map(agent),
            opened,
        })
    }

    /// Lia conducts, Ivo and Dora sit with them; a topic of Ivo not yet opened.
    fn floor() -> Floor {
        Floor {
            chair: agent("lia"),
            present: agents(&["lia", "ivo", "dora"]),
            hands: Vec::new(),
            heard: false,
            topic: topic(Some("ivo"), false),
            turns: 0,
            limit: 20,
        }
    }

    /// What the case shows, what differs in it from the floor above, and who is next.
    type Case = (&'static str, Box<dyn Fn(&mut Floor)>, Next);

    #[test]
    fn the_turn_goes_by_the_table() {
        let speak = |name: &str| Next::Speak(agent(name));
        let table: Vec<Case> = vec![
            ("the owner of the topic", Box::new(|_| {}), speak("ivo")),
            (
                "the named one before the owner",
                Box::new(|floor| floor.hands = hands(&[("dora", true)])),
                speak("dora"),
            ),
            (
                "the named one before a hand",
                Box::new(|floor| {
                    floor.topic = topic(Some("ivo"), true);
                    floor.hands = hands(&[("lia", false), ("dora", true)]);
                }),
                speak("dora"),
            ),
            (
                "named who is not here is passed over",
                Box::new(|floor| floor.hands = hands(&[("rui", true)])),
                speak("ivo"),
            ),
            (
                "the owner before a hand",
                Box::new(|floor| floor.hands = hands(&[("dora", false)])),
                speak("ivo"),
            ),
            (
                "the first hand once the owner spoke",
                Box::new(|floor| {
                    floor.topic = topic(Some("ivo"), true);
                    floor.hands = hands(&[("dora", false), ("lia", false)]);
                }),
                speak("dora"),
            ),
            (
                "no owner and no hand is the chair",
                Box::new(|floor| floor.topic = topic(None, false)),
                speak("lia"),
            ),
            (
                "no owner gives the first hand",
                Box::new(|floor| {
                    floor.topic = topic(None, false);
                    floor.hands = hands(&[("dora", false)]);
                }),
                speak("dora"),
            ),
            (
                "an owner retired leaves the topic to the chair",
                Box::new(|floor| floor.present = agents(&["lia", "dora"])),
                speak("lia"),
            ),
            (
                "ten hands up go in the order they were raised",
                Box::new(|floor| {
                    let ten = ["b0", "b1", "b2", "b3", "b4", "b5", "b6", "b7", "b8", "b9"];
                    floor.topic = topic(None, true);
                    floor.present = agents(&ten);
                    floor.hands = hands(&ten.map(|name| (name, false)));
                }),
                speak("b0"),
            ),
            (
                "what the person said with no name is for the owner",
                Box::new(|floor| {
                    floor.topic = topic(Some("ivo"), true);
                    floor.hands = hands(&[("dora", false)]);
                    floor.heard = true;
                }),
                speak("ivo"),
            ),
            (
                "what the person said with no owner is for the first hand",
                Box::new(|floor| {
                    floor.topic = topic(None, true);
                    floor.hands = hands(&[("dora", false)]);
                    floor.heard = true;
                }),
                speak("dora"),
            ),
            (
                "what the person said with nobody else is for the chair",
                Box::new(|floor| {
                    floor.topic = topic(None, true);
                    floor.heard = true;
                }),
                speak("lia"),
            ),
            (
                "what the person said after the agenda is answered before the record",
                Box::new(|floor| {
                    floor.topic = None;
                    floor.heard = true;
                }),
                speak("lia"),
            ),
            (
                "a topic with nothing more is left",
                Box::new(|floor| floor.topic = topic(Some("ivo"), true)),
                Next::Move,
            ),
            (
                "the end of the agenda is the record",
                Box::new(|floor| floor.topic = None),
                Next::Close(agent("lia")),
            ),
            (
                "the last turn there is goes to the record",
                Box::new(|floor| floor.turns = 19),
                Next::Close(agent("lia")),
            ),
            (
                "no turn left ends",
                Box::new(|floor| floor.turns = 20),
                Next::End,
            ),
            (
                "a chair that cannot leaves the record to who sits first",
                Box::new(|floor| {
                    floor.topic = None;
                    floor.present = agents(&["ivo", "dora"]);
                }),
                Next::Close(agent("ivo")),
            ),
            (
                "a meeting of one bot",
                Box::new(|floor| {
                    floor.present = agents(&["lia"]);
                    floor.topic = topic(Some("lia"), false);
                }),
                speak("lia"),
            ),
            (
                "nobody here ends",
                Box::new(|floor| floor.present = Vec::new()),
                Next::End,
            ),
        ];
        for (case, change, expected) in table {
            let mut floor = floor();
            change(&mut floor);
            assert_eq!(next(&floor), expected, "{case}");
        }
    }

    /// Numbers that look random and are the same in every run.
    struct Dice(u64);

    impl Dice {
        fn roll(&mut self, sides: u64) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            (self.0 >> 33) % sides.max(1)
        }

        fn chance(&mut self) -> bool {
            self.roll(3) == 0
        }

        fn of<'a>(&mut self, list: &'a [AgentId]) -> Option<&'a AgentId> {
            let at = self.roll(list.len() as u64) as usize;
            list.get(at)
        }
    }

    #[test]
    fn a_meeting_always_ends_and_takes_no_more_than_its_turns() {
        let everyone = agents(&["a", "b", "c", "d", "e", "f"]);
        for seed in 0..3_000 {
            let mut dice = Dice(seed);
            let bots = 1 + dice.roll(6) as usize;
            let limit = 1 + dice.roll(30) as u32;
            let mut topics: Vec<Topic> = (0..dice.roll(6))
                .map(|_| Topic {
                    owner: dice.of(&everyone).cloned(),
                    opened: false,
                })
                .collect();
            let mut floor = Floor {
                chair: everyone[0].clone(),
                present: everyone[..bots].to_vec(),
                hands: Vec::new(),
                heard: false,
                topic: None,
                turns: 0,
                limit,
            };
            let mut at = 0;
            let mut steps = 0;
            loop {
                steps += 1;
                assert!(steps < 500, "seed {seed} never ends");
                // Hands go up, the person speaks or names, a bot leaves, the agenda grows.
                for _ in 0..dice.roll(10) {
                    if let Some(agent) = dice.of(&everyone).cloned() {
                        let named = dice.chance();
                        floor.hands.push(Hand { agent, named });
                    }
                }
                floor.heard |= dice.chance();
                if dice.roll(20) == 0 {
                    floor.present.pop();
                }
                if dice.roll(10) == 0 && topics.len() < 12 {
                    topics.push(Topic {
                        owner: None,
                        opened: false,
                    });
                }
                floor.topic = topics.get(at).cloned();
                match next(&floor) {
                    Next::Speak(agent) => {
                        assert!(floor.present.contains(&agent), "seed {seed}");
                        floor.turns += 1;
                        floor.hands.retain(|hand| hand.agent != agent);
                        floor.heard = false;
                        if let Some(topic) = topics.get_mut(at) {
                            topic.opened = true;
                        }
                    }
                    Next::Move => {
                        at += 1;
                        floor.hands.clear();
                    }
                    Next::Close(agent) => {
                        assert!(floor.present.contains(&agent), "seed {seed}");
                        floor.turns += 1;
                        break;
                    }
                    Next::End => break,
                }
                assert!(floor.turns < limit, "seed {seed}");
            }
            assert!(floor.turns <= limit, "seed {seed}");
        }
    }
}
