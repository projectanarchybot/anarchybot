//! Ties a chat of Slack or of Discord by a number. Whoever writes to the bot while a person waits is
//! told one, and that person taps the one that reached them. A name and a picture can be copied;
//! the number only shows in the chat of who wrote. A wait lives in memory, and is of one person.

use std::time::{Duration, Instant};

use anarchy_store::{Chat, Language, NoticeWay, PersonId};
use anarchy_tools::{Inbound, Messenger, Said};
use serde::Serialize;

use super::{chats::Service, words};
use crate::{Core, CoreError, Inner, log, now};

/// How long the window of a person waits.
const LASTS: Duration = Duration::from_secs(10 * 60);
/// How many numbers a person chooses from, and so the most strangers one wait takes.
const CHOICES: usize = 3;
/// Numbers of two digits.
const NUMBERS: std::ops::RangeInclusive<u8> = 10..=99;
/// Taps a person has in an hour, right or wrong.
pub(super) const TAPS_AN_HOUR: u32 = 5;

/// Why a wait stands as it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TieFailure {
    /// Its time ran out.
    Expired,
    /// The number tapped was not the one. Another wait is on, with other numbers.
    Missed,
    /// Too many chats wrote to the bot: the wait is over.
    Crowded,
    /// Too many taps in the hour: the wait is over.
    Often,
    /// The bot could not answer in the chat.
    Unsent,
}

/// How the wait of a person stands, as their screen is told.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ChatWait {
    /// To tap one of, once somebody wrote.
    pub numbers: Vec<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failed: Option<TieFailure>,
}

/// One who wrote while somebody waited.
#[derive(Debug)]
struct Stranger {
    chat: String,
    user: String,
    number: u8,
}

#[derive(Debug)]
struct Wait {
    way: NoticeWay,
    person: PersonId,
    until: Instant,
    strangers: Vec<Stranger>,
    /// Numbers of nobody, which fill the choices.
    decoys: Vec<u8>,
    failed: Option<TieFailure>,
}

impl Wait {
    /// Whether it still takes who writes, and a tap.
    fn open(&self, now: Instant) -> bool {
        let over = matches!(self.failed, Some(TieFailure::Crowded | TieFailure::Often));
        !over && self.until > now
    }

    fn is_of(&self, way: NoticeWay, person: &PersonId) -> bool {
        self.way == way && self.person == *person
    }

    fn numbers(&self) -> Vec<u8> {
        if self.strangers.is_empty() {
            return Vec::new();
        }
        let decoys = CHOICES.saturating_sub(self.strangers.len());
        let mut numbers: Vec<u8> = self
            .strangers
            .iter()
            .map(|stranger| stranger.number)
            .chain(self.decoys.iter().copied().take(decoys))
            .collect();
        numbers.sort_unstable();
        numbers
    }
}

/// A place below `below`, each as likely as another.
fn pick_below(below: usize) -> Result<usize, CoreError> {
    let below = u8::try_from(below).ok().filter(|below| *below > 0);
    let below = below.ok_or(CoreError::Invalid("too many are tying a chat at once"))?;
    // What is left over past the last whole round would favour the first places.
    let fair = u8::MAX - (u8::MAX % below);
    loop {
        let mut byte = [0];
        getrandom::fill(&mut byte).map_err(|_| CoreError::Crypto)?;
        if byte[0] < fair {
            return Ok(usize::from(byte[0] % below));
        }
    }
}

/// Every wait, by all ways. No number is of two of them at once.
#[derive(Debug, Default)]
pub(super) struct Waits(Vec<Wait>);

impl Waits {
    /// A number that no open wait holds.
    fn draw(&self, besides: &[u8], now: Instant) -> Result<u8, CoreError> {
        let taken = |number: &u8| {
            besides.contains(number)
                || self.0.iter().filter(|wait| wait.open(now)).any(|wait| {
                    wait.decoys.contains(number)
                        || wait.strangers.iter().any(|one| one.number == *number)
                })
        };
        let free: Vec<u8> = NUMBERS.filter(|number| !taken(number)).collect();
        Ok(free[pick_below(free.len())?])
    }

    /// Begins to wait for a person, in the place of what they had. One that is still open stays,
    /// unless the tap on it `missed`.
    pub(super) fn begin(
        &mut self,
        way: NoticeWay,
        person: &PersonId,
        now: Instant,
        missed: bool,
    ) -> Result<(), CoreError> {
        let open = |wait: &Wait| wait.is_of(way, person) && wait.open(now);
        if !missed && self.0.iter().any(open) {
            return Ok(());
        }
        self.end(way, person);
        let mut decoys = Vec::with_capacity(CHOICES);
        for _ in 0..CHOICES {
            decoys.push(self.draw(&decoys, now)?);
        }
        self.0.push(Wait {
            way,
            person: person.clone(),
            until: now + LASTS,
            strangers: Vec::new(),
            decoys,
            failed: missed.then_some(TieFailure::Missed),
        });
        Ok(())
    }

