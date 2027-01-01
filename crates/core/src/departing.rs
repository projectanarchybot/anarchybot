//! A person who erases their own account: the days they have to come back, and what is done when
//! those are over. The sound of old recordings and the old lines of the record of who entered go
//! by the same clock.

use std::pin::Pin;

use anarchy_store::{BrowserId, Departure, PersonId, Stayed};

use crate::{Core, CoreError, Event, Inner, log, notices::Happened, now};

const MOST_AUDIO_DAYS: u32 = 3650;

/// The browsers an erased account had, once it is erased.
type Erasing<'a> = Pin<Box<dyn Future<Output = Result<Vec<BrowserId>, CoreError>> + Send + 'a>>;

impl Core {
    /// Has the account of `person` erased some days from now, unless they come back. What runs by
    /// itself for them stands still, and they only read meanwhile.
    ///
    /// # Errors
    ///
    /// Fails for the owner of the server, a guest or someone who already left.
    pub async fn ask_to_leave(&self, person: PersonId) -> Result<Departure, CoreError> {
        let inner = &self.inner;
        let departure = inner.store.ask_to_leave(person.clone(), now()).await?;
        inner.stop_barred().await?;
        let name = inner.written_name(&person);
        for told in &departure.told {
            inner.notices.happened(Happened::PersonLeaving {
                person: told.clone(),
                name: name.clone(),
            });
        }
        inner.tell_departing();
        Ok(departure)
    }

    /// Keeps the account of `person` after all, and puts back what stood still.
    ///
    /// # Errors
    ///
    /// Fails when the account was not to be erased.
    pub async fn stay(&self, person: PersonId) -> Result<Stayed, CoreError> {
        let inner = &self.inner;
        let stayed = inner.store.stay(person).await?;
        for routine in &stayed.routines {
            inner.schedule_again(routine).await?;
        }
        inner.tell_departing();
        inner.rescheduled.notify_one();
        inner.wake.notify_one();
        Ok(stayed)
    }

    /// When the account of `person` is to be erased, when it is.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn leaves_at(&self, person: PersonId) -> Result<Option<i64>, CoreError> {
        Ok(self.inner.store.leaves_at(person).await?)
    }

    /// After how many days the recordings of `person` go. `None` keeps them.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn audio_days(&self, person: PersonId) -> Result<Option<u32>, CoreError> {
        Ok(self.inner.store.audio_days(person).await?)
    }

    /// # Errors
    ///
    /// Fails when the days are none that can be, or cannot be saved.
    pub async fn set_audio_days(
        &self,
        person: PersonId,
        days: Option<u32>,
    ) -> Result<(), CoreError> {
        if days.is_some_and(|days| !(1..=MOST_AUDIO_DAYS).contains(&days)) {
            return Err(CoreError::Invalid(
                "recordings are kept from a day to ten years",
            ));
        }
        Ok(self.inner.store.set_audio_days(person, days).await?)
    }

    /// Erases the account of `person` at once. Returns the browsers that ended with it.
    ///
    /// # Errors
    ///
    /// Fails when there is no such person besides the owner.
    pub fn erase_now(&self, person: PersonId) -> Erasing<'_> {
        // Apart on the heap: it is long, and what may call it would carry all of it on the stack.
        Box::pin(self.carry_out_erasing(person))
    }

    async fn carry_out_erasing(&self, person: PersonId) -> Result<Vec<BrowserId>, CoreError> {
        let inner = &self.inner;
        // While their sign-ins are still here to be taken back at each service.
        inner.drop_accounts_of(&person).await?;
        // One by one, for the turns to stop and the files to go with each.
        for conversation in inner.store.conversations_owned(person.clone()).await? {
            inner.remove_conversation(conversation, None).await?;
        }
        let gone = inner.store.erase_person(person.clone(), now()).await?;
        inner.stop_barred().await?;
        inner.sweep_browsers().await?;
        self.forget_heard(&person).await?;
        inner.read_people().await?;
        inner.drop_gone_documents().await;
        inner.settle_every_bin_file().await?;
        inner.engines.forget_warm();
        inner.tell_departing();
        Ok(gone.browsers)
    }

    /// Erases every account whose days to come back are over. Returns the browsers that ended
    /// with them.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read or written.
    pub async fn erase_the_due(&self) -> Result<Vec<BrowserId>, CoreError> {
        let mut ended = Vec::new();
        for person in self.inner.store.due_to_leave(now()).await? {
            ended.extend(self.erase_now(person).await?);
        }
        Ok(ended)
    }
}

impl Inner {
    /// Has the screens read again what a person who leaves or stays had running.
    fn tell_departing(&self) {
        self.tell(Event::Workspace);
        self.tell(Event::Routines);
        self.automations_changed();
    }

    /// Deletes the sound of the recordings past their person's days, and the old lines of the
    /// record of who entered.
    pub(crate) async fn forget_old(&self) {
        if let Err(error) = self.forget_old_audio().await {
            log("could not delete old recordings", &error);
        }
        if let Err(error) = self.store.forget_entries(now()).await {
            log("could not forget old entries", &error);
        }
    }

    async fn forget_old_audio(&self) -> Result<(), CoreError> {
        loop {
            let taken = self.store.take_old_audio(now()).await?;
            if taken.is_empty() {
                return Ok(());
            }
            let mut changed = Vec::new();
            for (conversation, attachment) in taken {
                self.files.remove(&conversation, &attachment).await?;
                if !changed.contains(&conversation) {
                    changed.push(conversation);
                }
            }
            self.tell(Event::Files);
            for conversation in changed {
                self.tell_attachments(conversation).await?;
            }
        }
    }
}
