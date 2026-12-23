use std::{
    collections::HashMap,
    future::Future,
    hash::Hash,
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

/// A conversation that may wait between turns with its process alive.
pub(crate) trait Kept: Send + 'static {
    /// Lets the process finish by itself.
    fn end(self) -> impl Future<Output = ()> + Send;
}

/// The conversations waiting between turns, under the key of their session.
#[derive(Debug)]
pub(crate) struct Waiting<K, C> {
    limits: PoolLimits,
    idle: Mutex<HashMap<K, Idle<C>>>,
}

#[derive(Debug)]
struct Idle<C> {
    conversation: C,
    since: Instant,
}

impl<K, C> Default for Waiting<K, C> {
    fn default() -> Self {
        Self::new(PoolLimits::default())
    }
}

impl<K, C> Waiting<K, C> {
    pub(crate) fn new(limits: PoolLimits) -> Self {
        Self {
            limits,
            idle: Mutex::new(HashMap::new()),
        }
    }
}

impl<K: Eq + Hash + Clone, C: Kept> Waiting<K, C> {
    pub(crate) fn take(&self, key: &K) -> Option<C> {
        lock(&self.idle).remove(key).map(|idle| idle.conversation)
    }

    /// Keeps one, ending the one that waited longest when there are too many.
    pub(crate) fn give(&self, key: K, conversation: C) {
        let since = Instant::now();
        let mut removed = Vec::new();
        {
            let mut idle = lock(&self.idle);
            removed.extend(idle.insert(
                key,
                Idle {
                    conversation,
                    since,
                },
            ));
            while idle.len() > self.limits.idle_processes {
                let oldest = idle.iter().min_by_key(|(_, entry)| entry.since);
                let Some(oldest) = oldest.map(|(key, _)| key.clone()) else {
                    break;
                };
                removed.extend(idle.remove(&oldest));
            }
        }
        retire(removed);
    }

    pub(crate) fn end(&self, key: &K) {
        let waiting = lock(&self.idle).remove(key);
        retire(waiting.into_iter().collect());
    }

    pub(crate) fn clear(&self) {
        let waiting = lock(&self.idle).drain().map(|(_, entry)| entry).collect();
        retire(waiting);
    }

    pub(crate) fn evict_idle(&self) -> usize {
        let expired: Vec<_> = lock(&self.idle)
            .extract_if(|_, entry| entry.since.elapsed() >= self.limits.idle_time)
            .map(|(_, entry)| entry)
            .collect();
        let count = expired.len();
        retire(expired);
        count
    }

    pub(crate) fn len(&self) -> usize {
        lock(&self.idle).len()
    }
}

fn retire<C: Kept>(removed: Vec<Idle<C>>) {
    for entry in removed {
        tokio::spawn(entry.conversation.end());
    }
}

impl Kept for ClaudeConversation {
    fn end(self) -> impl Future<Output = ()> + Send {
        self.shutdown()
    }
}

/// Keeps Claude Code processes alive between turns, one per session.
///
/// A conversation is taken out for a turn and given back afterwards, so a process never serves
/// two turns at once.
#[derive(Debug, Default)]
pub struct ClaudePool {
    waiting: Waiting<Uuid, ClaudeConversation>,
}

impl ClaudePool {
    #[must_use]
    pub fn new(limits: PoolLimits) -> Self {
        Self {
            waiting: Waiting::new(limits),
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
        if let Some(mut conversation) = self.waiting.take(&options.session_id) {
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
        self.waiting.give(session_id, conversation);
    }

    /// Ends the waiting process of a session, when there is one.
    pub fn end(&self, session_id: Uuid) {
        self.waiting.end(&session_id);
    }

    /// Ends every waiting process, for example when what they were started with changed.
    pub fn clear(&self) {
        self.waiting.clear();
    }

    /// Ends the processes that waited longer than the limit. Returns how many there were.
    pub fn evict_idle(&self) -> usize {
        self.waiting.evict_idle()
    }

    #[must_use]
    pub fn idle_count(&self) -> usize {
        self.waiting.len()
    }
}