    pub(super) fn end(&mut self, way: NoticeWay, person: &PersonId) {
        self.0.retain(|wait| !wait.is_of(way, person));
    }

    pub(super) fn forget(&mut self, way: NoticeWay) {
        self.0.retain(|wait| wait.way != way);
    }

    /// Takes who wrote into every open wait of the way, and gives the number to tell them. None
    /// when nobody waits for them.
    fn heard(
        &mut self,
        way: NoticeWay,
        chat: &str,
        user: &str,
        now: Instant,
    ) -> Result<Option<u8>, CoreError> {
        let known = self
            .0
            .iter()
            .filter(|wait| wait.way == way && wait.open(now));
        let known = known
            .flat_map(|wait| &wait.strangers)
            .find(|one| one.chat == chat)
            .map(|one| one.number);
        let number = match known {
            Some(number) => number,
            None => self.draw(&[], now)?,
        };
        let mut told = false;
        for wait in &mut self.0 {
            if wait.way != way || !wait.open(now) {
                continue;
            }
            if !wait.strangers.iter().any(|one| one.chat == chat) {
                if wait.strangers.len() >= CHOICES {
                    wait.failed = Some(TieFailure::Crowded);
                    wait.strangers.clear();
                    continue;
                }
                wait.strangers.push(Stranger {
                    chat: chat.to_owned(),
                    user: user.to_owned(),
                    number,
                });
            }
            told = true;
        }
        Ok(told.then_some(number))
    }

    /// Notes whether the bot could answer the chat it was told a number of.
    fn answered(&mut self, way: NoticeWay, chat: &str, sent: bool) {
        for wait in &mut self.0 {
            let holds = wait.strangers.iter().any(|one| one.chat == chat);
            if wait.way != way || !holds {
                continue;
            }
            if !sent {
                wait.failed = Some(TieFailure::Unsent);
            } else if wait.failed == Some(TieFailure::Unsent) {
                wait.failed = None;
            }
        }
    }

    /// The chat and the user of who was told `number`, when the person tapped right. The wait is
    /// then over, and that chat leaves the others.
    fn pick(
        &mut self,
        way: NoticeWay,
        person: &PersonId,
        number: u8,
        now: Instant,
    ) -> Result<Option<(String, String)>, CoreError> {
        let theirs = self
            .0
            .iter()
            .find(|wait| wait.is_of(way, person) && wait.open(now));
        let Some(wait) = theirs.filter(|wait| !wait.strangers.is_empty()) else {
            return Ok(None);
        };
        let right = wait.strangers.iter().find(|one| one.number == number);
        let Some(right) = right.map(|one| (one.chat.clone(), one.user.clone())) else {
            self.begin(way, person, now, true)?;
            return Ok(None);
        };
        self.end(way, person);
        for wait in self.0.iter_mut().filter(|wait| wait.way == way) {
            wait.strangers.retain(|one| one.chat != right.0);
        }
        Ok(Some(right))
    }

    /// Ends the wait of a person who tapped too much.
    fn refuse(&mut self, way: NoticeWay, person: &PersonId) {
        for wait in self.0.iter_mut().filter(|wait| wait.is_of(way, person)) {
            wait.failed = Some(TieFailure::Often);
            wait.strangers.clear();
        }
    }

    pub(super) fn status(
        &self,
        way: NoticeWay,
        person: &PersonId,
        now: Instant,
    ) -> Option<ChatWait> {
        let wait = self.0.iter().find(|wait| wait.is_of(way, person))?;
        let ended = matches!(wait.failed, Some(TieFailure::Crowded | TieFailure::Often));
        if !ended && wait.until <= now {
            return Some(ChatWait {
                numbers: Vec::new(),
                failed: Some(TieFailure::Expired),
            });
        }
        Some(ChatWait {
            numbers: wait.numbers(),
            failed: wait.failed,
        })
    }
}

/// The chats that tie by a number.
fn by_number(way: NoticeWay) -> Result<NoticeWay, CoreError> {
    match way {
        NoticeWay::Slack | NoticeWay::Discord => Ok(way),
        _ => Err(CoreError::Invalid("this chat is not tied by a number")),
    }
}

