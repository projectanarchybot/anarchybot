//! One use of the tools by an agent, from what it would take to what came of it.

use std::{
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};

use anarchy_engine::{Bill, Deed, Needs};
use serde_json::json;
use tokio::{sync::watch, time::sleep};

use crate::{
    BrowserError,
    act::{self, Done, Intent, site_of},
    given::Tab,
    page::{Page, Size},
    pool::{Browsers, key_of},
    profile::Profile,
    sites::{allows_site, same_site},
    surface::Surface,
    teach::{self, Target},
    tools::Request,
    window::{Shown, Window, of_new_site},
};

/// How long where it is about to act shows before it acts.
const POINTING: Duration = Duration::from_millis(400);
/// Of the tab the person gave: no window of the program shows it, so nothing is handed over.
const THEIRS: &str = "Nothing was done: passwords, codes, payments and whatever else only the \
    person does are done by them, in their own tab. Do not hand a browser over: say in your answer \
    what they are to do there, and go on once they say it is done.";
const NO_PAGE: &str = "There is no page open. Open an address first.";
const TAKEN: &str = "The person took the browser over and did things in it, so nothing was done. \
    Read the page again before going on.";
const STOPPED: &str = "The person took the browser over in the middle of this.";
const PROVING: &str = "Nothing was done: the person was called to prove they are human on this \
    page, and until they do you may only read it. Never try to pass the proof yourself.";
const CHANGED: &str =
    "The page changed since this was allowed, so nothing was done. Read it again.";
const CHANGED_SINCE: &str = "What the page holds changed since the person said yes, so nothing \
    was pressed. Read it again and press the button again, which asks them again.";
const TAKEN_AND_SEEN: &str = "The person took the browser over and did things in it before this.";
/// What is added to the name of a conversation for the window beside the one a person is called
/// to.
const BESIDE: &str = "/beside";
const ONE_CALL: &str = "Nothing was done: one call for the person already waits on your browser, \
    and they are not called again for this page. Get it another way, or say what you are waiting \
    for.";
const NO_ROOM: &str = "Nothing was opened: the page the person was called to stays as it is, and \
    there is no room for another now. Use a service, or wait for the person.";
const OUTSIDE_SITES: &str = "The person lets you open only some sites, and this is not one of them. \
    Do not try to reach it another way: say what you need.";

/// What a use was allowed to be.
struct Allowed<'a> {
    needs: Needs,
    at: &'a str,
    stamp: Option<&'a str>,
}

/// A press that pays with no yes of the person: only the sum it was allowed for, read again right
/// before it.
#[derive(Debug, Clone)]
pub struct Paid {
    pub bill: Bill,
    /// Set just before the press goes: unset after it all, nothing was pressed.
    pub pressed: Arc<AtomicBool>,
}

/// One use of a tool of the browser.
#[derive(Debug, Clone)]
pub struct Use {
    pub conversation: String,
    /// The profile it uses, which is of the bot, and of the person when it is not their own.
    pub agent: String,
    /// The bot, and who the turn answers, when it answers one.
    pub bot: String,
    pub person: Option<String>,
    /// Where the agent works: what is downloaded goes there, and the apps of its project are
    /// reached.
    pub folder: PathBuf,
    pub request: Request,
    /// The only sites it may be at. Absent: any.
    pub sites: Option<Vec<String>>,
    /// Whose cookies it has, and the way it goes out.
    pub profile: Profile,
    /// Present for a press that pays alone.
    pub paid: Option<Paid>,
}

/// What a bot is told when the computer its browser goes out by does not answer.
fn home_gone(name: &str) -> String {
    let name: String = name.chars().filter(|one| !one.is_control()).collect();
    format!(
        "\nThis browser goes out by the internet of the computer \"{name}\", which is not \
         answering now. Tell the person so; do not try to reach the page any other way."
    )
}

