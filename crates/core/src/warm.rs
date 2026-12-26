//! Starts the engine of whoever is about to be asked: while the person writes, once they keep a
//! conversation open, and one spare for the next conversation of their assistant.

use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use anarchy_engine::EngineError;
use anarchy_platform::machine::memory_left;
use anarchy_store::{AgentId, ConversationId, Engine, PersonId, StartedTurn, StoreError};
use tokio::time::sleep;
use tokio_util::task::AbortOnDropHandle;
use uuid::Uuid;

use crate::{Core, CoreError, Inner, answering, going, log, now, prompt};

/// Processes started ahead and not yet used.
const MOST_WARM: usize = 3;
/// After this, the process has been ended for lack of use.
pub(crate) const WARM_FOR: Duration = Duration::from_secs(10 * 60);
/// Bytes of memory the system still has to give for a process to be started before anyone asked
/// for it: each takes some hundreds of megabytes.
const MEMORY_TO_SPARE: u64 = 2 * 1024 * 1024 * 1024;

/// When a process is started for who may be asked without a word of it written yet.
#[derive(Debug, Clone)]
pub struct Ahead {
    /// How long a conversation stays open before its engine is started: one passed by starts none.
    pub after: Duration,
    /// Bytes of memory the system has to have left. Nothing starts where it does not say.
    pub to_spare: Arc<AtomicU64>,
}

impl Default for Ahead {
    fn default() -> Self {
        Self {
            after: Duration::from_millis(1500),
            to_spare: Arc::new(AtomicU64::new(MEMORY_TO_SPARE)),
        }
    }
}

impl Ahead {
    fn has_memory(&self) -> bool {
        memory_left().is_some_and(|left| left >= self.to_spare.load(Ordering::Relaxed))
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
                // What waits ready was given more than a turn where a guest reads may have.
                if starting.guested(&conversation_id).await {
                    return;
                }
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
    /// Whether someone from outside reads a conversation. Unreadable, it is taken as one does.
    pub(crate) async fn guested(&self, id: &ConversationId) -> bool {
        self.store
            .has_guest(id.clone())
            .await
            .unwrap_or_else(|error| {
                log("could not read who reads a conversation", &error);
                true
            })
    }

    /// Whether there is memory to spare, and nobody waiting for a place to answer in.
    async fn may_start_ahead(&self) -> Result<bool, StoreError> {
        Ok(self.ahead.has_memory() && !self.store.turns_waiting(now()).await?)
    }

    /// Keeps one process for the next conversation of the assistant that answered `turn`.
    pub(crate) async fn keep_spare(self: &Arc<Self>, turn: &StartedTurn) -> Result<(), CoreError> {
        let of_the_person = turn.agent.persona.is_some()
            && turn.agent.profile.engine == Engine::Claude
            && !turn.routine
            && turn.errand.is_none()
            && turn.step.is_none()
            && !self.unkept.has(&turn.conversation_id)
            && !self.guested(&turn.conversation_id).await;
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

    /// Starts the browser of an agent about to be asked, when it has one and used it here before.
    pub(crate) fn ready_browser(
        self: &Arc<Self>,
        conversation_id: ConversationId,
        agent_id: AgentId,
        person: Option<PersonId>,
    ) {
        if !self.browsers.available() || !self.ahead.has_memory() {
            return;
        }
        let inner = Arc::clone(self);
        self.spawn(async move {
            let ready = async {
                let agent = inner.store.agent(agent_id.clone()).await?;
                if !agent.profile.tools.browser {
                    return Ok(());
                }
                let (name, profile) = inner.browsing_as(&agent_id, person.as_ref()).await?;
                let conversation = conversation_id.to_string();
                inner.browsers.ahead(&conversation, &name, &profile).await;
                Ok::<_, CoreError>(())
            };
            if let Err(error) = ready.await {
                log("could not start a browser ahead", &error);
            }
        });
    }

    async fn warm(
        self: &Arc<Self>,
        conversation_id: ConversationId,
        text: &str,
        person: PersonId,
    ) -> Result<(), CoreError> {
        let inner = self;
        // Nothing waits ready where a guest reads: a turn there is given less.
        if inner.guested(&conversation_id).await {
            return Ok(());
        }
        let store = &inner.store;
        let (conversation, agents, last, stopped) = tokio::try_join!(
            store.conversation(conversation_id.clone()),
            inner.team_of(Some(person.clone())),
            store.last_asked(conversation_id.clone()),
            store.stopped_here(conversation_id.clone()),
        )?;
        let present = going(&conversation.agent_ids, &stopped);
        let (called, _) = answering(text, &agents, &present, last.as_ref());
        let Some(agent_id) = called.into_iter().next() else {
            return Ok(());
        };
        // Something is being written; a conversation that only stays open says nothing.
        if !text.is_empty() {
            let asker = Some(person.clone());
            inner.ready_browser(conversation_id.clone(), agent_id.clone(), asker);
        }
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
