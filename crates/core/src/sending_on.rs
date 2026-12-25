//! An answer of a bot sent on to groups: there it is a message of the person, which says whose
//! words they are and where they were written.

use anarchy_store::{
    Attachment, AttachmentId, ConversationId, Message, MessageId, NewMessage, PersonId,
};

use crate::{Core, CoreError, Event, now};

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
        for (target, id) in targets {
            let mut files = Vec::with_capacity(sendable.files.len());
            for file in &sendable.files {
                // A file of the person there, and no longer one a bot made.
                let copy = Attachment {
                    id: AttachmentId::random(),
                    made: None,
                    message_id: None,
                    ..file.clone()
                };
                inner
                    .files
                    .copy((&conversation_id, file), (&target, &copy))
                    .await?;
                files.push(copy);
            }
            let message = NewMessage {
                id: id.clone(),
                at: now(),
                text: sendable.text.clone(),
                answered: None,
                by: by.clone(),
                quotes: Vec::new(),
                uses: Vec::new(),
            };
            let order = inner.order.lock().await;
            inner
                .store
                .send_on(
                    target.clone(),
                    message.clone(),
                    sendable.origin.clone(),
                    files,
                )
                .await?;
            inner.tell(Event::Message {
                conversation_id: target.clone(),
                message: Box::new(Message {
                    by: message.by,
                    origin: Some(Box::new(sendable.origin.clone())),
                    ..Message::plain(id, None, message.at, message.text)
                }),
            });
            drop(order);
            inner.tell_attachments(target).await?;
        }
        inner.tell(Event::Workspace);
        Ok(())
    }
}
