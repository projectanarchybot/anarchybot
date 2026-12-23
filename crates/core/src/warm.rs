//! Starts the engine of whoever is about to be asked, while the person still writes.

use std::time::{Duration, Instant};

use anarchy_store::{AgentId, ConversationId, PersonId};
use uuid::Uuid;

use crate::{Core, CoreError, answering, now};

/// Processes started ahead and not yet used.
const MOST_WARM: usize = 3;
/// After this, the process has been ended for lack of use.
const WARM_FOR: Duration = Duration::from_secs(10 * 60);

/// A process started ahead of its turn.
#[derive(Debug)]
pub(crate) struct Warm {
    pub(crate) conversation_id: ConversationId,
    pub(crate) agent_id: AgentId,
    /// The session it opened, for an agent that had none in the conversation.
    pub(crate) session: Option<Uuid>,
    pub(crate) since: Instant,
}

impl Core {
    /// Called when the person begins to write in a conversation. Starts, once, the process of the
    /// agent that would answer `text`, unless it is busy. What it is told of the memory is that of
    /// `person`, who is writing.
    ///
    /// # Errors
    ///
    /// Fails when there is no such conversation, or the tool cannot be started.
    pub async fn warm(
        &self,
        conversation_id: ConversationId,
        text: &str,
        person: PersonId,
    ) -> Result<(), CoreError> {
        let inner = &self.inner;
        let store = &inner.store;
        let (conversation, agents, last) = tokio::try_join!(
            store.conversation(conversation_id.clone()),
            store.agents(),
            store.last_asked(conversation_id.clone()),
        )?;
        let (called, _) = answering(text, &agents, &conversation.agent_ids, last.as_ref());
        let Some(agent_id) = called.into_iter().next() else {
            return Ok(());
        };
        // So that no turn begins between looking and starting.
        let _order = inner.order.lock().await;
        let ready = store
            .ready_to_start(
                conversation_id.clone(),
                agent_id.clone(),
                person.clone(),
                now(),
            )
            .await?;
        let Some(ready) = ready else {
            return Ok(());
        };
        // Its service was removed: the turn will say so.
        let Some(access) = inner.access_of(&ready.via) else {
            return Ok(());
        };
        let toolbox = inner
            .toolbox(&ready.agent, &conversation_id, false, None, Some(person))
            .await;
        let files = inner.files.of(&conversation_id);
        inner
            .engines
            .warm(conversation_id, ready, &access, &files, &toolbox)
            .await
            .map_err(|error| {
                tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    "could not start a tool ahead"
                );
                CoreError::NotInstalled
            })
    }
}

/// Whether there is room to start another, forgetting the ones ended meanwhile.
pub(crate) fn has_room(
    warm: &mut Vec<Warm>,
    conversation_id: &ConversationId,
    agent_id: &AgentId,
) -> bool {
    warm.retain(|warm| warm.since.elapsed() < WARM_FOR);
    let is_warm = warm
        .iter()
        .any(|warm| warm.conversation_id == *conversation_id && warm.agent_id == *agent_id);
    !is_warm && warm.len() < MOST_WARM
}
