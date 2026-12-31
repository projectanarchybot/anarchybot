//! Conversations that keep nothing. Which ones are open is held here, not read from the database
//! at each turn: all of them end when the server starts, so this begins empty and complete.
//!
//! "Keeps nothing" is about this program and its machine. What is said still reaches the AI
//! provider of the bot, which may hold it for as long as its own terms say (abuse review, legal
//! holds); the engines are only asked not to save a session of it here.

use std::{
    collections::HashSet,
    sync::{Arc, PoisonError, RwLock},
};

use anarchy_store::{AgentId, ConversationId, ConversationSummary, PersonId, ProjectId};

use crate::{Core, CoreError, Inner, Request, log, now};

/// One left alone this long ends.
pub(crate) const LEFT_FOR: i64 = 12 * 60 * 60 * 1000;

/// The open ones.
#[derive(Debug, Default)]
pub(crate) struct Unkept(RwLock<HashSet<ConversationId>>);

impl Unkept {
    pub(crate) fn has(&self, id: &ConversationId) -> bool {
        self.read(|open| open.contains(id))
    }

    fn read<T>(&self, read: impl FnOnce(&HashSet<ConversationId>) -> T) -> T {
        // Nothing done under this lock can panic.
        read(&self.0.read().unwrap_or_else(PoisonError::into_inner))
    }

    fn change(&self, change: impl FnOnce(&mut HashSet<ConversationId>)) {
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
        self.inner.unkept.change(|open| {
            open.insert(id.clone());
        });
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
            if let Err(error) = self.remove_conversation(id, None).await {
                log("could not end a conversation", &error);
            }
        }
    }

    pub(crate) async fn end_idle_unkept(self: &Arc<Self>) {
        self.end_unkept(now() - LEFT_FOR).await;
    }
}
