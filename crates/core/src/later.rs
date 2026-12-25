//! Messages kept to be sent at an hour. The clock of the server sends each once, as if the person
//! had just written it; one no bot can answer stays with its text, and the person is told.

use std::sync::Arc;

use anarchy_store::{ConversationId, May, MessageId, Named, NewMessage, PersonId, Role, Scheduled};

use crate::{
    Core, CoreError, Event, Inner, LONGEST_MESSAGE, Request, accepted, log, notices::Happened, now,
    sender,
};

/// How far ahead a message may be kept.
const FURTHEST: i64 = 2 * 366 * 24 * 60 * 60 * 1000;
/// A request written for a moment that just passed still counts.
const LATE: i64 = 60 * 1000;

fn ahead(at: i64) -> Result<i64, CoreError> {
    let from = now();
    if at < from - LATE || at > from + FURTHEST {
        return Err(CoreError::Invalid("choose an hour ahead"));
    }
    Ok(at)
}

impl Core {
    /// Keeps a message of the person to be sent at an hour.
    ///
    /// # Errors
    ///
    /// Fails when the message or the hour is not valid, or too many are kept.
    pub async fn schedule(
        &self,
        conversation_id: ConversationId,
        request: Request,
        at: i64,
    ) -> Result<(), CoreError> {
        let message = accepted(request)?;
        let person = sender(&message);
        let kept = Scheduled {
            id: message.id,
            conversation_id: conversation_id.clone(),
            person: person.clone(),
            text: message.text,
            at: ahead(at)?,
            failed: false,
        };
        self.inner.store.schedule(kept).await?;
        self.inner.tell_scheduled(conversation_id, person).await
    }

    /// Changes what one kept for later says or when it goes.
    ///
    /// # Errors
    ///
    /// Fails when it was sent or taken away, or the text or the hour is not valid.
    pub async fn reschedule(
        &self,
        conversation_id: ConversationId,
        person: PersonId,
        id: MessageId,
        text: String,
        at: i64,
    ) -> Result<(), CoreError> {
        if text.trim().is_empty() || text.len() > LONGEST_MESSAGE {
            return Err(CoreError::Invalid("the message is empty or too long"));
        }
        let kept = Scheduled {
            id,
            conversation_id: conversation_id.clone(),
            person: person.clone(),
            text,
            at: ahead(at)?,
            failed: false,
        };
        self.inner.store.reschedule(kept).await?;
        self.inner.tell_scheduled(conversation_id, person).await
    }

    /// Takes away one kept for later.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn unschedule(
        &self,
        conversation_id: ConversationId,
        person: PersonId,
        id: MessageId,
    ) -> Result<(), CoreError> {
        let store = &self.inner.store;
        store
            .unschedule(conversation_id.clone(), person.clone(), id)
            .await?;
        self.inner.tell_scheduled(conversation_id, person).await
    }

    /// Sends what was kept for an hour that has come. The server does it by itself.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn send_scheduled(&self, at: i64) -> Result<(), CoreError> {
        self.inner.send_scheduled(at).await
    }
}

impl Inner {
    /// Tells the tabs of a person what they keep for later in a conversation, and lets the clock
    /// look again at what comes next.
    async fn tell_scheduled(
        &self,
        conversation_id: ConversationId,
        person: PersonId,
    ) -> Result<(), CoreError> {
        let scheduled = self
            .store
            .scheduled(conversation_id.clone(), person.clone())
            .await?;
        self.tell(Event::Scheduled {
            person,
            conversation_id,
            scheduled,
        });
        self.rescheduled.notify_one();
        Ok(())
    }

    pub(crate) async fn send_scheduled(self: &Arc<Self>, at: i64) -> Result<(), CoreError> {
        for one in self.store.due_scheduled(at).await? {
            let (conversation_id, person) = (one.conversation_id.clone(), one.person.clone());
            if let Err(error) = self.send_one(one).await {
                log("could not send a message kept for later", &error);
            }
            self.tell_scheduled(conversation_id, person).await?;
        }
        Ok(())
    }

    /// Sends one, or keeps it as failed and says so when nobody would answer it.
    async fn send_one(self: &Arc<Self>, one: Scheduled) -> Result<(), CoreError> {
        let message = NewMessage {
            id: one.id.clone(),
            at: now(),
            text: one.text,
            answered: None,
            by: (one.person != PersonId::owner()).then(|| one.person.clone()),
            quotes: Vec::new(),
            uses: Vec::new(),
        };
        let conversation_id = one.conversation_id;
        let sent = self.send_kept(&conversation_id, &one.person, message).await;
        if let Err(error) = sent {
            self.store.fail_scheduled(one.id).await?;
            self.notices.happened(Happened::NotSent {
                conversation_id,
                person: one.person,
            });
            return Err(error);
        }
        Ok(())
    }

    async fn send_kept(
        self: &Arc<Self>,
        conversation_id: &ConversationId,
        person: &PersonId,
        message: NewMessage,
    ) -> Result<(), CoreError> {
        // The hour may come long after the message was written, and who wrote it may have left,
        // been lowered to only reading or stopped seeing the conversation since.
        let role = self.store.role_of(person.clone()).await?;
        let things = vec![Named::Conversation(conversation_id.clone())];
        let sees = self.store.may(person.clone(), things).await?;
        if role < Some(Role::Member) || sees.first() == Some(&May::Nothing) {
            return Err(CoreError::Invalid("this person may no longer write there"));
        }
        let (_, (answering, _)) = self.answerers(conversation_id, &message, None).await?;
        if answering.is_empty() {
            return Err(CoreError::Invalid("no bot is there to answer"));
        }
        self.send_as(conversation_id.clone(), message, None, true)
            .await
    }
}
