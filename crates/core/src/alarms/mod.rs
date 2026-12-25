//! The alarms and timers of the phones of a person. The clock is the phone's: the server only asks
//! it, waits for what it says, and keeps nothing.

pub(crate) mod tools;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use anarchy_store::{AlarmAskId, BrowserId, PersonId};
use serde::{Deserialize, Serialize};
use tokio::{sync::oneshot, time::timeout};

use crate::{Core, CoreError, Event, IDLE_END, Inner, log, now};

/// How the app of a phone is named among the devices of a person (crates/server/src/access.rs). The
/// watch is another name, and has no alarms of ours.
pub const PHONE_APP: &str = "anarchy · Android";
/// Alarms taken from one answer of a phone.
const MOST_ALARMS: usize = 50;
/// Characters of what an alarm is for.
pub(crate) const LONGEST_LABEL: usize = 100;

/// What a phone is asked to do with its alarms.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "do", rename_all = "camelCase")]
pub enum AlarmAsk {
    Set {
        /// `HH:MM`, the next one, or `YYYY-MM-DDTHH:MM`, in the time of the phone.
        #[serde(skip_serializing_if = "Option::is_none")]
        at: Option<String>,
        /// A timer of so long, instead of `at`.
        #[serde(skip_serializing_if = "Option::is_none")]
        minutes: Option<u32>,
        label: String,
    },
    List,
    Remove {
        alarm: String,
    },
}

/// One ask, told apart from the others: a phone may hear of it twice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AlarmAsked {
    pub id: AlarmAskId,
    #[serde(flatten)]
    pub ask: AlarmAsk,
}

/// Why a phone did not do what it was asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AlarmProblem {
    /// The system does not let the app set alarms.
    Permission,
    /// The app may show no notice, so nothing would ring.
    Notices,
    /// The time already passed.
    Past,
    /// There is no such alarm on it.
    Missing,
    /// It keeps as many as it takes.
    Full,
    /// The time was not understood.
    Invalid,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Alarm {
    pub id: String,
    /// When it rings, as the phone reads it.
    pub when: String,
    #[serde(default)]
    pub label: String,
}

/// What a phone says of an ask. After one that was done, `alarms` holds what it was about: the one
/// set, the one taken away, or all of them when asked which there are.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct AlarmAnswer {
    #[serde(default)]
    pub problem: Option<AlarmProblem>,
    #[serde(default)]
    pub alarms: Vec<Alarm>,
}

#[derive(Debug)]
struct Waiting {
    browser: BrowserId,
    asked: AlarmAsked,
    answer: oneshot::Sender<AlarmAnswer>,
}

/// The asks no phone has answered yet.
#[derive(Debug, Default)]
pub(crate) struct Handsets(Mutex<HashMap<AlarmAskId, Waiting>>);

impl Handsets {
    fn all(&self) -> MutexGuard<'_, HashMap<AlarmAskId, Waiting>> {
        // Nothing done under this lock can panic halfway.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Takes the ask away however the wait ends, so that a phone that shows up late does nothing.
struct Forget<'a>(&'a Handsets, AlarmAskId);

impl Drop for Forget<'_> {
    fn drop(&mut self) {
        self.0.all().remove(&self.1);
    }
}

impl Core {
    /// What waits for this phone, told to it as it connects.
    #[must_use]
    pub fn alarm_asks(&self, browser: &BrowserId) -> Vec<AlarmAsked> {
        let waiting = self.inner.handsets.all();
        let of = waiting.values().filter(|one| one.browser == *browser);
        of.map(|one| one.asked.clone()).collect()
    }

    /// What a phone says it did. Only the phone that was asked may say it, and only once.
    ///
    /// # Errors
    ///
    /// Fails when nothing waits for it any more.
    pub fn alarm_done(
        &self,
        browser: &BrowserId,
        id: &AlarmAskId,
        mut answer: AlarmAnswer,
    ) -> Result<(), CoreError> {
        let mut waiting = self.inner.handsets.all();
        let of_it = waiting.get(id).is_some_and(|one| one.browser == *browser);
        let found = of_it.then(|| waiting.remove(id)).flatten();
        drop(waiting);
        let found = found.ok_or(CoreError::Invalid("nothing waits for this"))?;
        answer.alarms.truncate(MOST_ALARMS);
        for alarm in &mut answer.alarms {
            alarm.label = alarm.label.chars().take(LONGEST_LABEL).collect();
        }
        // Failing means who asked stopped waiting.
        let _ = found.answer.send(answer);
        Ok(())
    }
}

impl Inner {
    /// Whether the person has a phone to set an alarm on.
    pub(crate) async fn has_phone(&self, person: &PersonId) -> bool {
        match self.phones_of(person).await {
            Ok(phones) => !phones.is_empty(),
            Err(error) => {
                log("could not read the phones of a person", &error);
                false
            }
        }
    }

    /// The phones of a person, the one used last first.
    pub(crate) async fn phones_of(&self, person: &PersonId) -> Result<Vec<BrowserId>, CoreError> {
        let browsers = self.store.browsers(now() - IDLE_END).await?;
        let theirs = browsers
            .into_iter()
            .filter(|one| one.person_id == *person && !one.extension && one.name == PHONE_APP);
        Ok(theirs.map(|one| one.id).collect())
    }

    /// Asks one phone and waits for it, `None` when it says nothing in time. A phone whose app is
    /// open hears it at once, and one that is closed is woken by what delivers its notices.
    pub(crate) async fn ask_phone(
        self: &Arc<Self>,
        person: &PersonId,
        phone: BrowserId,
        ask: AlarmAsk,
    ) -> Option<AlarmAnswer> {
        let asked = AlarmAsked {
            id: AlarmAskId::random(),
            ask,
        };
        let (answer, answered) = oneshot::channel();
        let waiting = Waiting {
            browser: phone.clone(),
            asked: asked.clone(),
            answer,
        };
        let _forget = Forget(&self.handsets, asked.id.clone());
        self.handsets.all().insert(asked.id.clone(), waiting);
        self.tell(Event::AlarmAsked {
            browser: phone.clone(),
            asked: asked.clone(),
        });
        if let Err(error) = self.wake_phone(person, &phone, self.alarm_wait).await {
            log("could not wake a phone", &error);
        }
        timeout(self.alarm_wait, answered).await.ok()?.ok()
    }
}