impl Inner {
    /// Tells a number to a stranger who wrote while somebody waits. Outside of a wait they hear
    /// nothing, and so learn nothing of who waits.
    pub(super) async fn tell_number(
        &self,
        service: &Service,
        language: Language,
        said: Inbound,
    ) -> Result<(), CoreError> {
        let stale = said
            .at
            .is_some_and(|at| now() - at > i64::try_from(LASTS.as_millis()).unwrap_or(i64::MAX));
        if said.forwarded || stale || matches!(said.said, Said::Press { .. }) {
            return Ok(());
        }
        let way = service.way();
        let at = Instant::now();
        let number = self.chats().waits.heard(way, &said.chat, &said.user, at)?;
        let Some(number) = number else {
            return Ok(());
        };
        if self.notices.heard.admit(&said.chat, at).is_err() {
            return Ok(());
        }
        let [before, after] = words::of(language).tie_number;
        let text = format!("{before}{number}{after}");
        let sent = service.send(&said.chat, &text, &[]).await;
        self.chats().waits.answered(way, &said.chat, sent.is_ok());
        if let Err(error) = sent {
            log("could not answer who wants to tie a chat", &error);
        }
        Ok(())
    }
}

impl Core {
    /// Begins to wait for the chat of whoever asks, who is at the window of Slack or of Discord.
    ///
    /// # Errors
    ///
    /// Fails for another way, or when the system gives no randomness.
    pub fn await_chat(&self, way: NoticeWay, person: &PersonId) -> Result<(), CoreError> {
        let way = by_number(way)?;
        let mut state = self.inner.chats();
        state.waits.begin(way, person, Instant::now(), false)
    }

    /// Stops waiting, when the window is closed.
    pub fn end_chat_wait(&self, way: NoticeWay, person: &PersonId) {
        self.inner.chats().waits.end(way, person);
    }

    /// Takes the number a person tapped, and ties to them the chat it was told to.
    ///
    /// # Errors
    ///
    /// Fails for another way, or when the database cannot be written.
    pub async fn pick_chat_number(
        &self,
        way: NoticeWay,
        person: PersonId,
        number: u8,
    ) -> Result<(), CoreError> {
        let way = by_number(way)?;
        let inner = &self.inner;
        let at = Instant::now();
        let right = {
            let mut state = inner.chats();
            if inner.notices.taps.admit(person.as_str(), at).is_err() {
                state.waits.refuse(way, &person);
                return Ok(());
            }
            state.waits.pick(way, &person, number, at)?
        };
        let Some((chat, user)) = right else {
            return Ok(());
        };
        let Some((service, language)) = inner.service(way).await? else {
            return Ok(());
        };
        let tied = Chat {
            way,
            person: person.clone(),
            chat: chat.clone(),
            user,
            language,
            fresh: false,
            heard_at: now(),
        };
        // One who meanwhile became another person's is not taken from them.
        if !inner.store.tie_free_chat(tied).await? {
            return Ok(());
        }
        let (people, _) = inner.store.people(now()).await?;
        let name = people.into_iter().find(|one| one.id == person);
        let name = name.map(|one| one.name).filter(|name| !name.is_empty());
        let words = words::of(language);
        let [before, after] = words.tied_as;
        let text = name.map_or_else(
            || words.tied.to_owned(),
            |name| format!("{before}{name}{after}"),
        );
        inner.say(&service, &chat, &text).await;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;

    const WAY: NoticeWay = NoticeWay::Slack;

    fn waiting(people: usize) -> Result<(Waits, Vec<PersonId>, Instant)> {
        let now = Instant::now();
        let mut waits = Waits::default();
        let people: Vec<_> = (0..people).map(|_| PersonId::random()).collect();
        for person in &people {
            waits.begin(WAY, person, now, false)?;
        }
        Ok((waits, people, now))
    }

    fn numbers(waits: &Waits, person: &PersonId, now: Instant) -> Vec<u8> {
        let status = waits.status(WAY, person, now);
        status.map(|status| status.numbers).unwrap_or_default()
    }

    fn failed(waits: &Waits, person: &PersonId, now: Instant) -> Option<TieFailure> {
        waits.status(WAY, person, now)?.failed
    }

    fn heard(waits: &mut Waits, chat: &str, now: Instant) -> Result<u8> {
        let number = waits.heard(WAY, chat, chat, now)?;
        number.context("nobody waited")
    }

    // Catches a window that shows numbers before anyone was told one, or the wrong count of them.
    #[test]
    fn three_numbers_show_once_somebody_wrote_and_the_true_one_is_among_them() -> Result<()> {
        let (mut waits, people, now) = waiting(1)?;
        assert_eq!(numbers(&waits, &people[0], now), Vec::<u8>::new());

        let told = heard(&mut waits, "D1", now)?;

        let shown = numbers(&waits, &people[0], now);
        assert_eq!(shown.len(), CHOICES);
        assert!(shown.contains(&told), "{shown:?}");
        assert!(shown.iter().all(|number| NUMBERS.contains(number)));
        // Writing again is told the same.
        assert_eq!(heard(&mut waits, "D1", now)?, told);
        Ok(())
    }

    // Catches a stranger who is told a number, or learns that somebody waits, outside a wait.
    #[test]
    fn nobody_is_told_a_number_where_nobody_waits() -> Result<()> {
        let now = Instant::now();
        let mut waits = Waits::default();
        assert_eq!(waits.heard(WAY, "D1", "U1", now)?, None);

        let person = PersonId::random();
        waits.begin(WAY, &person, now, false)?;
        assert_eq!(waits.heard(NoticeWay::Discord, "D1", "U1", now)?, None);
        assert_eq!(waits.heard(WAY, "D1", "U1", now + LASTS)?, None);
        assert_eq!(
            failed(&waits, &person, now + LASTS),
            Some(TieFailure::Expired)
        );
        Ok(())
    }

    // Catches two people of the server getting each other's chat.
    #[test]
    fn two_waits_share_no_number_and_a_tap_ties_only_its_own_chat() -> Result<()> {
        let (mut waits, people, now) = waiting(2)?;
        let mine = heard(&mut waits, "D1", now)?;
        let theirs = heard(&mut waits, "D2", now)?;
        assert_ne!(mine, theirs);
        let decoys: Vec<u8> = waits
            .0
            .iter()
            .flat_map(|wait| wait.decoys.clone())
            .collect();
        let mut all = decoys.clone();
        all.extend([mine, theirs]);
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), decoys.len() + 2);

