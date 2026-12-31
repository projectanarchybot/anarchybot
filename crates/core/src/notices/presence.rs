//! Who is at a computer and what they looked at: a notice about a conversation waits a little for
//! whoever is there, and what was seen in one place goes down in the others.

use std::{
    collections::{HashMap, HashSet},
    time::{Duration, Instant},
};

use anarchy_store::{ConversationId, PersonId};

/// A page in sight and touched this lately has somebody in front of it.
const TOUCHED_LATELY: Duration = Duration::from_secs(2 * 60);
/// How long a notice waits for whoever is there to see it by themselves.
pub(super) const HELD_FOR: Duration = Duration::from_secs(30);
/// What was looked at is forgotten after this, when there is much of it.
const REMEMBERED: Duration = Duration::from_secs(60 * 60);
const MOST_REMEMBERED: usize = 512;

/// Who a notice goes to now.
#[derive(Debug, Clone)]
pub(super) enum To {
    /// Everybody but those who are given some time first.
    AllBut(HashSet<PersonId>),
    /// The one whose time is over.
    Only(PersonId),
}

impl To {
    pub(super) fn takes(&self, person: &PersonId) -> bool {
        match self {
            Self::AllBut(held) => !held.contains(person),
            Self::Only(one) => one == person,
        }
    }
}

#[derive(Debug)]
struct Page {
    person: PersonId,
    showing: Option<ConversationId>,
    touched: Option<Instant>,
}

#[derive(Debug, Default)]
pub(super) struct Presence {
    pages: HashMap<u64, Page>,
    looked: HashMap<(PersonId, ConversationId), Instant>,
    /// The conversations whose notices are up on the devices of each person.
    told: HashMap<PersonId, HashSet<ConversationId>>,
}

impl Presence {
    /// Notes what a page shows and whether somebody is at it: `here` is absent when the page did
    /// not say. Returns the conversations that were just looked at, to be taken down elsewhere.
    pub(super) fn watching(
        &mut self,
        page: u64,
        person: &PersonId,
        showing: Option<ConversationId>,
        here: Option<bool>,
        now: Instant,
    ) -> Vec<ConversationId> {
        let kept = self.pages.entry(page).or_insert_with(|| Page {
            person: person.clone(),
            showing: None,
            touched: None,
        });
        if let Some(here) = here {
            kept.touched = here.then_some(now);
        }
        if kept.showing == showing {
            return Vec::new();
        }
        let left = std::mem::replace(&mut kept.showing, showing.clone());
        let seen: Vec<ConversationId> = left.into_iter().chain(showing).collect();
        if self.looked.len() >= MOST_REMEMBERED {
            self.looked
                .retain(|_, at| now.saturating_duration_since(*at) < REMEMBERED);
        }
        for conversation in &seen {
            self.looked
                .insert((person.clone(), conversation.clone()), now);
        }
        seen
    }

    /// A page that went away shows nothing and has nobody at it.
    pub(super) fn left(&mut self, page: u64, now: Instant) -> Option<(PersonId, ConversationId)> {
        let page = self.pages.remove(&page)?;
        let showing = page.showing?;
        self.looked
            .insert((page.person.clone(), showing.clone()), now);
        Some((page.person, showing))
    }

    /// Whether the owner has it on screen.
    pub(super) fn owner_shows(&self, conversation: &ConversationId) -> bool {
        self.pages
            .values()
            .any(|page| page.person.is_owner() && page.showing.as_ref() == Some(conversation))
    }

    pub(super) fn at_computer(&self, now: Instant) -> HashSet<PersonId> {
        let lately = |at: Instant| now.saturating_duration_since(at) < TOUCHED_LATELY;
        self.pages
            .values()
            .filter(|page| page.touched.is_some_and(lately))
            .map(|page| page.person.clone())
            .collect()
    }

    /// The people who have this conversation on a screen right now.
    pub(super) fn watching_of(&self, conversation: &ConversationId) -> Vec<PersonId> {
        let showing = self
            .pages
            .values()
            .filter(|page| page.showing.as_ref() == Some(conversation));
        showing.map(|page| page.person.clone()).collect()
    }

    /// Whether a person saw a conversation from `since` on.
    pub(super) fn saw(
        &self,
        person: &PersonId,
        conversation: &ConversationId,
        since: Instant,
    ) -> bool {
        let shown = self
            .pages
            .values()
            .any(|page| page.person == *person && page.showing.as_ref() == Some(conversation));
        shown
            || self
                .looked
                .get(&(person.clone(), conversation.clone()))
                .is_some_and(|at| *at >= since)
    }

    pub(super) fn told(&mut self, person: &PersonId, conversation: &ConversationId) {
        self.told
            .entry(person.clone())
            .or_default()
            .insert(conversation.clone());
    }

    /// Whether a notice of the conversation is up for the person, which it is not from now on.
    pub(super) fn take_told(&mut self, person: &PersonId, conversation: &ConversationId) -> bool {
        self.told
            .get_mut(person)
            .is_some_and(|told| told.remove(conversation))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_in_sight_and_touched_lately_has_somebody_at_it() {
        let (mut presence, start) = (Presence::default(), Instant::now());
        let person = PersonId::owner();
        presence.watching(1, &person, None, Some(true), start);

        assert!(presence.at_computer(start).contains(&person));
        assert!(presence.at_computer(start + TOUCHED_LATELY).is_empty());
        presence.watching(1, &person, None, Some(false), start);
        assert!(presence.at_computer(start).is_empty());
    }

    #[test]
    fn what_was_shown_counts_as_seen_from_then_on() {
        let (mut presence, start) = (Presence::default(), Instant::now());
        let (person, one) = (PersonId::owner(), ConversationId::random());
        let later = start + Duration::from_secs(10);

        let seen = presence.watching(1, &person, Some(one.clone()), None, start);
        assert_eq!(seen, std::slice::from_ref(&one));
        assert!(presence.owner_shows(&one));
        // Saying the same again is nothing new.
        assert!(
            presence
                .watching(1, &person, Some(one.clone()), Some(true), start)
                .is_empty()
        );
        assert_eq!(presence.left(1, start), Some((person.clone(), one.clone())));
        assert!(presence.saw(&person, &one, start));
        assert!(!presence.saw(&person, &one, later));
        assert!(presence.at_computer(start).is_empty());
    }

    #[test]
    fn a_notice_put_up_is_taken_down_once() {
        let mut presence = Presence::default();
        let (person, one) = (PersonId::owner(), ConversationId::random());

        assert!(!presence.take_told(&person, &one));
        presence.told(&person, &one);
        assert!(presence.take_told(&person, &one));
        assert!(!presence.take_told(&person, &one));
    }
}
