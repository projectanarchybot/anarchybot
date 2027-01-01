//! The browser of one conversation as both see it: whose it is, what was done in it, where it is
//! being acted on, and whether the person has taken it over.

use std::{
    collections::HashSet,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use anarchy_engine::{Deed, Needs};
use tokio::{sync::watch, time::Instant};
use tokio_util::sync::CancellationToken;

mod replay;

pub use replay::{Replay, Replaying, Waiting};

use crate::{
    act::{Area, Intent, site_of},
    page::{Frame, Page, Place, Size, TabSeen},
    pool::{Running, key_of},
    proof::ProofBox,
    use_of::Use,
};

const MOST_REMEMBERED: usize = 50;
/// How long the person leaves the page alone before anything is taken from their hands.
const QUIET: Duration = Duration::from_secs(3);

/// One thing the agent did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Did {
    pub deed: Deed,
    pub on: String,
    /// `None` while it is being done.
    pub ok: Option<bool>,
    /// Since the first thing done.
    pub after: Duration,
}

/// What the person sees beside the picture.
#[derive(Debug, Clone, Default)]
pub struct View {
    /// Whose browser it is. `None` before an agent uses one here.
    pub agent: Option<String>,
    pub place: Place,
    pub loading: bool,
    /// The size of the page, which the mark and what the person does are measured in.
    pub size: Size,
    /// Whether there is a page to see.
    pub open: bool,
    /// Whether the person has taken it over.
    pub held: bool,
    /// Where the agent last acted.
    pub mark: Option<Area>,
    /// The box of the proof the person was called to do, while they have the browser.
    pub proof: Option<ProofBox>,
    pub tabs: Vec<TabSeen>,
    pub replay: Option<Replay>,
    /// Whether everything is fetched at the site shown, advertising included.
    pub whole: bool,
    /// The computer of the account it goes out by, while that does not answer.
    pub home_gone: Option<String>,
    pub log: Vec<Did>,
}

/// The page of a conversation and the browser it is in.
#[derive(Clone)]
pub(crate) struct Shown {
    pub(crate) page: Arc<Page>,
    pub(crate) running: Arc<Running>,
}

impl Shown {
    pub(crate) fn hidden_from(&self, person: &str) -> bool {
        self.running
            .only
            .as_deref()
            .is_some_and(|only| only != person)
    }
}

#[derive(Default)]
struct State {
    agent: Option<String>,
    shown: Option<Shown>,
    /// The sites the agent may act on, allowed once in this conversation.
    sites: HashSet<String>,
    log: Vec<Did>,
    began: Option<Instant>,
    /// Where it was acted on, and at which address: it means nothing at another.
    mark: Option<(Area, String)>,
    /// How many times the person took it over, and how many the agent was told of.
    taken: u64,
    told: u64,
    watchers: usize,
    /// How many of them may act in it: the others cannot give it back either.
    able: usize,
    /// When the last one who may act left.
    unattended: Option<Instant>,
    /// When the person last did something here, and who.
    touched: Option<(Instant, String)>,
    /// The pages the person was called to prove themselves on, one for each call that waits.
    proofs: Vec<Arc<Page>>,
    /// Where the box of the proof last stood.
    proof_box: Option<ProofBox>,
    /// What is being repeated, with what stops it.
    replay: Option<(Replay, CancellationToken)>,
    /// Where the page was when its browser was closed to make room.
    left: Option<Left>,
}

/// A page to be opened again, in the profile it was of and for who may see it.
struct Left {
    key: String,
    only: Option<String>,
    url: String,
}

pub(crate) struct Window {
    state: Mutex<State>,
    pub(crate) held: watch::Sender<bool>,
    /// Told when anything of what is seen changes, the page aside.
    pub(crate) changed: watch::Sender<()>,
    /// What the person answered to the replay.
    answered: watch::Sender<Option<bool>>,
}

impl Default for Window {
    fn default() -> Self {
        Self {
            state: Mutex::default(),
            held: watch::Sender::new(false),
            changed: watch::Sender::new(()),
            answered: watch::Sender::new(None),
        }
    }
}

/// Holds a page as one a proof is asked on. Dropped, it is one like any other.
pub(crate) struct Asking {
    window: Arc<Window>,
    page: Arc<Page>,
}

impl Drop for Asking {
    fn drop(&mut self) {
        let mut state = self.window.state();
        let at = state
            .proofs
            .iter()
            .position(|one| Arc::ptr_eq(one, &self.page));
        if let Some(at) = at {
            state.proofs.swap_remove(at);
        }
        state.proof_box = None;
    }
}

/// What a use takes, counting that acting at a site not yet allowed is asked about.
pub(crate) fn of_new_site(mut intent: Intent, allowed: &HashSet<String>) -> Intent {
    let Some(site) = intent.site.clone() else {
        return intent;
    };
    let acts = intent.deed == Deed::Open || intent.deed.changes();
    if acts && intent.needs < Needs::NewSite && !allowed.contains(&site) {
        intent.needs = Needs::NewSite;
        // What is asked about is the site it leads to.
        if site_of(&intent.at).as_ref() != Some(&site) {
            intent.at = format!("https://{site}");
        }
    }
    intent
}

