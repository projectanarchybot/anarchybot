//! Tasks with more than one on them, and what each person may spend.

use anarchy_store::{
    AttachmentId, Handed, ItemId, MOST_DELIVERED, MessageId, NewMessage, PersonId, PersonUse,
    TaskTeam,
};

use crate::{Core, CoreError, notices::Happened, now, trimmed};

/// What one says when handing in or sending back.
const LONGEST_SAID: usize = 2_000;

impl Core {
    /// Who is on a task and what was handed in, as `person` sees it.
    ///
    /// # Errors
    ///
    /// Fails when the person sees no such task.
    pub async fn task_team(&self, person: PersonId, id: ItemId) -> Result<TaskTeam, CoreError> {
        Ok(self.inner.store.task_team(person, id).await?)
    }

    /// # Errors
    ///
    /// Fails when the person may not change the task, or whom they name cannot be on it.
    pub async fn join_task(
        &self,
        person: PersonId,
        id: ItemId,
        who: String,
        bot: bool,
    ) -> Result<(), CoreError> {
        let added = self.inner.store.join_task(person, id, who, bot, now());
        added.await?;
        self.inner.items_changed();
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the person may not do it, or nobody of that id is on the task.
    pub async fn leave_task(
        &self,
        person: PersonId,
        id: ItemId,
        who: String,
    ) -> Result<(), CoreError> {
        let left = self.inner.store.leave_task(person, id, who, now());
        left.await?;
        self.inner.items_changed();
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the person may not change the task.
    pub async fn lead_task(
        &self,
        person: PersonId,
        id: ItemId,
        who: String,
    ) -> Result<(), CoreError> {
        let led = self.inner.store.lead_task(person, id, who, now());
        led.await?;
        self.inner.items_changed();
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the person did not ask for the task.
    pub async fn finish_part(
        &self,
        person: PersonId,
        id: ItemId,
        who: String,
        done: bool,
    ) -> Result<(), CoreError> {
        let finished = self.inner.store.finish_part(person, id, who, done, now());
        finished.await?;
        self.inner.items_changed();
        Ok(())
    }

    /// Hands in a person's part, and tells who asked for the task.
    ///
    /// # Errors
    ///
    /// Fails when the text is too long, or the person has nothing to hand in there.
    pub async fn deliver(
        &self,
        person: PersonId,
        id: ItemId,
        text: &str,
        documents: Vec<String>,
    ) -> Result<(), CoreError> {
        if documents.len() > MOST_DELIVERED {
            return Err(CoreError::Invalid("that is too many files"));
        }
        let handed = Handed {
            id: AttachmentId::random().to_string(),
            text: trimmed(text, LONGEST_SAID)?,
            documents,
            at: now(),
        };
        let store = &self.inner.store;
        store.deliver(person.clone(), id.clone(), handed).await?;
        if let Some((asked, title)) = store.task_asker(id).await?
            && asked != person
        {
            let name = self.person_name_of(&person);
            self.inner.notices.happened(Happened::HandedIn {
                person: asked,
                name,
                title,
            });
        }
        self.inner.items_changed();
        Ok(())
    }

    /// Approves what was handed in, or sends it back saying what to change. A bot sent back works
    /// on those words.
    ///
    /// # Errors
    ///
    /// Fails when the person did not ask for the task, or it was already answered.
    pub async fn judge(
        &self,
        person: PersonId,
        delivery: String,
        approved: bool,
        why: &str,
    ) -> Result<(), CoreError> {
        let why = match approved {
            true => String::new(),
            false => trimmed(why, LONGEST_SAID)?,
        };
        let again = NewMessage {
            id: MessageId::random(),
            at: now(),
            text: why.clone(),
            answered: None,
            by: (!person.is_owner()).then_some(person.clone()),
            quotes: Vec::new(),
            uses: Vec::new(),
        };
        let inner = &self.inner;
        let order = inner.order.lock().await;
        let judged = inner
            .store
            .judge(person, delivery, approved, why, again.clone())
            .await?;
        if let Some((conversation_id, agent)) = judged.asked_again {
            inner.tell_message(&conversation_id, again, (None, None), Some(vec![agent]));
            drop(order);
            inner.follow_up(&conversation_id).await;
        }
        inner.items_changed();
        Ok(())
    }

    /// What each person spent this month and may spend.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn people_use(&self) -> Result<Vec<PersonUse>, CoreError> {
        Ok(self.inner.store.people_use(now()).await?)
    }

    /// # Errors
    ///
    /// Fails for a value that is no amount, or for who has no limit.
    pub async fn set_person_limit(
        &self,
        id: PersonId,
        limit_usd: Option<f64>,
    ) -> Result<(), CoreError> {
        if limit_usd.is_some_and(|limit| !limit.is_finite() || limit <= 0.0) {
            return Err(CoreError::Invalid("a limit is an amount above zero"));
        }
        self.inner.store.set_person_limit(id, limit_usd).await?;
        self.inner.tell(crate::Event::Workspace);
        Ok(())
    }

    fn person_name_of(&self, id: &PersonId) -> String {
        let names = self.person_names();
        let found = names.iter().find(|one| one.id == *id);
        found.map_or_else(String::new, |one| one.name.clone())
    }
}

impl crate::Inner {
    /// Asks whoever runs the server to raise the limit a person reached.
    pub(crate) async fn ask_for_more_room(&self, person: PersonId) {
        let names = {
            let names = self.people.read();
            std::sync::Arc::clone(&names.unwrap_or_else(std::sync::PoisonError::into_inner))
        };
        let found = names.iter().find(|one| one.id == person);
        let name = found.map_or_else(String::new, |one| one.name.clone());
        self.notices.happened(Happened::PersonAtLimit { name });
    }
}
