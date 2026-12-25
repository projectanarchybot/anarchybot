//! Who came with a ticket and waits to be let in. A ticket brings a visitor here and no further:
//! the person says "it is me" on a device already in, or the visitor types a code of the window.

use std::{
    collections::HashMap,
    net::IpAddr,
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use anarchy_line::Ticket;
use serde::Serialize;

/// How long someone waits at the door.
pub(crate) const WAITS: Duration = Duration::from_secs(5 * 60);
/// Waiting at once, past which nobody else is taken: the person could not tell them apart.
const MOST: usize = 4;
/// How long an address the person said was not them is not looked at.
const BLOCKED: Duration = Duration::from_secs(10 * 60);
/// Wrong codes after which the arrival is over.
const TRIES: u32 = 5;
/// Tickets remembered as spent, past which no other is taken until some end.
const SPENT: usize = 1024;
/// As long as a ticket may live, and a little more.
const REMEMBERED: Duration = Duration::from_secs(3 * 60);

/// Someone who came with a good ticket.
pub(crate) struct Arriving {
    pub(crate) id: String,
    /// The hash of what the browser holds while it waits.
    pub(crate) key: [u8; 32],
    pub(crate) from: IpAddr,
    /// The browser and system it speaks of.
    pub(crate) device: String,
    /// Now, in milliseconds since 1970.
    pub(crate) at: i64,
}

struct Arrival {
    arriving: Arriving,
    near: Option<String>,
    until: Instant,
    /// The browser asked how it stands: only then is the person told.
    asked: bool,
    let_in: Option<bool>,
    wrong: u32,
}

/// What the person is shown of who waits.
#[derive(Debug, Serialize)]
pub(crate) struct ArrivalShown {
    id: String,
    device: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    near: Option<String>,
    at: i64,
}

/// How who holds a key stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Waits {
    /// Not here: never was, or it took too long.
    Not,
    /// Waiting, `first` when this is the first time it asks.
    Still {
        first: bool,
    },
    Refused,
    LetIn,
}

#[derive(Default)]
struct Waiting {
    arrivals: Vec<Arrival>,
    spent: HashMap<String, Instant>,
    blocked: HashMap<IpAddr, Instant>,
}

#[derive(Default)]
pub(crate) struct Door(Mutex<Waiting>);

