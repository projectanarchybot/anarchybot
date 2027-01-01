//! Who came with a ticket and waits to be let in. A ticket brings a visitor here: the first one
//! after the home joined, and one the person said by e-mail is them, get in at once; any other
//! waits for the person to say "it is me" on a device already in, or types a code of the window.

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
/// How long after joining the first visitor is let in without asking: whoever installed it
/// picks up their telephone.
const FIRST: Duration = Duration::from_secs(30 * 60);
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Waits {
    /// Not here: never was, or it took too long.
    Not,
    /// Waiting, `first` when this is the first time it asks.
    Still {
        first: bool,
    },
    Refused,
    /// Let in, with the browser and system it speaks of.
    LetIn {
        device: String,
    },
}

#[derive(Default)]
struct Waiting {
    arrivals: Vec<Arrival>,
    spent: HashMap<String, Instant>,
    blocked: HashMap<IpAddr, Instant>,
    /// Until when the first who comes is let in without asking.
    first: Option<Instant>,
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

    /// The home has just joined an account.
    pub(crate) fn open_first(&self, now: Instant) {
        self.waiting(now).first = Some(now + FIRST);
    }

    /// Of no account any more: nobody waits, and nobody is first.
    pub(crate) fn clear(&self, now: Instant) {
        let mut waiting = self.waiting(now);
        waiting.arrivals.clear();
        waiting.first = None;
    }

