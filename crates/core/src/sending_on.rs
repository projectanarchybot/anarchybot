//! An answer of a bot sent on to groups: there it is a message of the person, which says whose
//! words they are and where they were written.

use anarchy_store::{
    Attachment, AttachmentId, ConversationId, Message, MessageId, NewMessage, PersonId, Sendable,
    SentOn,
};

use crate::{Core, CoreError, Event, Inner, log, now};

/// Groups one answer goes to at once.
const MOST_GROUPS: usize = 10;

impl Core {
    /// Sends an answer on to each of `targets`, with the id its copy will have there. Who sends
    /// has to see the conversation it is in and may write in each target.
    ///
    /// # Errors
    ///
    /// Fails when there is no such answer, or its files cannot be copied.
    pub async fn send_on(
        &self,
        conversation_id: ConversationId,
        message_id: MessageId,
        targets: Vec<(ConversationId, MessageId)>,
        person: PersonId,
    ) -> Result<(), CoreError> {
        if targets.is_empty() || targets.len() > MOST_GROUPS {
            return Err(CoreError::Invalid("choose one to ten groups"));
        }
        let inner = &self.inner;
        let sendable = inner
            .store
            .sendable(conversation_id.clone(), message_id)
            .await?;
        let by = (person != PersonId::owner()).then_some(person);
        let copies: Vec<SentOn> = targets
            .into_iter()
            .map(|(target, id)| SentOn {
                conversation_id: target,
                message: NewMessage {
                    id,
                    at: now(),
                    text: sendable.text.clone(),
                    answered: None,
                    by: by.clone(),
                    quotes: Vec::new(),
                    uses: Vec::new(),
                },
                // A file of the person there, and no longer one a bot made.
                files: sendable
                    .files
                    .iter()
                    .map(|file| Attachment {
                        id: AttachmentId::random(),
                        made: None,
                        message_id: None,
                        ..file.clone()
                    })
                    .collect(),
            })
            .collect();
        let put = inner.put_on(&conversation_id, &sendable, &copies).await;
        // What did not get there keeps no file.
        for (at, copy) in copies.iter().enumerate() {
            if put.as_ref().is_ok_and(|new| new[at]) {
                continue;
            }
            for file in &copy.files {
                if let Err(error) = inner.files.remove(&copy.conversation_id, file).await {
                    log("could not take away a copy that was not sent", &error);
                }
            }
        }
        let new = put?;
        for (copy, new) in copies.into_iter().zip(&new) {
            if *new {
                inner.tell_attachments(copy.conversation_id).await?;
            }
        }
        if new.contains(&true) {
            inner.tell(Event::Workspace);
        }
        Ok(())
    }
}

impl Inner {
    /// Copies the files to every group and then writes all the messages at once.
    async fn put_on(
        &self,
        from: &ConversationId,
        sendable: &Sendable,
        copies: &[SentOn],
    ) -> Result<Vec<bool>, CoreError> {
        for copy in copies {
            for (file, its) in sendable.files.iter().zip(&copy.files) {
                let to = (&copy.conversation_id, its);
                self.files.copy((from, file), to).await?;
            }
        }
        let _order = self.order.lock().await;
        let origin = sendable.origin.clone();
        let new = self.store.send_on(copies.to_vec(), origin).await?;
        for (copy, new) in copies.iter().zip(&new) {
            if *new {
                let message = &copy.message;
                self.tell(Event::Message {
                    conversation_id: copy.conversation_id.clone(),
                    message: Box::new(Message {
                        by: message.by.clone(),
                        origin: Some(Box::new(sendable.origin.clone())),
                        ..Message::plain(message.id.clone(), None, message.at, message.text.clone())
                    }),
                });
            }
        }
        Ok(new)
    }
}