impl Browsers {
    /// What this use would do and take, without doing it and without starting a browser.
    pub async fn inspect(&self, using: &Use) -> Intent {
        if let Some(tab) = self.tab_of(using) {
            let url = tab.url();
            let found = act::intend(Some(Surface::Given(&tab)), &url, &using.request).await;
            let found = match found {
                Ok(found) => found,
                Err(_) => unread(using).await,
            };
            let mut found = of_new_site(found, &tab.sites());
            // What only the person does asks nothing here: they are told in the answer.
            if found.needs == Needs::Person {
                found.needs = Needs::Nothing;
            }
            return found;
        }
        let (window, waiting) = self.window_for(using).await;
        let mut shown = window.shown_to(using);
        if shown.is_none() && using.request.deed() != Deed::Open {
            // It cannot be judged without the page: one closed to make room is opened again.
            match self.come_back(&window, using).await {
                Ok(back) => shown = back,
                Err(error) => tracing::warn!(%error, "could not open a page again"),
            }
        }
        if let Some(shown) = &shown
            && !window.is_held()
        {
            // One that does not answer is found out below.
            let _ = shown.page.to_bot().await;
        }
        let found = intent(shown.as_ref().map(|shown| &*shown.page), &using.request).await;
        // A page that does not answer is found out when it is used.
        let found = match found {
            Ok(found) => found,
            Err(_) => unread(using).await,
        };
        let mut found = window.needs(found);
        // What is beside the page the person has is never handed over, so nobody is asked.
        if waiting.is_some() && found.deed == Deed::HandOver {
            found.needs = Needs::Nothing;
        }
        found
    }

    /// Where the tools of a bot act: the window of the conversation, or the one beside it once
    /// there is a page there and the other waits for the person to prove they are human.
    pub(crate) fn bots_window(&self, conversation: &str, agent: &str) -> Arc<Window> {
        let main = self.window(conversation);
        if main.proving(agent).is_none() {
            return main;
        }
        let beside = self.window(&format!("{conversation}{BESIDE}"));
        match beside.shown_of(agent) {
            Some(_) => beside,
            None => main,
        }
    }

    /// The window a use acts on, and the page it acts beside, if it does. While the person is
    /// called to prove they are human, another site is opened in a page of the bot's own: the
    /// one they have in their hands stays as it is.
    async fn window_for(&self, using: &Use) -> (Arc<Window>, Option<Shown>) {
        let main = self.window(&using.conversation);
        let beside = format!("{}{BESIDE}", using.conversation);
        let Some(waiting) = main.proving(&using.agent) else {
            // Proved or given up: what was opened beside it has nothing left to do.
            if let Some(beside) = self.take_window(&beside) {
                main.learn(&beside);
                if let Some(shown) = beside.shown() {
                    shown.page.close().await;
                }
            }
            return (main, None);
        };
        let beside = match &using.request {
            // The same site by another address is the page the person is called to.
            Request::Open { url } => {
                let place = waiting.page.place().await;
                let another = place.is_ok_and(|place| !same_site(url, &place.url));
                another.then(|| self.window(&beside))
            }
            _ => Some(self.bots_window(&using.conversation, &using.agent))
                .filter(|window| !Arc::ptr_eq(window, &main)),
        };
        match beside {
            Some(beside) => {
                beside.learn(&main);
                (beside, Some(waiting))
            }
            None => (main, None),
        }
    }

    /// Does it, having been allowed what `needs` says for what is at `at`, and, of a last
    /// button, what the page held when the person said yes.
    pub async fn act(&self, using: Use, needs: Needs, at: &str, stamp: Option<&str>) -> Done {
        let allowed = Allowed { needs, at, stamp };
        if let Some(tab) = self.tab_of(&using) {
            return on_tab(&tab, &using, allowed).await;
        }
        let (window, waiting) = self.window_for(&using).await;
        if let Some(waiting) = waiting {
            if using.request.deed() == Deed::HandOver {
                return Done::failed(ONE_CALL);
            }
            let room = !self.setup.room.is_short() && waiting.page.may_open();
            if window.shown_to(&using).is_none() && !room {
                return Done::failed(NO_ROOM);
            }
        }
        let mut held = window.held.subscribe();
        // The tools wait while the person has the browser.
        if held.wait_for(|held| !held).await.is_err() {
            return Done::failed(NO_PAGE);
        }
        let done = self.act_on(&window, &using, allowed, &mut held).await;
        let mut done = done.unwrap_or_else(not_done);
        // The bot tells the person, rather than trying to reach the page some other way.
        let shown = window.shown();
        if let Some(name) = shown
            .as_ref()
            .and_then(|shown| shown.running.rule.home_gone())
        {
            done.text.push_str(&home_gone(name));
        }
        done
    }

