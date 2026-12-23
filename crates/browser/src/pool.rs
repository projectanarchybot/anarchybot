//! The browsers that run: one for each agent that is using one, a few at once, each closed when
//! left alone.

use std::{
    collections::HashMap,
    io,
    path::PathBuf,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Duration,
};

use anarchy_platform::{Driven, files};
use serde_json::json;
use tokio::time::Instant;

use crate::{
    BrowserError,
    adverts::Whole,
    cdp::Cdp,
    hush::Hush,
    process::{self, Chromium},
    profile::{Profile, Proxy},
    wall::{LocalPorts, Rule, Wall},
    window::Window,
};

/// How many browsers run at once. Each takes a few hundred MB.
pub const AT_ONCE: usize = 2;
/// How long one left alone is kept.
pub const IDLE: Duration = Duration::from_secs(5 * 60);
/// How long one started ahead of its use is kept, when no use comes.
const AHEAD: Duration = Duration::from_secs(60);
const CLOSE_WITHIN: Duration = Duration::from_secs(2);

/// What the browsers are run with.
pub struct Setup {
    /// `None` when there is no browser on this machine.
    pub program: Option<PathBuf>,
    /// Holds a profile for each agent.
    pub profiles: PathBuf,
    /// Off only inside a container, which keeps the browser in by itself.
    pub sandbox: bool,
    /// The `find` that erases a profile. It runs as whoever the browser runs as.
    pub find: PathBuf,
    /// The names the server is known by, which no page reaches.
    pub closed: Vec<String>,
    /// The ports listened on by the apps of a project.
    pub ports: LocalPorts,
    pub idle: Duration,
}

pub(crate) struct Running {
    /// Its folder among the profiles.
    pub(crate) key: String,
    /// The person alone who may see it.
    pub(crate) only: Option<String>,
    way: Option<Proxy>,
    pub(crate) cdp: Cdp,
    pub(crate) rule: Arc<Rule>,
    /// Uses of the tools under way in it.
    busy: AtomicUsize,
    used: Mutex<Instant>,
    /// Started ahead, and nothing has used it yet.
    unused: AtomicBool,
    /// How many tabs its pages hold.
    pub(crate) tabs: Arc<AtomicUsize>,
    chromium: tokio::sync::Mutex<Chromium>,
    _wall: Wall,
}

/// Keeps a browser from being closed while it is being used.
pub(crate) struct Busy(Arc<Running>);

impl Drop for Busy {
    fn drop(&mut self) {
        self.0.touch();
        self.0.busy.fetch_sub(1, Ordering::Relaxed);
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // Nothing done under these locks can panic halfway.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Running {
    pub(crate) fn busy(self: &Arc<Self>) -> Busy {
        self.unused.store(false, Ordering::Relaxed);
        self.busy.fetch_add(1, Ordering::Relaxed);
        Busy(Arc::clone(self))
    }

    pub(crate) fn touch(&self) {
        *lock(&self.used) = Instant::now();
    }

    fn is_free(&self) -> bool {
        self.busy.load(Ordering::Relaxed) == 0
    }

    fn idle_for(&self) -> Duration {
        lock(&self.used).elapsed()
    }

    fn is_unused(&self) -> bool {
        self.unused.load(Ordering::Relaxed)
    }
}

pub struct Browsers {
    pub(crate) setup: Setup,
    /// By profile folder. Also what keeps two from being started at the same time.
    running: tokio::sync::Mutex<HashMap<String, Arc<Running>>>,
    /// By conversation.
    windows: Mutex<HashMap<String, Arc<Window>>>,
    /// By profile folder: what was written for a person into its pages.
    hushed: Mutex<HashMap<String, Arc<Hush>>>,
    /// The sites where advertising is fetched too.
    whole: Arc<Whole>,
}

impl std::fmt::Debug for Browsers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Browsers")
            .field("program", &self.setup.program)
            .finish_non_exhaustive()
    }
}

impl Browsers {
    #[must_use]
    pub fn new(setup: Setup) -> Arc<Self> {
        Arc::new(Self {
            setup,
            running: tokio::sync::Mutex::default(),
            windows: Mutex::default(),
            hushed: Mutex::default(),
            whole: Arc::default(),
        })
    }

    /// Fetches everything at a site, advertising included, or no longer.
    pub fn keep_whole(&self, site: &str, whole: bool) {
        self.whole.set(site, whole);
    }