impl Window {
    fn state(&self) -> MutexGuard<'_, State> {
        // Nothing done under this lock can panic halfway.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn tell(&self) {
        self.changed.send_replace(());
    }

    /// The page, when there is one that still answers.
    pub(crate) fn shown(&self) -> Option<Shown> {
        let shown = self.state().shown.clone();
        shown.filter(|shown| shown.page.is_open() && !shown.running.cdp.is_gone())
    }

    /// Whether this agent is the last that had a page here.
    pub(crate) fn was_of(&self, agent: &str) -> bool {
        self.state().agent.as_deref() == Some(agent)
    }

    /// The page of this agent.
    pub(crate) fn shown_of(&self, agent: &str) -> Option<Shown> {
        let is_theirs = self.state().agent.as_deref() == Some(agent);
        self.shown().filter(|_| is_theirs)
    }

    /// The page of this agent the person is called to prove they are human on, if they are.
    pub(crate) fn proving(&self, agent: &str) -> Option<Shown> {
        self.shown_of(agent)
            .filter(|shown| self.asks_proof(&shown.page))
    }

    /// Takes as allowed here the sites that are allowed in another window of the conversation.
    pub(crate) fn learn(&self, other: &Self) {
        let sites = other.state().sites.clone();
        self.state().sites.extend(sites);
    }

    /// The page of the agent that uses it, in the profile it now uses.
    pub(crate) fn shown_to(&self, using: &Use) -> Option<Shown> {
        let key = key_of(&using.agent, &using.profile);
        let shown = self.shown_of(&using.agent);
        shown.filter(|shown| shown.running.key == key && shown.running.only == using.profile.only)
    }

    /// Takes a page as the one of this conversation, and gives back the one it replaces.
    pub(crate) fn show(&self, agent: &str, shown: Shown) -> Option<Shown> {
        let mut state = self.state();
        if state.agent.as_deref().is_some_and(|before| before != agent) {
            state.log.clear();
            state.began = None;
            state.sites.clear();
        }
        state.agent = Some(agent.to_owned());
        state.mark = None;
        state.left = None;
        // What was done in a private profile is told to nobody else.
        let private = state.shown.as_ref().map(|before| &before.running.only);
        if private.is_some_and(|private| *private != shown.running.only) {
            state.log.clear();
        }
        let before = state.shown.replace(shown);
        drop(state);
        self.tell();
        before
    }

    /// Whether the page of this conversation is in that browser.
    pub(crate) fn shows(&self, running: &Arc<Running>) -> bool {
        self.shown()
            .is_some_and(|shown| Arc::ptr_eq(&shown.running, running))
    }

    /// Keeps where the page is, when it is in a browser that is about to be closed.
    pub(crate) async fn keep_place(&self, running: &Arc<Running>) {
        let Some(shown) = self.shown().filter(|_| self.shows(running)) else {
            return;
        };
        if let Ok(place) = shown.page.place().await
            && !place.url.is_empty()
        {
            let left = Left {
                key: running.key.clone(),
                only: running.only.clone(),
                url: place.url,
            };
            self.state().left = Some(left);
        }
    }

    /// Where this use had its page when it was closed to make room.
    pub(crate) fn place_left(&self, using: &Use) -> Option<String> {
        let state = self.state();
        let key = key_of(&using.agent, &using.profile);
        let left = state.left.as_ref()?;
        let theirs = state.agent.as_deref() == Some(using.agent.as_str())
            && left.key == key
            && left.only == using.profile.only;
        theirs.then(|| left.url.clone())
    }

    /// The page of a browser that is being closed.
    pub(crate) fn lose(&self, running: &Arc<Running>) {
        let mut state = self.state();
        let is_it = state
            .shown
            .as_ref()
            .is_some_and(|shown| Arc::ptr_eq(&shown.running, running));
        if is_it {
            if running.only.is_some() {
                state.log.clear();
            }
            state.shown = None;
            state.mark = None;
            drop(state);
            self.tell();
        }
    }

    /// What a use takes here, once what was already allowed in this conversation is left out.
    pub(crate) fn needs(&self, intent: Intent) -> Intent {
        of_new_site(intent, &self.state().sites)
    }

    pub(crate) fn allow(&self, site: String) {
        self.state().sites.insert(site);
    }

    /// Whether the person took it over since the agent was last told.
    pub(crate) fn take_news(&self) -> bool {
        let mut state = self.state();
        let news = state.told < state.taken;
        state.told = state.taken;
        news
    }

    pub(crate) fn begin(&self, deed: Deed, on: String) {
        let mut state = self.state();
        let began = *state.began.get_or_insert_with(Instant::now);
        state.mark = None;
        if state.log.len() == MOST_REMEMBERED {
            state.log.remove(0);
        }
        state.log.push(Did {
            deed,
            on,
            ok: None,
            after: began.elapsed(),
        });
        drop(state);
        self.tell();
    }

    /// Shows who looks where the bot is about to act, at this address.
    pub(crate) fn point(&self, area: Area, at: String) {
        self.state().mark = Some((area, at));
        self.tell();
    }

    pub(crate) fn end(&self, ok: bool, mark: Option<(Area, String)>) {
        let mut state = self.state();
        if let Some(did) = state.log.last_mut() {
            did.ok = Some(ok);
        }
        state.mark = mark;
        drop(state);
        self.tell();
    }

    pub(crate) fn take_over(&self) {
        let mut state = self.state();
        if self.held.send_replace(true) {
            return;
        }
        state.taken += 1;
        state.mark = None;
        state.unattended = (state.able == 0).then(Instant::now);
        drop(state);
        self.tell();
    }

    pub(crate) fn give_back(&self) {
        if self.held.send_replace(false) {
            self.tell();
        }
    }

    pub(crate) fn is_held(&self) -> bool {
        *self.held.borrow()
    }

    pub(crate) fn touched(&self, person: &str) {
        self.state().touched = Some((Instant::now(), person.to_owned()));
    }

    pub(crate) fn is_quiet(&self) -> bool {
        let touched = &self.state().touched;
        touched.as_ref().is_none_or(|(at, _)| at.elapsed() >= QUIET)
    }

    /// Gives it back for the person, who is done, and says who they were.
    pub(crate) fn hand_back(&self) -> Option<String> {
        let by = self.state().touched.take().map(|(_, person)| person);
        self.give_back();
        by
    }

    pub(crate) fn ask_proof(self: &Arc<Self>, page: Arc<Page>) -> Asking {
        self.state().proofs.push(Arc::clone(&page));
        Asking {
            window: Arc::clone(self),
            page,
        }
    }

    pub(crate) fn found_proof(&self, at: Option<ProofBox>) {
        let changed = std::mem::replace(&mut self.state().proof_box, at) != at;
        if changed {
            self.tell();
        }
    }

    pub(crate) fn asks_proof(&self, page: &Arc<Page>) -> bool {
        self.state().proofs.iter().any(|one| Arc::ptr_eq(one, page))
    }

    pub(crate) fn is_watched(&self) -> bool {
        self.state().watchers > 0
    }

    pub(crate) fn come(&self, acts: bool) {
        let mut state = self.state();
        state.watchers += 1;
        if acts {
            state.able += 1;
            state.unattended = None;
        }
    }

    /// How many still watch once this one left.
    pub(crate) fn leave(&self, acts: bool) -> usize {
        let mut state = self.state();
        state.watchers = state.watchers.saturating_sub(1);
        if acts {
            state.able = state.able.saturating_sub(1);
            state.unattended = (state.able == 0).then(Instant::now);
        }
        state.watchers
    }

    /// Gives back a browser taken over and then left alone, so that no agent waits for ever.
    pub(crate) fn give_back_if_left(&self, after: Duration) {
        let left = self
            .state()
            .unattended
            .is_some_and(|at| at.elapsed() >= after);
        if left {
            self.give_back();
        }
    }

    /// What is seen beside the picture, by `person` when it is for one.
    pub(crate) async fn view(&self, person: Option<&str>) -> View {
        let shown = self.shown();
        if let (Some(shown), Some(person)) = (&shown, person)
            && shown.hidden_from(person)
        {
            return View::default();
        }
        let place = match &shown {
            Some(shown) => shown.page.place().await.unwrap_or_default(),
            None => Place::default(),
        };
        let state = self.state();
        View {
            agent: state.agent.clone(),
            loading: shown.as_ref().is_some_and(|shown| shown.page.is_loading()),
            size: shown
                .as_ref()
                .map(|shown| shown.page.size())
                .unwrap_or_default(),
            open: shown.is_some(),
            held: self.is_held(),
            proof: state.proof_box.filter(|_| self.is_held()),
            mark: state
                .mark
                .as_ref()
                .filter(|(_, at)| *at == place.url)
                .map(|(area, _)| *area),
            replay: state.replay.as_ref().map(|(replay, _)| replay.clone()),
            log: state.log.clone(),
            whole: shown.as_ref().is_some_and(|shown| {
                site_of(&place.url).is_some_and(|site| shown.running.rule.whole.has(&site))
            }),
            home_gone: shown
                .as_ref()
                .and_then(|shown| shown.running.rule.home_gone().map(str::to_owned)),
            tabs: shown.map(|shown| shown.page.tabs()).unwrap_or_default(),
            place,
        }
    }
}

/// What a watcher receives.
#[derive(Debug)]
pub enum Seen {
    View(Box<View>),
    Frame(Arc<Frame>),
}