        let tied = waits.pick(WAY, &people[0], mine, now)?;

        assert_eq!(tied, Some(("D1".to_owned(), "D1".to_owned())));
        assert_eq!(waits.status(WAY, &people[0], now), None);
        // The chat that was taken is no longer among the choices of the other.
        assert!(!numbers(&waits, &people[1], now).contains(&mine));
        Ok(())
    }

    // Catches a wrong or an old number that ties a chat, or a wait that keeps its numbers.
    #[test]
    fn a_wrong_number_ends_the_wait_and_begins_another() -> Result<()> {
        let (mut waits, people, now) = waiting(1)?;
        let told = heard(&mut waits, "D1", now)?;
        let shown = numbers(&waits, &people[0], now);
        let wrong = *shown.iter().find(|one| **one != told).context("no decoy")?;

        assert_eq!(waits.pick(WAY, &people[0], wrong, now)?, None);

        assert_eq!(failed(&waits, &people[0], now), Some(TieFailure::Missed));
        assert_eq!(numbers(&waits, &people[0], now), Vec::<u8>::new());
        // The old number is nothing now.
        assert_eq!(waits.pick(WAY, &people[0], told, now)?, None);
        Ok(())
    }

    // Catches a crowd that drowns the choices of a person in chats of others.
    #[test]
    fn a_fourth_chat_ends_the_wait_and_says_so() -> Result<()> {
        let (mut waits, people, now) = waiting(1)?;
        for chat in ["D1", "D2", "D3"] {
            heard(&mut waits, chat, now)?;
        }

        assert_eq!(waits.heard(WAY, "D4", "U4", now)?, None);

        assert_eq!(failed(&waits, &people[0], now), Some(TieFailure::Crowded));
        assert_eq!(numbers(&waits, &people[0], now), Vec::<u8>::new());
        assert_eq!(waits.heard(WAY, "D1", "D1", now)?, None);
        // Asked again, the person waits anew.
        waits.begin(WAY, &people[0], now, false)?;
        assert_eq!(failed(&waits, &people[0], now), None);
        Ok(())
    }

    // Catches a window opened twice that throws away the numbers already told.
    #[test]
    fn asking_again_keeps_an_open_wait_and_a_closed_window_ends_it() -> Result<()> {
        let (mut waits, people, now) = waiting(1)?;
        let told = heard(&mut waits, "D1", now)?;

        waits.begin(WAY, &people[0], now, false)?;
        assert!(numbers(&waits, &people[0], now).contains(&told));

        waits.end(WAY, &people[0]);
        assert_eq!(waits.heard(WAY, "D1", "D1", now)?, None);
        Ok(())
    }

    // Catches a bot that cannot answer and a window that goes on as if it had.
    #[test]
    fn a_chat_the_bot_could_not_answer_is_said_until_it_can() -> Result<()> {
        let (mut waits, people, now) = waiting(1)?;
        heard(&mut waits, "D1", now)?;

        waits.answered(WAY, "D1", false);
        assert_eq!(failed(&waits, &people[0], now), Some(TieFailure::Unsent));

        waits.answered(WAY, "D1", true);
        assert_eq!(failed(&waits, &people[0], now), None);
        Ok(())
    }
}