    /// A small picture of the page a bot's window of a conversation is at, for the conversation
    /// to keep: base64 of a JPEG, with what the person has there and the kept values hidden.
    /// `None` without a page of its own, while the person has it, or when nothing safe could be
    /// taken.
    pub async fn ending(&self, conversation: &str, agent: &str, width: f64) -> Option<String> {
        let window = self.window(conversation);
        let shown = window.shown_of(agent).filter(|_| !window.is_held())?;
        let _busy = shown.running.busy();
        let done = act::picture(Surface::Own(&shown.page), width).await;
        done.ok().and_then(|done| done.picture)
    }

    async fn act_on(
        &self,
        window: &Arc<Window>,
        using: &Use,
        allowed: Allowed<'_>,
        held: &mut watch::Receiver<bool>,
    ) -> Result<Done, BrowserError> {
        let deed = using.request.deed();
        let news = window.take_news();
        if news && deed.changes() {
            return Ok(Done {
                page: Some(act::without_secrets(&window.view(None).await.place.url)),
                ..Done::failed(format!("{TAKEN} The page is now at the address below."))
            });
        }
        let shown = match window.shown_to(using) {
            Some(shown) => shown,
            None if deed == Deed::Open => self.open_window(window, using).await?,
            None => match self.come_back(window, using).await? {
                Some(shown) => shown,
                None => return Ok(Done::failed(NO_PAGE)),
            },
        };
        let leaves = matches!(deed, Deed::Open | Deed::Back | Deed::Picture);
        if (leaves || deed.changes()) && window.asks_proof(&shown.page) {
            return Ok(Done::failed(PROVING));
        }
        let _busy = shown.running.busy();
        shown.page.to_bot().await?;
        shown
            .running
            .rule
            .serve_folder(&using.folder.to_string_lossy());
        if deed != Deed::Open && left(&shown.page, using).await? {
            return Ok(Done::failed(OUTSIDE_SITES));
        }
        // Until the person has it in their hands: what this begins may load long after it ends.
        shown.page.keep_to(using.sites.as_deref()).await?;
        let done = self.perform_on(window, &shown, using, allowed, held).await;
        if left(&shown.page, using).await? {
            return Ok(Done::failed(OUTSIDE_SITES));
        }
        let mut done = done?;
        if news {
            done.text = format!("{TAKEN_AND_SEEN} {}", done.text);
        }
        Ok(done)
    }

    /// The mark of the thing a taught step is about, on the page as it is now, when exactly one
    /// thing is it. One `focus`ed is where a key then goes.
    ///
    /// # Errors
    ///
    /// When the browser does not answer.
    pub async fn locate(
        &self,
        using: &Use,
        target: &Target,
        focus: bool,
    ) -> Result<Option<String>, BrowserError> {
        // A taught step is of the bot's browser, never of a tab of the person.
        if self.tab_of(using).is_some() {
            return Ok(None);
        }
        let window = self.bots_window(&using.conversation, &using.agent);
        let Some(shown) = window.shown_to(using) else {
            return Ok(None);
        };
        let _busy = shown.running.busy();
        shown.page.to_bot().await?;
        let found = teach::find(&shown.page, target).await?;
        if focus && let Some(backend) = found {
            let node = json!({"backendNodeId": backend});
            shown.page.call("DOM.focus", node).await?;
        }
        Ok(found.map(|backend| format!("e{backend}")))
    }

    /// Judges it again from the page as it is now, and does it.
    async fn perform_on(
        &self,
        window: &Arc<Window>,
        shown: &Shown,
        using: &Use,
        allowed: Allowed<'_>,
        held: &mut watch::Receiver<bool>,
    ) -> Result<Done, BrowserError> {
        let deed = using.request.deed();
        let now = window.needs(intent(Some(&shown.page), &using.request).await?);
        if let Some(why) = refused(&now, &allowed, using) {
            return Ok(Done::failed(why));
        }
        if let Some(site) = now.site {
            window.allow(site);
        }

        window.begin(deed, now.on);
        if window.is_watched()
            && let Some(area) = act::target(&shown.page, &using.request).await?
        {
            window.point(area, shown.page.place().await?.url);
            // Long enough to be seen before the page changes.
            sleep(POINTING).await;
        }
        let on = Surface::Own(&shown.page);
        let performing = act::perform(on, &using.request, &using.folder, using.paid.as_ref());
        let (done, area) = tokio::select! {
            done = performing => done?,
            // A picture hides fields while it is taken, so it is finished.
            _ = held.wait_for(|held| *held), if deed != Deed::Picture => {
                window.end(false, None);
                return Ok(Done::failed(STOPPED));
            }
        };
        let mark = match area {
            Some(area) => Some((area, shown.page.place().await?.url)),
            None => None,
        };
        window.end(done.ok, mark);
        Ok(done)
    }

