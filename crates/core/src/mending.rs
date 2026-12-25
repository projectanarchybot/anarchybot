//! Mending the last message of a person, going back to how it was, and taking away what was said.

use std::sync::Arc;

use anarchy_store::{AttachmentId, ConversationId, MessageId, NewMessage, PersonId, TurnId};

use crate::{Core, CoreError, Event, Inner, Request, accepted, log, now, sender};

impl Core {
    /// Puts what `request` says where the person's message `of` was, stops what was being
    /// answered and answers the new words. What came before is kept, and no bot reads it.
    ///
    /// # Errors
    ///
    /// Fails when the message is not theirs, is not the last one anyone wrote, or a request of
    /// its answer still waits.
    pub async fn mend(
        &self,
        conversation_id: ConversationId,
        of: MessageId,
        request: Request,
    ) -> Result<(), CoreError> {
        let message = accepted(request)?;
        let inner = &self.inner;
        let store = &inner.store;
        let old = store
            .to_mend(conversation_id.clone(), of.clone(), sender(&message))
            .await?;
        let (_, (answering, answered)) = inner.answerers(&conversation_id, &message, None).await?;
        let message = NewMessage {
            answered,
            quotes: old.quotes,
            uses: old.uses,
            ..message
        };
        let order = inner.order.lock().await;
        let mended = store
            .mend(conversation_id.clone(), of, message, answering)
            .await?;
        inner.stop_answers(mended.running).await;
        inner.read_anew(&conversation_id);
        drop(order);
        // Not waited for: telling who is at work waits for the answer to the new words to begin.
        let after = Arc::clone(inner);
        inner.spawn(async move { after.follow_up(&conversation_id).await });
        inner.delete_later();
        Ok(())
    }

    /// Shows the version `version`, counted from 1, of a message `person` mended.
    ///
    /// # Errors
    ///
    /// Fails when the message is not theirs, something was said after it, or an answer or a
    /// request is under way.
    pub async fn show_version(
        &self,
        conversation_id: ConversationId,
        message_id: MessageId,
        version: u32,
        person: PersonId,
    ) -> Result<(), CoreError> {
        let inner = &self.inner;
        let order = inner.order.lock().await;
        inner
            .store
            .show_version(conversation_id.clone(), message_id, version, person, now())
            .await?;
        inner.read_anew(&conversation_id);
        drop(order);
        inner.follow_up(&conversation_id).await;
        inner.delete_later();
        Ok(())
    }

    /// Takes away a message of the person, or only one file of it, with what was answered. There
    /// is no going back.
    ///
    /// # Errors
    ///
    /// Fails when `person` neither wrote it nor owns the conversation.
    pub async fn erase(
        &self,
        conversation_id: ConversationId,
        message_id: MessageId,
        file: Option<AttachmentId>,
        person: PersonId,
    ) -> Result<(), CoreError> {
        let inner = &self.inner;
        let order = inner.order.lock().await;
        let erased = inner
            .store
            .erase(conversation_id.clone(), message_id, file, person, now())
            .await?;
        inner.stop_answers(erased.running).await;
        for file in &erased.files {
            // What a failure leaves behind goes at the next start.
            if let Err(error) = inner.files.remove(&conversation_id, file).await {
                log("could not delete a file taken away", &error);
            }
        }
        if let Some(emptied) = erased.emptied {
            inner.let_go(&conversation_id, emptied).await;
            drop(order);
            inner.after_removal(&conversation_id).await?;
        } else {
            inner.read_anew(&conversation_id);
            drop(order);
            inner.tell(Event::Files);
            inner.follow_up(&conversation_id).await;
        }
        inner.tell(Event::Memory);
        // Nothing of it stays in a file of the database either.
        inner.store.scrub().await?;
        inner.delete_later();
        Ok(())
    }
}

impl Inner {
    /// Stops answers whose words are no longer what was asked.
    async fn stop_answers(&self, running: Vec<TurnId>) {
        for turn in running {
            self.signals(turn).await.stop.cancel();
        }
        self.turns_ended();
    }

    /// Has who shows the conversation read it anew.
    fn read_anew(&self, conversation_id: &ConversationId) {
        self.tell(Event::Rewritten {
            conversation_id: conversation_id.clone(),
        });
    }

    /// Deletes, without being waited for, what the engines kept of what went.
    pub(crate) fn delete_later(self: &Arc<Self>) {
        let inner = Arc::clone(self);
        self.spawn(async move { inner.delete_records().await });
    }
}
