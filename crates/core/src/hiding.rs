//! Takes the hidden words out of what is told as it happens: the screen, the voice of a call and
//! whoever else listens. What is kept is read the same way by the store.

use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard, PoisonError},
};

use anarchy_store::{ConversationId, HiddenStream, Mask, MessageId};

use crate::Event;

/// The answers being written, each with the end of its last piece that may be half a word.
#[derive(Debug, Default)]
pub(crate) struct Hiding(Mutex<HashMap<MessageId, HiddenStream>>);

impl Hiding {
    fn streams(&self) -> MutexGuard<'_, HashMap<MessageId, HiddenStream>> {
        // Nothing done under this lock can panic.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What is to be told in place of `event`, in order.
    pub(crate) fn apply(&self, mask: &Mask, mut event: Event) -> Vec<Event> {
        if mask.is_empty() && self.streams().is_empty() {
            return vec![event];
        }
        let mut before = None;
        match &mut event {
            Event::Message { message, .. } => mask.message(message),
            Event::Text {
                message_id, text, ..
            } => {
                let mut streams = self.streams();
                let stream = streams.entry(message_id.clone()).or_default();
                *text = stream.push(mask, text);
                if text.is_empty() {
                    return Vec::new();
                }
            }
            Event::Step { step, .. } => mask.hide(&mut step.target),
            Event::Carded { card, .. } => mask.card(card),
            Event::Closed {
                conversation_id,
                message_id,
                next,
                ..
            } => {
                before = self.rest(mask, conversation_id, message_id);
                if let Some(next) = next {
                    mask.hide(next);
                }
            }
            Event::Gone { message_id, .. } => {
                self.streams().remove(message_id);
            }
            _ => {}
        }
        before.into_iter().chain([event]).collect()
    }

    /// What still waited of an answer that ends.
    fn rest(
        &self,
        mask: &Mask,
        conversation: &ConversationId,
        message: &MessageId,
    ) -> Option<Event> {
        let mut stream = self.streams().remove(message)?;
        let text = stream.end(mask);
        (!text.is_empty()).then(|| Event::Text {
            conversation_id: conversation.clone(),
            message_id: message.clone(),
            text,
        })
    }
}
