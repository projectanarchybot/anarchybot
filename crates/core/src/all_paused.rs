//! Pausing every bot at once: no turn starts, nothing runs by itself and nobody is called, while
//! what arrives waits in line.

use std::{
    collections::HashSet,
    sync::{
        self, Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use anarchy_store::{AutomationId, PausedTurns};

use crate::{Core, CoreError, Inner, now};

/// Whether every bot is paused, as the database says: looked at before a turn begins.
#[derive(Debug, Default)]
pub(crate) struct Pause {
    on: AtomicBool,
    /// The chats of other apps already told of this time.
    told: sync::Mutex<HashSet<String>>,
}

impl Pause {
    pub(crate) fn new(on: bool) -> Self {
        Self {
            on: AtomicBool::new(on),
            ..Self::default()
        }
    }

    pub(crate) fn on(&self) -> bool {
        self.on.load(Ordering::Relaxed)
    }

    fn set(&self, on: bool) {
        self.told().clear();
        self.on.store(on, Ordering::Relaxed);
    }

    /// Whether this chat is to be told now that the bots are paused.
    pub(crate) fn first_telling(&self, chat: &str) -> bool {
        self.on() && self.told().insert(chat.to_owned())
    }

    fn told(&self) -> sync::MutexGuard<'_, HashSet<String>> {
        // Nothing done under this lock can panic.
        self.told
            .lock()
            .unwrap_or_else(sync::PoisonError::into_inner)
    }
}

impl Core {
    /// Whether every bot is paused.
    #[must_use]
    pub fn bots_paused(&self) -> bool {
        self.inner.pause.on()
    }

    /// Pauses every bot: what each one was doing stops as when the person says so, to go on
    /// later, and the calls end. It outlasts a restart.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn pause_all(&self) -> Result<(), CoreError> {
        let inner = &self.inner;
        let held = {
            // No turn begins between the mark and the ones it stops.
            let _order = inner.order.lock().await;
            let held = inner.store.pause_all(now()).await?;
            inner.pause.set(true);
            held
        };
        inner.hang_up(|_, _| true).await;
        inner.carry_out(held).await;
        Ok(())
    }

    /// Lets every bot work again. What waited is answered at the pace of any line, and what
    /// happened meanwhile to an automation is one run of it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read or written.
    pub async fn resume_all(&self) -> Result<(), CoreError> {
        let inner = &self.inner;
        if !inner.pause.on() {
            return Ok(());
        }
        // Still paused, so the clock does not fire one by one what is being put together.
        inner.fire_what_waited().await?;
        let conversations = inner.store.resume_all(now()).await?;
        inner.pause.set(false);
        inner
            .carry_out(PausedTurns {
                conversations,
                ..PausedTurns::default()
            })
            .await;
        Ok(())
    }
}

impl Inner {
    /// Fires one run of each automation for all that was noted of it.
    async fn fire_what_waited(self: &Arc<Self>) -> Result<(), CoreError> {
        let (_, timed) = self.store.automation_clock().await?;
        if timed {
            self.note_times(now()).await?;
        }
        loop {
            let waiting: HashSet<AutomationId> = self
                .store
                .pending_events()
                .await?
                .into_iter()
                .map(|pending| pending.automation.plan.id)
                .collect();
            if waiting.is_empty() {
                return Ok(());
            }
            for id in waiting {
                let all = self.store.gathered(id).await?;
                self.fire_or_give_up(all).await?;
            }
        }
    }
}