    /// Opens again where it was a page whose browser was closed to make room.
    async fn come_back(&self, window: &Window, using: &Use) -> Result<Option<Shown>, BrowserError> {
        let Some(url) = window.place_left(using) else {
            return Ok(None);
        };
        let shown = self.open_window(window, using).await?;
        let folder = using.folder.to_string_lossy();
        shown.running.rule.serve_folder(&folder);
        shown.page.keep_to(using.sites.as_deref()).await?;
        // What did not open is seen on the page itself.
        shown.page.go(&url).await?;
        Ok(Some(shown))
    }

    async fn open_window(&self, window: &Window, using: &Use) -> Result<Shown, BrowserError> {
        let running = self.running_for(&using.agent, &using.profile).await?;
        let hushed = self.hush_of(&key_of(&using.agent, &using.profile));
        let page = Page::open(Arc::clone(&running), Size::default(), hushed).await?;
        if window.is_watched() {
            page.cast(true).await?;
        }
        let shown = Shown { page, running };
        if let Some(before) = window.show(&using.agent, shown.clone()) {
            before.page.close().await;
        }
        Ok(shown)
    }
}

/// Why what was allowed is no longer what would be done.
fn refused(now: &Intent, allowed: &Allowed<'_>, using: &Use) -> Option<&'static str> {
    if let (Some(sites), Some(site)) = (&using.sites, &now.site)
        && !allows_site(sites, &format!("https://{site}"))
    {
        return Some(OUTSIDE_SITES);
    }
    let another_site = now.needs == Needs::NewSite && now.site != site_of(allowed.at);
    if now.needs != Needs::Person && (now.needs > allowed.needs || another_site) {
        return Some(CHANGED);
    }
    if now.last.as_ref().map(|last| last.stamp.as_str()) != allowed.stamp {
        return Some(CHANGED_SINCE);
    }
    None
}

/// Does it in the tab the person gave. What is under way is given up when they take it back.
async fn on_tab(tab: &Arc<Tab>, using: &Use, allowed: Allowed<'_>) -> Done {
    let on = Surface::Given(tab);
    let performed = async {
        // The person's own page is never taken elsewhere to keep to the sites.
        if let Some(sites) = &using.sites
            && !allows_site(sites, &tab.url())
        {
            return Ok(Done::failed(OUTSIDE_SITES));
        }
        let now = act::intend(Some(on), &tab.url(), &using.request).await?;
        let now = of_new_site(now, &tab.sites());
        if let Some(why) = refused(&now, &allowed, using) {
            return Ok(Done::failed(why));
        }
        if now.needs == Needs::Person {
            return Ok(Done::failed(THEIRS));
        }
        if let Some(site) = now.site {
            tab.allow(site);
        }
        // A tab the person gave is never paid on alone.
        let (done, _) = act::perform(on, &using.request, &using.folder, None).await?;
        Ok::<_, BrowserError>(done)
    };
    let done = performed.await;
    match tab.ending() {
        Some(ending) => Done::failed(ending.told()),
        None => done.unwrap_or_else(not_done),
    }
}

fn not_done(error: BrowserError) -> Done {
    Done::failed(format!("It was not done: {error}."))
}

/// What a use is taken to do on a page that could not be read: the most careful of all.
async fn unread(using: &Use) -> Intent {
    intent(None, &using.request)
        .await
        .unwrap_or_else(|_| Intent {
            deed: using.request.deed(),
            on: String::new(),
            at: String::new(),
            needs: Needs::Person,
            site: None,
            last: None,
        })
}

/// Whether the page is at a site the bot may not open, which it then leaves.
async fn left(page: &Page, using: &Use) -> Result<bool, BrowserError> {
    let Some(sites) = &using.sites else {
        return Ok(false);
    };
    if allows_site(sites, &page.place().await?.url) {
        return Ok(false);
    }
    page.go("about:blank").await?;
    Ok(true)
}

async fn intent(page: Option<&Page>, request: &Request) -> Result<Intent, BrowserError> {
    let here = match page {
        Some(page) => page.place().await?.url,
        None => String::new(),
    };
    act::intend(page.map(Surface::Own), &here, request).await
}
