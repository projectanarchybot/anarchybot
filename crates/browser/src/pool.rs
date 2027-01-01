//! The browsers that run: one for each agent that is using one, a few at once, each closed when
//! left alone.

use std::{
    collections::{HashMap, HashSet},
    ffi::OsString,
    io,
    path::PathBuf,
    pin::Pin,
    sync::{
        Arc, Mutex, MutexGuard, OnceLock, PoisonError,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Duration,
};

use anarchy_platform::{Driven, files};
use rustls::{RootCertStore, pki_types::CertificateDer};
use serde_json::json;
use tokio::time::Instant;

use crate::{
    BrowserError,
    adverts::Whole,
    cdp::Cdp,
    certificate::Front,
    given::Tab,
    hush::Hush,
    process::{self, Chromium},
    profile::{Profile, Proxy},
    signed::{self, SignedIn},
    wall::{LocalPorts, Rule, Through, Wall},
    window::Window,
};

/// How many browsers run at once. Each takes a few hundred MB.
pub const AT_ONCE: usize = 2;
/// How long one left alone is kept.
pub const IDLE: Duration = Duration::from_secs(5 * 60);
/// How long one started ahead of its use is kept, when no use comes.
const AHEAD: Duration = Duration::from_secs(60);
const CLOSE_WITHIN: Duration = Duration::from_secs(2);
/// Of its first answer: a machine that just started reads the program from the disk, and an
/// antivirus all of it.
const START_WITHIN: Duration = Duration::from_secs(90);
/// Under this much memory left in the machine, browsers at rest are closed.
const LEAST_MEMORY: u64 = 512 * 1024 * 1024;
/// One used this long ago is at rest: in between two uses it may hold what is half done.
const REST: Duration = Duration::from_secs(30);

/// When the machine is short of memory.
pub struct Room {
    /// The memory the machine still has to give, `None` where it cannot be told.
    pub left: Arc<dyn Fn() -> Option<u64> + Send + Sync>,
    /// Under this much, browsers at rest are closed.
    pub least: u64,
    /// How long one must have been left to be at rest.
    pub rest: Duration,
}

impl Room {
    /// As a server is run, by a reading of the memory of its machine.
    pub fn of(left: impl Fn() -> Option<u64> + Send + Sync + 'static) -> Self {
        Self {
            left: Arc::new(left),
            least: LEAST_MEMORY,
            rest: REST,
        }
    }

    pub(crate) fn is_short(&self) -> bool {
        (self.left)().is_some_and(|left| left < self.least)
    }
}

/// A browser of the program's own, for a machine with none.
pub trait Own: Send + Sync {
    /// The one that is here now.
    fn here(&self) -> Option<Launch>;
    /// Gets it when it is missing, waiting a little while it arrives.
    fn get(&self) -> Pin<Box<dyn Future<Output = Result<Launch, BrowserError>> + Send + '_>>;
    /// Whether one can be had at all, here or to come.
    fn possible(&self) -> bool;
}

/// What is started, and what it is given before the options: where the browser runs as another
/// user, the program that does it comes first and the browser is what it is given.
#[derive(Debug, Clone)]
pub struct Launch {
    pub program: PathBuf,
    pub first: Vec<OsString>,
}

/// What the browsers are run with.
pub struct Setup {
    /// `None` when there is no browser on this machine.
    pub program: Option<PathBuf>,
    /// Where one comes from when the machine has none.
    pub own: Option<Arc<dyn Own>>,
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
    /// Believed of the sites a certificate is for, beside those of the web.
    pub trusted: Vec<CertificateDer<'static>>,
    pub idle: Duration,
    pub room: Room,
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

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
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
    pub(crate) running: tokio::sync::Mutex<HashMap<String, Arc<Running>>>,
    /// What those closed were signed in to, until it is taken.
    pub(crate) left: Mutex<Vec<SignedIn>>,
    /// By conversation.
    windows: Mutex<HashMap<String, Arc<Window>>>,
    /// By profile folder: what was written for a person into its pages.
    hushed: Mutex<HashMap<String, Arc<Hush>>>,
    /// The sites where advertising is fetched too.
    whole: Arc<Whole>,
    /// The tabs the people gave from their own browsers.
    given: Mutex<Vec<Arc<Tab>>>,
    /// Connects by another computer of the account, once the server can.
    through: OnceLock<Through>,
    front: OnceLock<Option<Arc<Front>>>,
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
            left: Mutex::default(),
            windows: Mutex::default(),
            hushed: Mutex::default(),
            whole: Arc::default(),
            given: Mutex::default(),
            through: OnceLock::new(),
            front: OnceLock::new(),
        })
    }

    /// What connects by another computer of the account, for the profiles that go out by one. Set
    /// once, before any browser starts.
    pub fn set_through(&self, through: Through) {
        // A second one would be of the same server.
        let _ = self.through.set(through);
    }

    pub(crate) fn given_tabs(&self) -> MutexGuard<'_, Vec<Arc<Tab>>> {
        lock(&self.given)
    }

    /// Fetches everything at a site, advertising included, or no longer.
    pub fn keep_whole(&self, site: &str, whole: bool) {
        self.whole.set(site, whole);
    }

    /// Whether there is a browser on this machine to give to agents.
    #[must_use]
    pub fn available(&self) -> bool {
        self.setup.program.is_some() || self.setup.own.as_ref().is_some_and(|own| own.possible())
    }

    /// What there is to start right now. Nothing is fetched.
    fn here(&self) -> Option<Launch> {
        match &self.setup.program {
            Some(program) => Some(Launch {
                program: program.clone(),
                first: Vec::new(),
            }),
            None => self.setup.own.as_ref()?.here(),
        }
    }

    pub(crate) fn window(&self, conversation: &str) -> Arc<Window> {
        let mut windows = lock(&self.windows);
        Arc::clone(windows.entry(conversation.to_owned()).or_default())
    }

    /// Forgets the window of a conversation, and gives it back to be closed.
    pub(crate) fn take_window(&self, conversation: &str) -> Option<Arc<Window>> {
        lock(&self.windows).remove(conversation)
    }

    pub(crate) fn hush_of(&self, key: &str) -> Arc<Hush> {
        let mut hushed = lock(&self.hushed);
        Arc::clone(hushed.entry(key.to_owned()).or_default())
    }

    fn windows(&self) -> Vec<Arc<Window>> {
        lock(&self.windows).values().cloned().collect()
    }

    fn is_watched(&self, running: &Arc<Running>) -> bool {
        self.windows()
            .iter()
            .any(|window| (window.is_watched() || window.is_held()) && window.shows(running))
    }

    /// Starts the browser of an agent before it is asked for, when it used one in this
    /// conversation. No other is closed to make room for it, and it is closed if not used soon.
    pub async fn ahead(&self, conversation: &str, agent: &str, profile: &Profile) {
        let window = lock(&self.windows).get(conversation).cloned();
        // Nothing is downloaded for a use that may not come.
        if !window.is_some_and(|window| window.was_of(agent)) || self.here().is_none() {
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
        // Before the lock, which what else uses a browser waits for.
        if self.here().is_none() {
            let own = self.setup.own.as_ref().ok_or(BrowserError::Missing)?;
            own.get().await?;
        }
        let mut running = self.running.lock().await;
        if let Some(found) = running.get(&key) {
            // One whose way out changed starts over, as one that now may use a certificate.
            if !found.cdp.is_gone()
                && found.way == profile.proxy
                && found.rule.home() == profile.home.as_ref()
                && found.only == profile.only
                && found.rule.front().is_some() == profile.certificate
            {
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

    pub(crate) async fn start(
        &self,
        key: &str,
        profile: &Profile,
    ) -> Result<Running, BrowserError> {
        let Launch { program, first } = self.here().ok_or(BrowserError::Missing)?;
        // Ids are ours, and hold nothing that leaves the folder.
        let folder = self.setup.profiles.join(key);
        private_folder(&folder).await?;
        let mut rule = Rule::new(
            self.setup.closed.clone(),
            Arc::clone(&self.setup.ports),
            Arc::clone(&self.whole),
            profile.proxy.clone(),
        );
        if let Some(home) = &profile.home {
            rule = rule.by_home(home.clone(), self.through.get().cloned());
        }
        let front = profile.certificate.then(|| self.front()).flatten();
        let pin = front.as_ref().map(|front| front.pin.clone());
        if let Some(front) = front {
            rule = rule.fronted(front);
        }
        let rule = Arc::new(rule);
        let wall = Wall::start(Arc::clone(&rule)).await?;
        let Driven {
            tree,
            input,
            output,
            errors,
        } = process::launch(
            &program,
            first,
            &folder,
            wall.address,
            self.setup.sandbox,
            pin.as_deref(),
        )?;
        let mut chromium = Chromium::new(tree, errors);
        let cdp = Cdp::start(input, output);
        let ready = async {
            // Windows that pages open are followed.
            let discover = json!({"discover": true});
            cdp.call_within(START_WITHIN, None, "Target.setDiscoverTargets", discover)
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

    /// The one face of the wall, made the first time a browser may use a certificate.
    fn front(&self) -> Option<Arc<Front>> {
        let made = self.front.get_or_init(|| {
            let mut roots = RootCertStore {
                roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
            };
            roots.add_parsable_certificates(self.setup.trusted.iter().cloned());
            Front::new(roots).map(Arc::new)
        });
        made.clone()
    }

    /// Closes a browser and leaves nothing of it behind.
    pub(crate) async fn end(&self, running: &Arc<Running>) {
        for window in self.windows() {
            window.lose(running);
        }
        let signed = tokio::time::timeout(CLOSE_WITHIN, signed::read(running)).await;
        if let Ok(Some(signed)) = signed {
            lock(&self.left).push(signed);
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

    /// With little memory left, closes browsers at rest, the longest left first, until there is
    /// room, keeping where their pages were. One being watched or in use is never closed, nor
    /// one of a conversation in `asking`, where a request waits for the person.
    pub async fn make_room(&self, asking: &HashSet<String>) {
        let mut running = self.running.lock().await;
        while self.setup.room.is_short() {
            let oldest = running
                .iter()
                .filter(|(_, one)| {
                    one.is_free()
                        && one.idle_for() >= self.setup.room.rest
                        && !self.is_watched(one)
                        && !self.is_asked_in(one, asking)
                })
                .max_by_key(|(_, one)| one.idle_for())
                .map(|(key, _)| key.clone());
            let Some(one) = oldest.and_then(|key| running.remove(&key)) else {
                break;
            };
            for window in self.windows() {
                window.keep_place(&one).await;
            }
            self.end(&one).await;
        }
    }

    fn is_asked_in(&self, running: &Arc<Running>, asking: &HashSet<String>) -> bool {
        lock(&self.windows)
            .iter()
            .any(|(conversation, window)| asking.contains(conversation) && window.shows(running))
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

    /// The names of the folders where something is kept.
    ///
    /// # Errors
    ///
    /// When the folder of the profiles is there and cannot be read.
    pub async fn kept(&self) -> io::Result<Vec<String>> {
        let mut folders = match tokio::fs::read_dir(&self.setup.profiles).await {
            Ok(folders) => folders,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error),
        };
        let mut names = Vec::new();
        while let Some(folder) = folders.next_entry().await? {
            if let Ok(name) = folder.file_name().into_string() {
                names.push(name);
            }
        }
        Ok(names)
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
        lock(&self.left).retain(|signed| signed.profile != key);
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