    /// Spends the ticket and has its bearer wait, or lets it in when it is the first, or when the
    /// person said by e-mail that it is them and `by_email` counts. `false` when the ticket was
    /// spent, or there is no room, or the address is not looked at.
    pub(crate) fn arrive(
        &self,
        ticket: Ticket,
        arriving: Arriving,
        by_email: bool,
        now: Instant,
    ) -> bool {
        // One lock from the look at the window to its use: of many at once, one is first.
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
        let first = waiting.first.take().is_some_and(|until| now < until);
        let unasked = first || (ticket.sure && by_email);
        if !unasked && waiting.arrivals.len() >= MOST {
            return false;
        }
        waiting.arrivals.push(Arrival {
            arriving,
            near: ticket.near,
            until: now + WAITS,
            asked: false,
            let_in: unasked.then_some(true),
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
                let gone = waiting.arrivals.remove(at);
                if let_in {
                    Waits::LetIn {
                        device: gone.arriving.device,
                    }
                } else {
                    Waits::Refused
                }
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

    /// The browser and system of who waits under `id`.
    pub(crate) fn device(&self, id: &str, now: Instant) -> Option<String> {
        let waiting = self.waiting(now);
        let mut arrivals = waiting.arrivals.iter();
        let found = arrivals.find(|one| one.arriving.id == id);
        found.map(|one| one.arriving.device.clone())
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
            // Somebody else is coming: the first is no longer taken for the person.
            waiting.first = None;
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
    use std::sync::{Arc, Barrier};

    use anyhow::{Result, anyhow};

    use super::*;

    const DEVICE: &str = "Chrome · Android";

    fn ticket(id: usize) -> Ticket {
        Ticket {
            home: "home".to_owned(),
            id: id.to_string(),
            until: 0,
            near: None,
            sure: false,
        }
    }

    /// One that the person confirmed by e-mail.
    fn sure(id: usize) -> Ticket {
        Ticket {
            sure: true,
            ..ticket(id)
        }
    }

    fn arriving(number: u8) -> Arriving {
        Arriving {
            id: number.to_string(),
            key: [number; 32],
            from: IpAddr::from([203, 0, 113, number]),
            device: DEVICE.to_owned(),
            at: 0,
        }
    }

    fn let_in() -> Waits {
        Waits::LetIn {
            device: DEVICE.to_owned(),
        }
    }

    /// A door with as many waiting as it holds.
    fn full(now: Instant) -> Door {
        let door = Door::default();
        for number in 1..=4 {
            assert!(door.arrive(ticket(number.into()), arriving(number), true, now));
        }
        door
    }

    #[test]
    fn a_ticket_brings_one_to_the_door_once_and_the_person_lets_in() {
        let door = Door::default();
        let now = Instant::now();

        assert!(door.arrive(ticket(1), arriving(1), true, now));
        assert!(!door.arrive(ticket(1), arriving(2), true, now), "spent");
        assert!(door.shown(now).is_empty(), "not asked yet");
        assert_eq!(door.ask(&[1; 32], now), Waits::Still { first: true });
        assert_eq!(door.ask(&[1; 32], now), Waits::Still { first: false });
        assert_eq!(door.shown(now).len(), 1);
        assert!(door.answer("1", true, now));
        assert!(!door.answer("1", false, now), "answered once");
        assert!(door.shown(now).is_empty());
        assert_eq!(door.ask(&[1; 32], now), let_in());
        assert_eq!(door.ask(&[1; 32], now), Waits::Not);
        assert_eq!(door.ask(&[9; 32], now), Waits::Not);
        assert!(!door.holds(&[1; 32], now));
    }

    #[test]
    fn who_was_not_the_person_is_not_looked_at_for_a_while() {
        let door = Door::default();
        let now = Instant::now();
        assert!(door.arrive(ticket(1), arriving(1), true, now));
        assert!(door.answer("1", false, now));
        assert_eq!(door.ask(&[1; 32], now), Waits::Refused);

        assert!(!door.arrive(ticket(2), arriving(1), true, now));
        assert!(
            !door.arrive(sure(3), arriving(1), true, now),
            "nor by e-mail"
        );
        assert!(door.arrive(ticket(4), arriving(1), true, now + BLOCKED));
    }

    #[test]
    fn the_door_holds_only_a_few_and_not_for_long() {
        let now = Instant::now();
        let door = full(now);
        assert!(!door.arrive(ticket(5), arriving(5), true, now), "full");
        assert!(
            door.arrive(ticket(6), arriving(1), true, now),
            "in its own place"
        );

        for _ in 0..TRIES {
            door.wrong(&[2; 32], now);
        }
        assert_eq!(door.ask(&[2; 32], now), Waits::Not);
        door.leave(&[3; 32], now);
        assert_eq!(door.ask(&[3; 32], now), Waits::Not);
        assert_eq!(door.ask(&[4; 32], now + WAITS), Waits::Not);
        assert!(door.arrive(ticket(7), arriving(7), true, now + WAITS));
    }

    #[test]
    fn the_first_after_joining_gets_in_once() {
        let door = Door::default();
        let now = Instant::now();
        door.open_first(now);

        assert!(door.arrive(ticket(1), arriving(1), true, now));
        assert!(door.shown(now).is_empty(), "nobody is asked");
        assert!(door.arrive(ticket(2), arriving(2), true, now));
        assert_eq!(door.ask(&[1; 32], now), let_in());
        assert_eq!(door.ask(&[2; 32], now), Waits::Still { first: true });
    }

    #[test]
    fn the_first_has_half_an_hour_and_nothing_of_the_past() {
        let door = Door::default();
        let now = Instant::now();
        assert!(door.arrive(ticket(1), arriving(1), true, now));
        assert_eq!(
            door.ask(&[1; 32], now),
            Waits::Still { first: true },
            "none opened"
        );

        door.open_first(now);
        let late = now + FIRST;
        assert!(door.arrive(ticket(2), arriving(2), true, late));
        assert_eq!(door.ask(&[2; 32], late), Waits::Still { first: true });

        door.open_first(now);
        door.clear(now);
        assert!(door.arrive(ticket(3), arriving(3), true, now));
        assert_eq!(door.ask(&[3; 32], now), Waits::Still { first: true });
    }

    #[test]
    fn a_visitor_the_person_refused_ends_the_time_of_the_first() {
        let door = Door::default();
        let now = Instant::now();
        assert!(door.arrive(ticket(1), arriving(1), true, now));
        door.open_first(now);
        assert!(door.answer("1", false, now));

        assert!(door.arrive(ticket(2), arriving(2), true, now));

        assert_eq!(door.ask(&[2; 32], now), Waits::Still { first: true });
    }

    #[test]
    fn of_two_who_come_at_once_only_one_is_the_first() -> Result<()> {
        for round in 0..200 {
            let door = Arc::new(Door::default());
            let now = Instant::now();
            door.open_first(now);
            let start = Arc::new(Barrier::new(2));
            let coming: Vec<_> = [1, 2]
                .into_iter()
                .map(|number| {
                    let (door, start) = (Arc::clone(&door), Arc::clone(&start));
                    std::thread::spawn(move || {
                        start.wait();
                        door.arrive(ticket(number.into()), arriving(number), true, now)
                    })
                })
                .collect();
            for visitor in coming {
                assert!(visitor.join().map_err(|_| anyhow!("a visitor failed"))?);
            }

            let stands = [1, 2].map(|number| door.ask(&[number; 32], now));

            let waiting = Waits::Still { first: true };
            let one_in = [[let_in(), waiting.clone()], [waiting.clone(), let_in()]];
            assert!(one_in.contains(&stands), "round {round}: {stands:?}");
        }
        Ok(())
    }

    #[test]
    fn who_the_person_confirmed_by_e_mail_gets_in_while_the_home_takes_it() {
        let now = Instant::now();
        let door = full(now);
        // Even with the door full, and only with the switch on.
        assert!(door.arrive(sure(5), arriving(5), true, now));
        assert_eq!(door.ask(&[5; 32], now), let_in());
        assert!(!door.arrive(sure(6), arriving(6), false, now), "full");
        assert!(door.arrive(sure(7), arriving(1), false, now));
        assert_eq!(door.ask(&[1; 32], now), Waits::Still { first: true });
        assert!(!door.arrive(sure(5), arriving(5), true, now), "once");
    }
}
