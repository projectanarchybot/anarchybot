//! Conversations that keep nothing. Which ones are open is held here, not read from the database
//! at each turn: all of them end when the server starts, so this begins empty and complete.
//!
//! "Keeps nothing" is about this program and its machine. What is said still reaches the AI
//! provider of the bot, which may hold it for as long as its own terms say (abuse review, legal
//! holds); the engines are only asked not to save a session of it here.

use std::{
    collections::HashMap,
    sync::{Arc, PoisonError, RwLock},
};

use anarchy_store::{
    AgentId, ConversationId, ConversationSummary, PersonId, ProjectId, StoreError,
};

use crate::{Core, CoreError, Inner, Request, log, now};

/// One left alone this long ends.
pub(crate) const LEFT_FOR: i64 = 12 * 60 * 60 * 1000;

/// The open ones, each with whose it is.
#[derive(Debug, Default)]
pub(crate) struct Unkept(RwLock<HashMap<ConversationId, PersonId>>);

impl Unkept {
    pub(crate) fn has(&self, id: &ConversationId) -> bool {
        self.read(|open| open.contains_key(id))
    }

    fn may_reach(&self, person: &PersonId, id: &ConversationId) -> bool {
        self.read(|open| open.get(id).is_none_or(|owner| owner == person))
    }

    fn read<T>(&self, read: impl FnOnce(&HashMap<ConversationId, PersonId>) -> T) -> T {
        // Nothing done under this lock can panic.
        read(&self.0.read().unwrap_or_else(PoisonError::into_inner))
    }

    fn change(&self, change: impl FnOnce(&mut HashMap<ConversationId, PersonId>)) {
        change(&mut self.0.write().unwrap_or_else(PoisonError::into_inner));
    }

    pub(crate) fn forget(&self, id: &ConversationId) {
        self.change(|open| {
            open.remove(id);
        });
    }
}

impl Core {
    /// Starts a conversation that keeps nothing: it is never searched, remembered nor titled, only
    /// `person` sees it, and it goes entirely when it ends. What it spends is still counted.
    ///
    /// # Errors
    ///
    /// Fails as [`Core::create_conversation`] does.
    pub async fn create_unkept_conversation(
        &self,
        id: ConversationId,
        project_id: ProjectId,
        agent_ids: Vec<AgentId>,
        request: Request,
        person: PersonId,
    ) -> Result<(), CoreError> {
        // Marked before anything of it can be told or queued.
        self.inner
            .unkept
            .change(|open| drop(open.insert(id.clone(), person.clone())));
        let created = self
            .start_conversation(id.clone(), project_id, agent_ids, request, Some(person))
            .await;
        if created.is_err() {
            self.inner.unkept.forget(&id);
        }
        created
    }

    /// The open ones of a person in a project.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn unkept_conversations(
        &self,
        project_id: ProjectId,
        person: PersonId,
    ) -> Result<Vec<ConversationSummary>, CoreError> {
        Ok(self
            .inner
            .store
            .unkept_conversations(project_id, person)
            .await?)
    }

    /// Holds a person to the conversations they may see: one that keeps nothing only shows to
    /// whose it is, and to anybody else it does not exist.
    ///
    /// # Errors
    ///
    /// Fails when it is another's.
    pub fn reach(&self, person: &PersonId, id: &ConversationId) -> Result<(), CoreError> {
        if self.inner.unkept.may_reach(person, id) {
            Ok(())
        } else {
            Err(StoreError::NotFound("conversation").into())
        }
    }
}

impl Inner {
    /// Ends the ones quiet since `before`, with everything they left.
    pub(crate) async fn end_unkept(self: &Arc<Self>, before: i64) {
        let ids = match self.store.unkept_idle_since(before).await {
            Ok(ids) => ids,
            Err(error) => {
                log("could not find the conversations to end", &error);
                return;
            }
        };
        for id in ids {
            if let Err(error) = self.remove_conversation(id).await {
                log("could not end a conversation", &error);
            }
        }
    }

    pub(crate) async fn end_idle_unkept(self: &Arc<Self>) {
        self.end_unkept(now() - LEFT_FOR).await;
    }
}
