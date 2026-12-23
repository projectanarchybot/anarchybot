//! Starts the engine of whoever is about to be asked: while the person writes, once they keep a
//! conversation open, and one spare for the next conversation of their assistant.

use std::{
    fs::read_to_string,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

use anarchy_engine::EngineError;
use anarchy_store::{AgentId, ConversationId, Engine, PersonId, StartedTurn, StoreError};
use tokio::time::sleep;
use tokio_util::task::AbortOnDropHandle;
use uuid::Uuid;

use crate::{Core, CoreError, Inner, answering, log, now, prompt};

/// Processes started ahead and not yet used.
const MOST_WARM: usize = 3;
/// After this, the process has been ended for lack of use.
pub(crate) const WARM_FOR: Duration = Duration::from_secs(10 * 60);
/// Memory the system still has to give, in KiB, for a process to be started before anyone asked
/// for it: each takes some hundreds of megabytes.
const MEMORY_TO_SPARE: u64 = 2 * 1024 * 1024;

/// When a process is started for who may be asked without a word of it written yet.
#[derive(Debug, Clone)]
pub struct Ahead {
    /// How long a conversation stays open before its engine is started: one passed by starts none.
    pub after: Duration,
    /// Where the system says what memory is left. Nothing starts when it cannot be read.
    pub memory: PathBuf,
}

impl Default for Ahead {
    fn default() -> Self {
        Self {
            after: Duration::from_millis(1500),
            memory: PathBuf::from("/proc/meminfo"),
        }
    }
}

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
        self.inner.warm(conversation_id, text, person).await
    }

    /// Starts the engine of a conversation that stays open: for as long as what is returned is
    /// held, and after a short wait.
    #[must_use]
    pub fn open_ahead(
        &self,
        conversation_id: ConversationId,
        person: PersonId,
    ) -> AbortOnDropHandle<()> {
        let inner = Arc::clone(&self.inner);
        AbortOnDropHandle::new(tokio::spawn(async move {
            sleep(inner.ahead.after).await;
            // Once begun it ends by itself: half a start would leave a process nobody knows of.
            let starting = Arc::clone(&inner);
            inner.spawn(async move {
                let started = match starting.may_start_ahead().await {
                    Ok(true) => starting.warm(conversation_id, "", person).await,
                    Ok(false) => Ok(()),
                    Err(error) => Err(error.into()),
                };
                if let Err(error) = started {
                    log("could not start a tool for an open conversation", &error);
                }
            });
        }))
    }
}

impl Inner {
    /// Whether there is memory to spare, and nobody waiting for a place to answer in.
    async fn may_start_ahead(&self) -> Result<bool, StoreError> {
        Ok(has_memory(&self.ahead.memory) && !self.store.turns_waiting(now()).await?)
    }

    /// Keeps one process for the next conversation of the assistant that answered `turn`.
    pub(crate) async fn keep_spare(self: &Arc<Self>, turn: &StartedTurn) -> Result<(), CoreError> {
        let of_the_person = turn.agent.persona.is_some()
            && turn.agent.profile.engine == Engine::Claude
            && !turn.routine
            && turn.errand.is_none()
            && turn.step.is_none()
            && !self.unkept.has(&turn.conversation_id);
        if !of_the_person || !self.may_start_ahead().await? {
            return Ok(());
        }
        let Some(person) = self.store.turn_asker(turn.id).await? else {
            return Ok(());
        };
        let ready = self
            .store
            .ready_to_start(
                turn.conversation_id.clone(),
                turn.agent.id.clone(),
                person.clone(),
                now(),
            )
            .await?;
        let Some(ready) = ready else {
            return Ok(());
        };
        let Some(access) = self.access_of(&ready.via) else {
            return Ok(());
        };
        let toolbox = self
            .toolbox(
                &ready.agent,
                &turn.conversation_id,
                false,
                None,
                Some(person),
            )
            .await;
        let briefing = prompt::briefing(&ready.agent, toolbox.brief());
        self.engines
            .keep_spare(&access, &ready.agent, briefing, &ready.folder, &toolbox)
            .map_err(|error| not_ahead(&error))
    }

    async fn warm(
        self: &Arc<Self>,
        conversation_id: ConversationId,
        text: &str,
        person: PersonId,
    ) -> Result<(), CoreError> {
        let inner = self;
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
            .map_err(|error| not_ahead(&error))
    }
}

/// Why nothing was started before its turn, which will say it again.
fn not_ahead(error: &EngineError) -> CoreError {
    tracing::warn!(
        error = error as &dyn std::error::Error,
        "could not start a tool ahead"
    );
    CoreError::NotInstalled
}

/// Whether the system says it has memory to give.
fn has_memory(memory: &Path) -> bool {
    let Ok(told) = read_to_string(memory) else {
        return false;
    };
    told.lines()
        .find_map(|line| line.strip_prefix("MemAvailable:"))
        .and_then(|left| left.split_whitespace().next()?.parse::<u64>().ok())
        .is_some_and(|left| left >= MEMORY_TO_SPARE)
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
