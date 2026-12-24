//! The conversations whose latest message was said from a car, so that the answer is made to be
//! heard. The bot is told once, with that message.

use std::{
    collections::HashSet,
    sync::{Mutex, PoisonError},
};

use anarchy_store::ConversationId;

use crate::Core;

const NOTE: &str = "\n\nThe person is driving and hears your answer read aloud in the car. Answer in \
    one or two short sentences, with no table, list, code or address.";

#[derive(Debug, Default)]
pub(crate) struct Driving(Mutex<HashSet<ConversationId>>);

impl Driving {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashSet<ConversationId>> {
        // Nothing done under this lock can panic.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether what is about to be said here comes from a car.
    pub(crate) fn waits(&self, conversation_id: &ConversationId) -> bool {
        self.lock().contains(conversation_id)
    }

    /// What the turn that answers is told besides, or nothing.
    pub(crate) fn note(&self, conversation_id: &ConversationId) -> &'static str {
        if self.lock().remove(conversation_id) {
            NOTE
        } else {
            ""
        }
    }
}

impl Core {
    /// The message about to be said in this conversation comes from a car.
    pub fn driving(&self, conversation_id: ConversationId) {
        self.inner.driving.lock().insert(conversation_id);
    }
}
