//! What is of one browser: how it looks, and whether a conversation was last spoken from it. Kept
//! only in memory, and only while a tab of it is open.

use std::{
    collections::{HashMap, HashSet},
    sync::{Mutex, MutexGuard, PoisonError},
};

use anarchy_store::{BrowserId, ConversationId, PersonId};
use serde::Deserialize;

use crate::Core;

/// How the app looks in one browser.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Look {
    /// `light`, `dark` or `system`.
    pub theme: String,
    /// `pt` or `en`.
    pub language: String,
    /// `normal`, `large` or `larger`.
    pub letters: String,
    /// The apps its menu shows before the person arranges it, which only the screen knows.
    #[serde(default)]
    pub menu: Vec<String>,
}

/// One browser with a tab open.
#[derive(Debug)]
struct Open {
    person: PersonId,
    look: Look,
    tabs: HashSet<u64>,
}

#[derive(Debug, Default)]
pub(crate) struct Devices {
    open: Mutex<HashMap<BrowserId, Open>>,
    spoke: Mutex<HashMap<ConversationId, BrowserId>>,
}

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    // Nothing done under these locks can panic.
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Devices {
    pub(crate) fn look(&self, browser: &BrowserId) -> Option<Look> {
        held(&self.open).get(browser).map(|open| open.look.clone())
    }

    /// Whether the person has the app open somewhere.
    pub(crate) fn present(&self, person: &PersonId) -> bool {
        held(&self.open).values().any(|open| open.person == *person)
    }

    pub(crate) fn change(&self, browser: &BrowserId, change: impl FnOnce(&mut Look)) {
        if let Some(open) = held(&self.open).get_mut(browser) {
            change(&mut open.look);
        }
    }

    /// The browser a conversation was last spoken from.
    pub(crate) fn spoken_from(&self, conversation: &ConversationId) -> Option<BrowserId> {
        held(&self.spoke).get(conversation).cloned()
    }

    pub(crate) fn spoke(&self, conversation: ConversationId, browser: Option<BrowserId>) {
        let mut spoke = held(&self.spoke);
        match browser {
            Some(browser) => spoke.insert(conversation, browser),
            None => spoke.remove(&conversation),
        };
    }
}

impl Core {
    /// A tab says how its browser looks, when it connects and when that changes.
    pub fn device(&self, person: PersonId, browser: BrowserId, tab: u64, look: Look) {
        let mut open = held(&self.inner.devices.open);
        let kept = open.entry(browser).or_insert_with(|| Open {
            person: person.clone(),
            look: look.clone(),
            tabs: HashSet::new(),
        });
        (kept.person, kept.look) = (person, look);
        kept.tabs.insert(tab);
    }

    /// A tab closed: with no tab left, what is of its browser cannot be changed.
    pub fn device_left(&self, browser: &BrowserId, tab: u64) {
        let mut open = held(&self.inner.devices.open);
        if let Some(kept) = open.get_mut(browser) {
            kept.tabs.remove(&tab);
            if kept.tabs.is_empty() {
                open.remove(browser);
            }
        }
    }

    /// A message of a person is on its way from this browser, or from none.
    pub fn spoke_from(&self, conversation: ConversationId, browser: Option<BrowserId>) {
        self.inner.devices.spoke(conversation, browser);
    }
}