    /// Whether there is a browser on this machine to give to agents.
    #[must_use]
    pub fn available(&self) -> bool {
        self.setup.program.is_some()
    }

    pub(crate) fn window(&self, conversation: &str) -> Arc<Window> {
        let mut windows = lock(&self.windows);
        Arc::clone(windows.entry(conversation.to_owned()).or_default())
    }

    /// Lets the page of a conversation stop, once the bot waits for nothing in it: it wakes when
    /// somebody looks at it or the bot uses it again.
    pub fn rest(&self, conversation: &str, theirs: impl Fn(&str) -> bool) {
        let window = lock(&self.windows).get(conversation).cloned();
        if let Some(window) = window {
            window.rest(theirs);
        }
    }

    pub(crate) fn hush_of(&self, key: &str) -> Arc<Hush> {
        let mut hushed = lock(&self.hushed);
        Arc::clone(hushed.entry(key.to_owned()).or_default())
    }

    fn windows(&self) -> Vec<Arc<Window>> {
        lock(&self.windows).values().cloned().collect()
    }

    fn is_watched(&self, running: &Arc<Running>) -> bool {
        self.windows().iter().any(|window| {
            (window.is_watched() || window.is_held())
                && window
                    .shown()
                    .is_some_and(|shown| Arc::ptr_eq(&shown.running, running))
        })
    }

    /// Starts the browser of an agent before it is asked for, when it used one in this
    /// conversation. No other is closed to make room for it, and it is closed if not used soon.
    pub async fn ahead(&self, conversation: &str, agent: &str, profile: &Profile) {
        let window = lock(&self.windows).get(conversation).cloned();
        if !window.is_some_and(|window| window.was_of(agent)) {
            return;
        }
        let key = key_of(agent, profile);
        let mut running = self.running.lock().await;
        if running.len() >= AT_ONCE || running.contains_key(&key) {
            return;
        }
        match self.start(&key, profile).await {
            Ok(started) => {
                started.unused.store(true, Ordering::Relaxed);
                running.insert(key, Arc::new(started));
            }
            Err(error) => tracing::warn!(%error, "could not start a browser ahead"),
        }
    }

    /// The browser of a profile of an agent, started if it is not running.
    pub(crate) async fn running_for(
        &self,
        agent: &str,
        profile: &Profile,
    ) -> Result<Arc<Running>, BrowserError> {
        let key = key_of(agent, profile);
        let mut running = self.running.lock().await;
        if let Some(found) = running.get(&key) {
            // One whose way out changed starts over.
            if !found.cdp.is_gone() && found.way == profile.proxy && found.only == profile.only {
                return Ok(Arc::clone(found));
            }
            if let Some(gone) = running.remove(&key) {
                self.end(&gone).await;
            }
        }
        if running.len() >= AT_ONCE {
            let oldest = running
                .iter()
                .filter(|(_, one)| one.is_free())
                // One started ahead goes first, then one nobody looks at.
                .min_by_key(|(_, one)| {
                    let idle = std::cmp::Reverse(one.idle_for());
                    (!one.is_unused(), self.is_watched(one), idle)
                })
                .map(|(agent, _)| agent.clone())
                .ok_or(BrowserError::Busy)?;
            if let Some(oldest) = running.remove(&oldest) {
                self.end(&oldest).await;
            }
        }
        let started = Arc::new(self.start(&key, profile).await?);
        running.insert(key, Arc::clone(&started));
        Ok(started)
    }

