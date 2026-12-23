use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use uuid::Uuid;

use crate::{
    EngineError,
    claude::{ClaudeConversation, ClaudeOptions},
    lock,
};

#[derive(Debug, Clone, Copy)]
pub struct PoolLimits {
    /// How many idle processes may wait. Each one holds well over 100 MB.
    pub idle_processes: usize,
    /// How long a process may wait before [`ClaudePool::evict_idle`] ends it.
    pub idle_time: Duration,
}

impl Default for PoolLimits {
    fn default() -> Self {
        Self {
            idle_processes: 8,
            idle_time: Duration::from_secs(10 * 60),
        }
    }
}

/// Keeps Claude Code processes alive between turns, one per session.
///
/// A conversation is taken out for a turn and given back afterwards, so a process never serves
/// two turns at once.
#[derive(Debug, Default)]
pub struct ClaudePool {
    limits: PoolLimits,
    idle: Mutex<HashMap<Uuid, Idle>>,
}

#[derive(Debug)]
struct Idle {
    conversation: ClaudeConversation,
    since: Instant,
}

impl ClaudePool {
    #[must_use]
    pub fn new(limits: PoolLimits) -> Self {
        Self {
            limits,
            idle: Mutex::default(),
        }
    }

    /// Starts a process ahead of time, for example when the user begins to type.
    ///
    /// # Errors
    ///
    /// Fails when the program cannot be started.
    pub fn prewarm(&self, options: ClaudeOptions) -> Result<(), EngineError> {
        let conversation = self.checkout(options)?;
        self.checkin(conversation);
        Ok(())
    }

    /// Takes the waiting process of this session, or starts one.
    ///
    /// # Errors
    ///
    /// Fails when the program cannot be started.
    pub fn checkout(&self, options: ClaudeOptions) -> Result<ClaudeConversation, EngineError> {
        let idle = lock(&self.idle).remove(&options.session_id);
        if let Some(Idle {
            mut conversation, ..
        }) = idle
        {
            if conversation.is_ready() && options.same_process(conversation.options()) {
                conversation.think(options.effort);
                return Ok(conversation);
            }
            // Dropped, not shut down: the old process must be gone before a new one opens the
            // same session.
            drop(conversation);
        }
        ClaudeConversation::start(options)
    }

    /// Gives a conversation back after its turn. One that cannot serve another turn is ended.
    pub fn checkin(&self, mut conversation: ClaudeConversation) {
        if !conversation.is_ready() {
            return;
        }
        let session_id = conversation.options().session_id;
        let since = Instant::now();
        let mut removed = Vec::new();
        {
            let mut idle = lock(&self.idle);
            removed.extend(idle.insert(
                session_id,
                Idle {
                    conversation,
                    since,
                },
            ));
            while idle.len() > self.limits.idle_processes {
                let oldest = idle.iter().min_by_key(|(_, entry)| entry.since);
                let Some(oldest) = oldest.map(|(session_id, _)| *session_id) else {
                    break;
                };
                removed.extend(idle.remove(&oldest));
            }
        }
        retire(removed);
    }

    /// Ends the waiting process of a session, when there is one.
    pub fn end(&self, session_id: Uuid) {
        let waiting = lock(&self.idle).remove(&session_id);
        retire(waiting.into_iter().collect());
    }

    /// Ends every waiting process, for example when what they were started with changed.
    pub fn clear(&self) {
        let waiting = lock(&self.idle).drain().map(|(_, entry)| entry).collect();
        retire(waiting);
    }

    /// Ends the processes that waited longer than the limit. Returns how many there were.
    pub fn evict_idle(&self) -> usize {
        let expired: Vec<_> = lock(&self.idle)
            .extract_if(|_, entry| entry.since.elapsed() >= self.limits.idle_time)
            .map(|(_, entry)| entry)
            .collect();
        let count = expired.len();
        retire(expired);
        count
    }

    #[must_use]
    pub fn idle_count(&self) -> usize {
        lock(&self.idle).len()
    }
}

fn retire(removed: Vec<Idle>) {
    for entry in removed {
        tokio::spawn(entry.conversation.shutdown());
    }
}
