//! Changing a conversation as a whole: its name, or all of it.

use std::{io, sync::Arc};

use anarchy_store::{ConversationId, StoreError};
use tokio::sync::MutexGuard;

use crate::{Core, CoreError, Event, Inner, log, now, title};

impl Core {
    /// What a conversation is called, when it is still there.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn conversation_title(
        &self,
        id: ConversationId,
    ) -> Result<Option<String>, CoreError> {
        match self.inner.store.conversation(id).await {
            Ok(conversation) => Ok(Some(conversation.title)),
            Err(StoreError::Removed | StoreError::NotFound(_)) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    /// # Errors
    ///
    /// Fails when the name is empty, or there is no such conversation.
    pub async fn rename_conversation(
        &self,
        id: ConversationId,
        name: &str,
    ) -> Result<(), CoreError> {
        let name = title(name);
        if name.is_empty() {
            return Err(CoreError::Invalid("the name is empty"));
        }
        let inner = &self.inner;
        let order = inner.order.lock().await;
        inner
            .store
            .rename_conversation(id.clone(), name.clone())
            .await?;
        inner.tell(Event::Title {
            conversation_id: id,
            title: name,
        });
        drop(order);
        inner.tell(Event::Workspace);
        Ok(())
    }

    /// Deletes a conversation with its messages, requests and files, and stops whoever was
    /// working on it. What was spent keeps counting, and what was changed in the project stays.
    /// Deleting one that is already gone is harmless.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_conversation(&self, id: ConversationId) -> Result<(), CoreError> {
        self.inner.remove_conversation(id).await
    }
}

impl Inner {
    /// [`Core::remove_conversation`], which the server also asks of itself.
    pub(crate) async fn remove_conversation(
        self: &Arc<Self>,
        id: ConversationId,
    ) -> Result<(), CoreError> {
        // So that no turn begins, ends or starts ahead while the conversation goes.
        let order = self.order.lock().await;
        self.remove_in_order(id, order).await
    }

    /// Deletes a conversation nothing is left in. A run that began in it meanwhile keeps it.
    pub(crate) async fn remove_empty(
        self: &Arc<Self>,
        id: &ConversationId,
    ) -> Result<(), CoreError> {
        let order = self.order.lock().await;
        let left = self.store.messages(id.clone(), None, None, 1).await?;
        if !left.messages.is_empty() {
            return Ok(());
        }
        self.remove_in_order(id.clone(), order).await
    }

    async fn remove_in_order(
        self: &Arc<Self>,
        id: ConversationId,
        order: MutexGuard<'_, ()>,
    ) -> Result<(), CoreError> {
        let inner = self;
        let Some(removed) = inner.store.remove_conversation(id.clone(), now()).await? else {
            return Ok(());
        };
        for turn in removed.running {
            inner.signals(turn).await.stop.cancel();
        }
        inner.turns_ended();
        inner.engines.forget(&id, &removed.sessions);
        inner.tell(Event::Removed {
            conversation_id: id.clone(),
        });
        drop(order);
        inner.tell(Event::Workspace);
        inner.tell(Event::Memory);
        // What a failure leaves behind goes at the next start.
        match tokio::fs::remove_dir_all(inner.files.of(&id)).await {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                log("could not delete the files of a conversation", &error);
            }
            _ => {}
        }
        // Nothing of one that keeps nothing may be left in a file of the database either.
        if inner.unkept.has(&id) {
            inner.store.scrub().await?;
            inner.unkept.forget(&id);
        }
        let after = Arc::clone(inner);
        inner.spawn(async move { after.changes.forget(&id).await });
        Ok(())
    }
}