    async fn start(&self, key: &str, profile: &Profile) -> Result<Running, BrowserError> {
        let program = self.setup.program.as_ref().ok_or(BrowserError::Missing)?;
        // Ids are ours, and hold nothing that leaves the folder.
        let folder = self.setup.profiles.join(key);
        private_folder(&folder).await?;
        let rule = Arc::new(Rule::new(
            self.setup.closed.clone(),
            Arc::clone(&self.setup.ports),
            Arc::clone(&self.whole),
            profile.proxy.clone(),
        ));
        let wall = Wall::start(Arc::clone(&rule)).await?;
        let Driven {
            tree,
            input,
            output,
            errors,
        } = process::launch(program, &folder, wall.address, self.setup.sandbox)?;
        let mut chromium = Chromium::new(tree, errors);
        let cdp = Cdp::start(input, output);
        let ready = async {
            // Windows that pages open are followed.
            cdp.call(None, "Target.setDiscoverTargets", json!({"discover": true}))
                .await?;
            cdp.call(
                None,
                "Browser.setDownloadBehavior",
                json!({"behavior": "deny"}),
            )
            .await
        };
        if let Err(error) = ready.await {
            chromium.end(Duration::ZERO).await;
            let said = chromium.errors.finish().await;
            tracing::warn!(%error, %said, "the browser did not start");
            return Err(BrowserError::NoStart);
        }
        Ok(Running {
            key: key.to_owned(),
            only: profile.only.clone(),
            way: profile.proxy.clone(),
            cdp,
            rule,
            busy: AtomicUsize::new(0),
            used: Mutex::new(Instant::now()),
            unused: AtomicBool::new(false),
            tabs: Arc::default(),
            chromium: tokio::sync::Mutex::new(chromium),
            _wall: wall,
        })
    }

    /// Closes a browser and leaves nothing of it behind.
    async fn end(&self, running: &Arc<Running>) {
        for window in self.windows() {
            window.lose(running);
        }
        // Asked first, so that it writes what it keeps.
        running.cdp.tell(None, "Browser.close", json!({}));
        running.chromium.lock().await.end(CLOSE_WITHIN).await;
    }

    /// Closes what was left alone. Called now and then.
    pub async fn tidy(&self) {
        for window in self.windows() {
            window.give_back_if_left(self.setup.idle);
        }
        let mut running = self.running.lock().await;
        let idle: Vec<_> = running
            .iter()
            .filter(|(_, one)| {
                let kept = match one.is_unused() {
                    true => AHEAD.min(self.setup.idle),
                    false => self.setup.idle,
                };
                one.cdp.is_gone()
                    || (one.is_free() && one.idle_for() >= kept && !self.is_watched(one))
            })
            .map(|(agent, _)| agent.clone())
            .collect();
        for agent in idle {
            if let Some(one) = running.remove(&agent) {
                self.end(&one).await;
            }
        }
    }

    pub async fn shutdown(&self) {
        let mut running = self.running.lock().await;
        for (_, one) in running.drain() {
            self.end(&one).await;
        }
    }

    /// Closes the browser of an agent, which keeps what it was signed in to.
    pub async fn close(&self, agent: &str) {
        let mut running = self.running.lock().await;
        if let Some(one) = running.remove(agent) {
            self.end(&one).await;
        }
    }

    /// Erases a shared profile, with what each person signed in to in it.
    ///
    /// # Errors
    ///
    /// When a profile is there and cannot be erased.
    pub async fn forget_every(&self, key: &str) -> io::Result<()> {
        self.forget(key).await?;
        let mut folders = match tokio::fs::read_dir(&self.setup.profiles).await {
            Ok(folders) => folders,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error),
        };
        let of_one = format!("{key}@");
        while let Some(folder) = folders.next_entry().await? {
            let name = folder.file_name();
            if let Some(name) = name.to_str().filter(|name| name.starts_with(&of_one)) {
                self.forget(name).await?;
            }
        }
        Ok(())
    }

    /// Closes the browser of an agent, or of a shared profile, and erases what it was signed in
    /// to.
    ///
    /// # Errors
    ///
    /// When the profile is there and cannot be erased.
    pub async fn forget(&self, key: &str) -> io::Result<()> {
        let mut running = self.running.lock().await;
        if let Some(one) = running.remove(key) {
            self.end(&one).await;
        }
        lock(&self.hushed).remove(key);
        // In a container the profile is of another user, so it is not removed from here.
        files::erase(&self.setup.find, &self.setup.profiles, key).await
    }
}

/// The folder of the profile an agent uses.
pub(crate) fn key_of(agent: &str, profile: &Profile) -> String {
    profile.shared.clone().unwrap_or_else(|| agent.to_owned())
}

/// A folder only who runs the server reads.
async fn private_folder(folder: &std::path::Path) -> io::Result<()> {
    let made = tokio::fs::create_dir_all(folder)
        .await
        .and_then(|()| files::set_mode(folder, 0o700));
    match made {
        // In a container it belongs to whom the browser runs as, who makes it private.
        Err(error) if error.kind() != io::ErrorKind::PermissionDenied => Err(error),
        _ => Ok(()),
    }
}
