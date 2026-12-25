//! Old conversations that leave by themselves, for who turned that on. They are looked at by the
//! clock of the routines.

use std::sync::{Arc, atomic::Ordering};

use anarchy_store::{ConversationId, Leaving, PersonId, StoreError};

use crate::{Core, CoreError, Inner, log, notices::Happened, now};

/// How long apart the old conversations are looked at, when none is due.
const LOOKED_EVERY: i64 = 60 * 60 * 1000;
/// The times a person may choose, in months.
const CHOICES: [u32; 3] = [6, 12, 24];

impl Core {
    /// What the person chose, and which of their conversations are about to leave.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn leaving(&self, person: PersonId) -> Result<Leaving, CoreError> {
        Ok(self.inner.store.leaving(person, now()).await?)
    }

    /// Turns it on after `months` with nobody writing, or off, and looks at once.
    ///
    /// # Errors
    ///
    /// Fails when the time is not one that can be chosen, or cannot be saved.
    pub async fn leave_old(
        &self,
        person: PersonId,
        months: Option<u32>,
    ) -> Result<Leaving, CoreError> {
        if months.is_some_and(|months| !CHOICES.contains(&months)) {
            return Err(CoreError::Invalid("this time cannot be chosen"));
        }
        let inner = &self.inner;
        inner.store.leave_old(person.clone(), months).await?;
        inner.sweep_old(now()).await;
        self.leaving(person).await
    }

    /// The person wants a conversation that was about to leave to stay.
    ///
    /// # Errors
    ///
    /// Fails when it is not theirs.
    pub async fn keep_old(
        &self,
        person: PersonId,
        conversation_id: ConversationId,
    ) -> Result<Leaving, CoreError> {
        let store = &self.inner.store;
        store
            .keep_old(person.clone(), conversation_id, now())
            .await?;
        self.leaving(person).await
    }
}

impl Inner {
    /// When the old conversations are next to be looked at, when anyone turned that on.
    pub(crate) async fn next_old_at(&self) -> Result<Option<i64>, StoreError> {
        let looked = self.looked_old.load(Ordering::Relaxed);
        let due = self.store.next_old_at().await?;
        Ok(due.map(|due| due.min(looked.saturating_add(LOOKED_EVERY))))
    }

    /// Looks at them when it is time to.
    pub(crate) async fn look_at_old(self: &Arc<Self>, at: i64) {
        match self.next_old_at().await {
            Ok(Some(next)) if next <= at => self.sweep_old(at).await,
            Ok(_) => {}
            Err(error) => log("could not look at the old conversations", &error),
        }
    }

    async fn sweep_old(self: &Arc<Self>, at: i64) {
        self.looked_old.store(at, Ordering::Relaxed);
        let order = self.order.lock().await;
        let swept = match self.store.sweep_old(at).await {
            Ok(swept) => swept,
            Err(error) => return log("could not look at the old conversations", &error),
        };
        let mut gone = Vec::new();
        for (id, removed) in swept.gone {
            self.let_go(&id, removed).await;
            gone.push(id);
        }
        drop(order);
        for id in gone {
            if let Err(error) = self.after_removal(&id).await {
                log("could not delete what a conversation left", &error);
            }
        }
        for (person, count) in swept.told {
            self.notices.happened(Happened::Leaving { person, count });
        }
    }
}