impl Door {
    fn waiting(&self, now: Instant) -> MutexGuard<'_, Waiting> {
        // Nothing done under this lock can panic halfway.
        let mut waiting = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.arrivals.retain(|one| now < one.until);
        waiting.spent.retain(|_, until| now < *until);
        waiting.blocked.retain(|_, until| now < *until);
        waiting
    }

    /// Spends the ticket and has its bearer wait. `false` when the ticket was spent, or there is
    /// no room, or the address is not looked at.
    pub(crate) fn arrive(&self, ticket: Ticket, arriving: Arriving, now: Instant) -> bool {
        let mut waiting = self.waiting(now);
        if waiting.spent.len() >= SPENT || waiting.spent.contains_key(&ticket.id) {
            return false;
        }
        waiting.spent.insert(ticket.id, now + REMEMBERED);
        if waiting.blocked.contains_key(&arriving.from) {
            return false;
        }
        // The same browser asking again takes its own place.
        waiting.arrivals.retain(|one| {
            (one.arriving.from, &one.arriving.device) != (arriving.from, &arriving.device)
        });
        if waiting.arrivals.len() >= MOST {
            return false;
        }
        waiting.arrivals.push(Arrival {
            arriving,
            near: ticket.near,
            until: now + WAITS,
            asked: false,
            let_in: None,
            wrong: 0,
        });
        true
    }

    /// How who holds `key` stands. Once told it was refused or let in, it is no longer here.
    pub(crate) fn ask(&self, key: &[u8; 32], now: Instant) -> Waits {
        let mut waiting = self.waiting(now);
        let Some(at) = waiting
            .arrivals
            .iter()
            .position(|one| one.arriving.key == *key)
        else {
            return Waits::Not;
        };
        match waiting.arrivals[at].let_in {
            Some(let_in) => {
                waiting.arrivals.remove(at);
                if let_in { Waits::LetIn } else { Waits::Refused }
            }
            None => {
                let arrival = &mut waiting.arrivals[at];
                let first = !arrival.asked;
                arrival.asked = true;
                Waits::Still { first }
            }
        }
    }

    /// Whether who holds `key` is waiting still.
    pub(crate) fn holds(&self, key: &[u8; 32], now: Instant) -> bool {
        let waiting = self.waiting(now);
        let mut arrivals = waiting.arrivals.iter();
        arrivals.any(|one| one.arriving.key == *key && one.let_in.is_none())
    }

    /// What the person said of who waits. `false` when it is no longer waiting.
    pub(crate) fn answer(&self, id: &str, let_in: bool, now: Instant) -> bool {
        let mut waiting = self.waiting(now);
        let found = waiting
            .arrivals
            .iter_mut()
            .find(|one| one.arriving.id == id && one.let_in.is_none());
        let Some(arrival) = found else {
            return false;
        };
        arrival.let_in = Some(let_in);
        if !let_in {
            let from = arrival.arriving.from;
            waiting.blocked.insert(from, now + BLOCKED);
        }
        true
    }

    /// A wrong code from who holds `key`, who stops waiting after a few.
    pub(crate) fn wrong(&self, key: &[u8; 32], now: Instant) {
        self.waiting(now).arrivals.retain_mut(|one| {
            if one.arriving.key == *key {
                one.wrong += 1;
            }
            one.wrong < TRIES
        });
    }

    /// Who holds `key` got in by another way, and no longer waits.
    pub(crate) fn leave(&self, key: &[u8; 32], now: Instant) {
        self.waiting(now)
            .arrivals
            .retain(|one| one.arriving.key != *key);
    }

    /// Who the person is to be asked about, oldest first.
    pub(crate) fn shown(&self, now: Instant) -> Vec<ArrivalShown> {
        let waiting = self.waiting(now);
        let asking = waiting.arrivals.iter();
        asking
            .filter(|one| one.asked && one.let_in.is_none())
            .map(|one| ArrivalShown {
                id: one.arriving.id.clone(),
                device: one.arriving.device.clone(),
                near: one.near.clone(),
                at: one.arriving.at,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ticket(id: usize) -> Ticket {
        Ticket {
            home: "home".to_owned(),
            id: id.to_string(),
            until: 0,
            near: None,
            sure: false,
        }
    }

    fn arriving(number: u8) -> Arriving {
        Arriving {
            id: number.to_string(),
            key: [number; 32],
            from: IpAddr::from([203, 0, 113, number]),
            device: "Chrome · Android".to_owned(),
            at: 0,
        }
    }

    #[test]
    fn a_ticket_brings_one_to_the_door_once_and_the_person_lets_in() {
        let door = Door::default();
        let now = Instant::now();

        assert!(door.arrive(ticket(1), arriving(1), now));
        assert!(!door.arrive(ticket(1), arriving(2), now), "spent");
        assert!(door.shown(now).is_empty(), "not asked yet");
        assert_eq!(door.ask(&[1; 32], now), Waits::Still { first: true });
        assert_eq!(door.ask(&[1; 32], now), Waits::Still { first: false });
        assert_eq!(door.shown(now).len(), 1);
        assert!(door.answer("1", true, now));
        assert!(!door.answer("1", false, now), "answered once");
        assert!(door.shown(now).is_empty());
        assert_eq!(door.ask(&[1; 32], now), Waits::LetIn);
        assert_eq!(door.ask(&[1; 32], now), Waits::Not);
        assert_eq!(door.ask(&[9; 32], now), Waits::Not);
        assert!(!door.holds(&[1; 32], now));
    }

    #[test]
    fn who_was_not_the_person_is_not_looked_at_for_a_while() {
        let door = Door::default();
        let now = Instant::now();
        assert!(door.arrive(ticket(1), arriving(1), now));
        assert!(door.answer("1", false, now));
        assert_eq!(door.ask(&[1; 32], now), Waits::Refused);

        assert!(!door.arrive(ticket(2), arriving(1), now));
        assert!(door.arrive(ticket(3), arriving(1), now + BLOCKED));
    }

    #[test]
    fn the_door_holds_only_a_few_and_not_for_long() {
        let door = Door::default();
        let now = Instant::now();
        for number in 1..=4 {
            assert!(door.arrive(ticket(number.into()), arriving(number), now));
        }
        assert!(!door.arrive(ticket(5), arriving(5), now), "full");
        assert!(door.arrive(ticket(6), arriving(1), now), "in its own place");

        for _ in 0..TRIES {
            door.wrong(&[2; 32], now);
        }
        assert_eq!(door.ask(&[2; 32], now), Waits::Not);
        door.leave(&[3; 32], now);
        assert_eq!(door.ask(&[3; 32], now), Waits::Not);
        assert_eq!(door.ask(&[4; 32], now + WAITS), Waits::Not);
        assert!(door.arrive(ticket(7), arriving(7), now + WAITS));
    }
}
