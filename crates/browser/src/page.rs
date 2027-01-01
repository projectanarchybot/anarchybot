//! One page of a browser: where it is, what it shows, and what is done to it. It has tabs, one of
//! them shown; a window the page opens is one more, shown until it closes.

use std::{
    collections::HashSet,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use hyper::body::Bytes;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::{
    sync::{broadcast, watch},
    time::{sleep, timeout},
};

use crate::{
    BrowserError, Identity, Unfilled,
    cdp::{Cdp, Event},
    certificate::{Loan, headers_of},
    dom::{Dom, Element},
    hush::{Hush, Known},
    pool::Running,
    read,
    sites::allows_site,
    unseen, video,
};

mod tabs;

use tabs::Tab;
pub use tabs::TabSeen;

/// How long a page has to load before it is used as it is.
const LOAD_WITHIN: Duration = Duration::from_secs(15);
/// How long what was done has to begin to change the page.
const SETTLE: Duration = Duration::from_millis(150);
/// What the browser refuses with while one page gives its place to another. Nothing was done then,
/// and the same thing asked a moment later is.
const NO_PAGE_YET: &str = "Not attached to an active page";
const A_MOMENT: Duration = Duration::from_millis(20);
const BETWEEN_PAGES: u8 = 50;
const PICTURE_QUALITY: u8 = 60;
/// Of the pictures of a page that moves, on a line too slow for larger ones.
const LIGHT_QUALITY: u8 = 40;
/// Of the one taken once such a page is still again.
const SHARP_QUALITY: u8 = 80;
const BLANK: &str = "about:blank";

/// The size of what is shown, in the pixels of a page.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Size {
    pub width: u32,
    pub height: u32,
    /// Pixels of the screen for each of the page.
    pub scale: f64,
}

impl Default for Size {
    fn default() -> Self {
        Self {
            width: 1280,
            height: 800,
            scale: 1.0,
        }
    }
}

impl Size {
    /// One no browser chokes on, whatever was asked.
    #[must_use]
    pub fn within_bounds(self) -> Self {
        Self {
            width: self.width.clamp(240, 2560),
            height: self.height.clamp(200, 2000),
            scale: self.scale.clamp(1.0, 2.0),
        }
    }
}

/// One picture of the page.
#[derive(Debug)]
pub struct Frame {
    pub jpeg: Bytes,
    /// What the browser is told once somebody took it, so that it sends the next, and in which
    /// window it was taken.
    ack: i64,
    session: String,
    /// Whether whoever looks took it, and is then who tells the browser.
    pub(crate) seen: AtomicBool,
}

/// What the person does with the mouse, the keyboard or the clipboard.
#[derive(Debug, Clone, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Input {
    Mouse {
        kind: MouseKind,
        x: f64,
        y: f64,
        #[serde(default)]
        button: MouseButton,
        #[serde(default)]
        dx: f64,
        #[serde(default)]
        dy: f64,
        #[serde(default)]
        count: u8,
        #[serde(default)]
        modifiers: u8,
    },
    Key {
        down: bool,
        key: String,
        code: String,
        #[serde(default)]
        key_code: u32,
        #[serde(default)]
        modifiers: u8,
    },
    /// Pasted, or typed on a phone.
    Text { text: String },
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MouseKind {
    Move,
    Down,
    Up,
    Wheel,
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MouseButton {
    #[default]
    None,
    Left,
    Middle,
    Right,
}

/// Where a page is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Place {
    pub url: String,
    pub title: String,
    pub back: bool,
    pub forward: bool,
}

struct State {
    /// In the order they were opened.
    tabs: Vec<Tab>,
    /// The target of the tab that is seen, and that of the one the bot works in.
    shown: String,
    bot: String,
    /// Whether the person was the last to do something, so that what opens then is theirs.
    by_person: bool,
    size: Size,
    casting: bool,
    /// Whether what moves is pictured smaller, for a slow line.
    light: bool,
    loading: bool,
    /// What the dialogs of the page said since it was last asked.
    said: Vec<String>,
    /// Fields that were ever for the person alone: one shown as text later is still hidden.
    secrets: HashSet<i64>,
    /// What was written into this page and goes with it, such as the code of a card.
    said_here: Vec<String>,
    /// The only sites the page itself may load, while the bot uses it.
    only: Option<Vec<String>>,
    /// The certificate one tab may enter a site with, until it leaves it.
    loan: Option<Arc<Loan>>,
}

pub(crate) struct Page {
    pub(crate) cdp: Cdp,
    state: Mutex<State>,
    /// Told when where it is, or what it is doing, changes.
    pub(crate) changed: watch::Sender<()>,
    pub(crate) frames: watch::Sender<Option<Arc<Frame>>>,
    /// Pictures are started and stopped one at a time, as last asked.
    casts: tokio::sync::Mutex<()>,
    loading: watch::Sender<bool>,
    hushed: Arc<Hush>,
    pub(crate) running: Arc<Running>,
}

impl Page {
    /// A window of its own, so that it is drawn however many others there are.
    pub(crate) async fn open(
        running: Arc<Running>,
        size: Size,
        hushed: Arc<Hush>,
    ) -> Result<Arc<Self>, BrowserError> {
        let cdp = running.cdp.clone();
        let events = cdp.events();
        let target = new_window(&cdp).await?;
        let page = Arc::new(Self {
            cdp,
            state: Mutex::new(State {
                tabs: Vec::new(),
                shown: String::new(),
                bot: String::new(),
                by_person: false,
                size,
                casting: false,
                light: false,
                loading: false,
                said: Vec::new(),
                secrets: HashSet::new(),
                said_here: Vec::new(),
                only: None,
                loan: None,
            }),
            hushed,
            changed: watch::Sender::new(()),
            frames: watch::Sender::new(None),
            casts: tokio::sync::Mutex::default(),
            loading: watch::Sender::new(false),
            running,
        });
        page.enter(target, None, false).await?;
        tokio::spawn(Arc::clone(&page).follow(events));
        Ok(page)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        // Nothing done under this lock can panic halfway.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What no reading of this page may say.
    pub(crate) fn known(&self) -> Known {
        let here = self.state().said_here.clone();
        self.hushed.known(&here)
    }

    /// Hides a value from every reading of the pages of this agent.
    pub(crate) fn hush(&self, value: &str) {
        self.hushed.add(value);
    }

    /// Hides a value from the readings of this page.
    pub(crate) fn hush_here(&self, value: &str) {
        let mut state = self.state();
        if !value.is_empty() {
            state.said_here.push(value.to_owned());
        }
    }

    /// Takes a field as one of the person from now on.
    pub(crate) fn keep_secret(&self, backend: i64) {
        self.state().secrets.insert(backend);
    }

    pub(crate) fn session(&self) -> Result<String, BrowserError> {
        let state = self.state();
        let shown = state.shown_tab().map(|tab| tab.session.clone());
        shown.ok_or(BrowserError::Gone)
    }

    pub(crate) async fn call(&self, method: &str, params: Value) -> Result<Value, BrowserError> {
        let mut left = BETWEEN_PAGES;
        loop {
            // Asked anew each time: it may be another window that is there by then.
            let session = self.session()?;
            let said = self.cdp.call(Some(&session), method, params.clone()).await;
            match said {
                Err(BrowserError::Refused(why)) if left > 0 && why.contains(NO_PAGE_YET) => {
                    left -= 1;
                    sleep(A_MOMENT).await;
                }
                said => return said,
            }
        }
    }

    /// Lays the page out as it is to be, and takes its pictures anew when somebody looks.
    async fn apply(&self, session: &str) -> Result<(), BrowserError> {
        let _one = self.casts.lock().await;
        let (size, casting, light) = {
            let state = self.state();
            (state.size, state.casting, state.light)
        };
        let at = Some(session);
        let metrics = json!({
            "width": size.width, "height": size.height,
            "deviceScaleFactor": size.scale, "mobile": false,
        });
        self.cdp
            .call(at, "Emulation.setDeviceMetricsOverride", metrics)
            .await?;
        if casting {
            let (quality, scale) = if light {
                (LIGHT_QUALITY, 1.0)
            } else {
                (PICTURE_QUALITY, size.scale)
            };
            let pixels = |side: u32| (f64::from(side) * scale).round();
            let options = json!({
                "format": "jpeg", "quality": quality,
                "maxWidth": pixels(size.width), "maxHeight": pixels(size.height),
            });
            // Stopped first: the browser refuses to start the ones that go on.
            self.cdp.call(at, "Page.stopScreencast", json!({})).await?;
            self.cdp.call(at, "Page.startScreencast", options).await?;
        }
        Ok(())
    }

    /// Takes the pictures anew, as the page now is.
    async fn recast(&self) -> Result<(), BrowserError> {
        self.apply(&self.session()?).await
    }

    /// Keeps the page itself to these sites: neither a link nor a redirect loads another. With
    /// none, any is loaded again.
    pub(crate) async fn keep_to(&self, sites: Option<&[String]>) -> Result<(), BrowserError> {
        let (was, sessions): (bool, Vec<String>) = {
            let mut state = self.state();
            let was = state.only.is_some();
            state.only = sites.map(<[String]>::to_vec);
            let sessions = state.tabs.iter().map(|tab| tab.session.clone());
            (was, sessions.collect())
        };
        if was || sites.is_some() {
            for session in sessions {
                self.intercept(&session).await?;
            }
        }
        Ok(())
    }

    /// Lends a certificate to the tab the bot works in, for the site of `address`.
    pub(crate) async fn lend(&self, identity: Identity, address: &str) -> Result<(), Unfilled> {
        let front = self.running.rule.front().ok_or(Unfilled::NoPage)?;
        let (loan, session) = {
            let mut state = self.state();
            let tab = state.tabs.iter().find(|tab| tab.target == state.bot);
            let (target, session) = tab
                .map(|tab| (tab.target.clone(), tab.session.clone()))
                .ok_or(Unfilled::NoPage)?;
            let loan = front
                .lend(identity, &target, address)
                .ok_or(Unfilled::Insecure)?;
            let loan = Arc::new(loan);
            state.loan = Some(Arc::clone(&loan));
            (loan, session)
        };
        // A worker of the site would ask in the name of no tab.
        let bypass = json!({"bypass": true});
        let at = Some(session.as_str());
        self.cdp
            .call(at, "Network.setBypassServiceWorker", bypass)
            .await?;
        self.intercept(&session).await?;
        self.running.rule.lend(loan);
        Ok(())
    }

    /// Takes the certificate back from the tab, whose entry is over.
    fn end_loan(&self, loan: &Arc<Loan>, session: &str) {
        self.running.rule.end_loan(loan);
        self.state().loan.take_if(|one| Arc::ptr_eq(one, loan));
        let bypass = json!({"bypass": false});
        self.cdp
            .tell(Some(session), "Network.setBypassServiceWorker", bypass);
        let (method, params) = self.interception(session);
        self.cdp.tell(Some(session), method, params);
    }

    /// What of this tab is asked of us before it goes: everything where a certificate is lent,
    /// each document where the tab is kept to some sites, and else nothing.
    fn interception(&self, session: &str) -> (&'static str, Value) {
        let state = self.state();
        let lent = state.loan.as_ref().is_some_and(|loan| {
            let tab = state.tabs.iter().find(|tab| tab.session == session);
            tab.is_some_and(|tab| tab.target == loan.tab)
        });
        if lent {
            ("Fetch.enable", json!({"patterns": [{"urlPattern": "*"}]}))
        } else if state.only.is_some() {
            let documents = json!({"patterns": [{"resourceType": "Document"}]});
            ("Fetch.enable", documents)
        } else {
            ("Fetch.disable", json!({}))
        }
    }

    async fn intercept(&self, session: &str) -> Result<(), BrowserError> {
        let (method, params) = self.interception(session);
        self.cdp.call(Some(session), method, params).await.map(drop)
    }

    /// Lets a request that was held go, or not. What a page frames is part of what it shows, so
    /// only where the page itself goes is kept to the sites.
    fn paused(&self, session: &str, params: &Value) {
        let (allowed, loan) = {
            let state = self.state();
            let Some(tab) = state.tabs.iter().find(|tab| tab.session == session) else {
                return;
            };
            let url = params["request"]["url"].as_str().unwrap_or_default();
            let page = params["resourceType"] == "Document"
                && params["frameId"].as_str() == Some(tab.target.as_str());
            let allowed = !page
                || state
                    .only
                    .as_ref()
                    .is_none_or(|sites| allows_site(sites, url));
            let loan = state.loan.clone().filter(|loan| loan.tab == tab.target);
            (allowed, loan)
        };
        let request = &params["requestId"];
        if !allowed {
            let answer = json!({"requestId": request, "errorReason": "BlockedByClient"});
            self.cdp.tell(Some(session), "Fetch.failRequest", answer);
            return;
        }
        let mut answer = json!({"requestId": request});
        let over = loan.and_then(|loan| match loan.headers(params) {
            Some(headers) => {
                answer["headers"] = headers;
                None
            }
            None => {
                answer["headers"] = headers_of(params, None);
                Some(loan)
            }
        });
        self.cdp
            .tell(Some(session), "Fetch.continueRequest", answer);
        if let Some(loan) = over {
            self.end_loan(&loan, session);
        }
    }

    async fn follow(self: Arc<Self>, mut events: broadcast::Receiver<Arc<Event>>) {
        loop {
            match events.recv().await {
                Ok(event) => self.heard(&event).await,
                Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(broadcast::error::RecvError::Closed) => break,
            }
            if self.state().tabs.is_empty() {
                break;
            }
        }
    }

    async fn heard(&self, event: &Event) {
        let params = &event.params;
        let Some(session) = &event.session else {
            return self.heard_of_windows(&event.method, &event.params).await;
        };
        // Of any window of this page, shown or not.
        match event.method.as_str() {
            "Fetch.requestPaused" => return self.paused(session, params),
            "Page.loadEventFired" => {
                if let Err(error) = self.retitle(session).await {
                    tracing::debug!(%error, "could not ask what a tab is called");
                }
                return;
            }
            "Page.javascriptDialogOpening" => {
                if !self.state().tabs.iter().any(|tab| &tab.session == session) {
                    return;
                }
                // Only a warning and the question of leaving are gone on with.
                let kind = params["type"].as_str().unwrap_or_default();
                let accept = matches!(kind, "alert" | "beforeunload");
                self.cdp.tell(
                    Some(session),
                    "Page.handleJavaScriptDialog",
                    json!({"accept": accept}),
                );
                let message = text_of(&params["message"]);
                if !message.is_empty() {
                    self.state().said.push(message);
                }
                return;
            }
            _ => {}
        }
        if self.session().ok().as_ref() != Some(session) {
            return;
        }
        match event.method.as_str() {
            // One on its way when they were stopped is nobody's.
            "Page.screencastFrame" if self.state().casting => {
                let jpeg = params["data"]
                    .as_str()
                    .and_then(|data| STANDARD.decode(data).ok());
                if let Some(jpeg) = jpeg {
                    let frame = Frame {
                        jpeg: jpeg.into(),
                        ack: params["sessionId"].as_i64().unwrap_or_default(),
                        session: session.clone(),
                        seen: AtomicBool::new(false),
                    };
                    // Taking a sharp picture may give the last one again, which would blur it.
                    let again = self
                        .frames
                        .borrow()
                        .as_ref()
                        .is_some_and(|last| last.jpeg == frame.jpeg);
                    if again {
                        self.taken(&frame);
                    } else if let Some(before) = self.frames.send_replace(Some(Arc::new(frame)))
                        && !before.seen.load(Ordering::Relaxed)
                    {
                        // Nobody took it, and nobody will: the browser sends no more while two
                        // are not told of.
                        self.taken(&before);
                    }
                }
            }
            "Page.frameStartedLoading" | "Page.frameStoppedLoading" => {
                // Only the page as a whole, whose frame has the name of its window.
                let target = self.state().shown.clone();
                if params["frameId"].as_str() == Some(target.as_str()) {
                    let loading = event.method == "Page.frameStartedLoading";
                    self.state().loading = loading;
                    self.loading.send_replace(loading);
                    // Asked for while a page loads, pictures sometimes never come: they are
                    // asked for again once it has.
                    let casting = self.state().casting;
                    if !loading
                        && casting
                        && let Err(error) = self.recast().await
                    {
                        tracing::debug!(%error, "could not take the pictures again");
                    }
                    self.changed.send_replace(());
                }
            }
            "Page.frameNavigated" | "Page.navigatedWithinDocument" => {
                self.changed.send_replace(());
            }
            _ => {}
        }
    }

    pub(crate) async fn close(&self) {
        let tabs = std::mem::take(&mut self.state().tabs);
        self.running.tabs.fetch_sub(tabs.len(), Ordering::Relaxed);
        for tab in tabs {
            self.running.rule.at(&tab.target, None);
            // Failing means it is already gone.
            let _ = self
                .cdp
                .call(None, "Target.closeTarget", json!({"targetId": tab.target}))
                .await;
        }
        self.changed.send_replace(());
    }

    pub(crate) fn is_open(&self) -> bool {
        !self.state().tabs.is_empty()
    }

    pub(crate) fn is_loading(&self) -> bool {
        self.state().loading
    }

    /// What the dialogs said since this was last asked.
    pub(crate) fn take_said(&self) -> Vec<String> {
        std::mem::take(&mut self.state().said)
    }

    pub(crate) async fn place(&self) -> Result<Place, BrowserError> {
        let history = self.call("Page.getNavigationHistory", json!({})).await?;
        let entries = history["entries"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        let index = history["currentIndex"].as_u64().unwrap_or_default();
        let index = usize::try_from(index).unwrap_or_default();
        let url = |at: usize| entries.get(at).map(|entry| text_of(&entry["url"]));
        let current = url(index).unwrap_or_default();
        let known = self.known();
        Ok(Place {
            title: entries
                .get(index)
                .map(|entry| known.scrub(&text_of(&entry["title"])).into_owned())
                .unwrap_or_default(),
            // The blank page a window starts with is nowhere to go back to.
            back: index > 0 && url(index - 1).is_some_and(|url| url != BLANK),
            forward: index + 1 < entries.len(),
            url: said_url(current, &known),
        })
    }

    /// Goes to an address and waits for it to load. Says why when it could not.
    pub(crate) async fn go(&self, url: &str) -> Result<Option<String>, BrowserError> {
        let went = self.call("Page.navigate", json!({"url": url})).await?;
        let failed = went["errorText"].as_str().filter(|why| !why.is_empty());
        let failed = failed.map(str::to_owned);
        self.settle().await;
        Ok(failed)
    }

    /// A command whose answer nobody waits for.
    pub(crate) fn tell(&self, method: &str, params: Value) -> Result<(), BrowserError> {
        self.cdp.tell(Some(&self.session()?), method, params);
        Ok(())
    }

    /// The entry of the history that far from here: back is -1, forward is 1.
    pub(crate) async fn entry(&self, by: i64) -> Result<Option<Value>, BrowserError> {
        let history = self.call("Page.getNavigationHistory", json!({})).await?;
        let index = history["currentIndex"].as_i64().unwrap_or_default() + by;
        let entry = usize::try_from(index)
            .ok()
            .and_then(|index| history["entries"].get(index));
        let entry = entry.filter(|entry| entry["url"] != BLANK);
        Ok(entry.map(|entry| entry["id"].clone()))
    }

    /// Waits for what was just done to show, and for a page it led to, to load.
    pub(crate) async fn settle(&self) {
        let mut loading = self.loading.subscribe();
        sleep(SETTLE).await;
        // It may go on loading for long: what is there then is what is used.
        let _ = timeout(LOAD_WITHIN, loading.wait_for(|loading| !loading)).await;
    }

    /// Whether the size is another than it was.
    pub(crate) async fn resize(&self, size: Size) -> Result<bool, BrowserError> {
        let size = size.within_bounds();
        {
            let mut state = self.state();
            if state.size == size {
                return Ok(false);
            }
            state.size = size;
        }
        self.recast().await?;
        Ok(true)
    }

    /// Pictures what moves smaller, or as large as it is looked at.
    pub(crate) async fn lighter(&self, light: bool) -> Result<(), BrowserError> {
        {
            let mut state = self.state();
            if state.light == light {
                return Ok(());
            }
            state.light = light;
            if !state.casting {
                return Ok(());
            }
        }
        self.recast().await
    }

    /// A picture of what is on the screen now, as large and clear as who looks sees it.
    pub(crate) async fn sharp(&self) -> Result<Bytes, BrowserError> {
        let options = json!({"format": "jpeg", "quality": SHARP_QUALITY});
        let taken = self.call("Page.captureScreenshot", options).await?;
        let jpeg = STANDARD.decode(text_of(&taken["data"]));
        Ok(jpeg.map_err(|_| BrowserError::Gone)?.into())
    }

    pub(crate) fn size(&self) -> Size {
        self.state().size
    }

    /// Takes pictures of what changes, or stops: nothing is captured while nobody looks.
    pub(crate) async fn cast(&self, on: bool) -> Result<(), BrowserError> {
        {
            let mut state = self.state();
            if state.casting == on {
                return Ok(());
            }
            state.casting = on;
            // Who looks next may be on a near line.
            state.light = false;
        }
        let session = self.session()?;
        if on {
            self.apply(&session).await
        } else {
            let _one = self.casts.lock().await;
            self.cdp
                .call(Some(&session), "Page.stopScreencast", json!({}))
                .await?;
            self.frames.send_replace(None);
            Ok(())
        }
    }

    /// Somebody took a picture, and the next may come.
    pub(crate) fn taken(&self, frame: &Frame) {
        let ack = json!({"sessionId": frame.ack});
        self.cdp
            .tell(Some(&frame.session), "Page.screencastFrameAck", ack);
    }

    /// What the person does, which only they do this way.
    pub(crate) async fn input(&self, input: Input) -> Result<(), BrowserError> {
        self.state().by_person = true;
        match input {
            Input::Mouse {
                kind,
                x,
                y,
                button,
                dx,
                dy,
                count,
                modifiers,
            } => {
                let kind = match kind {
                    MouseKind::Move => "mouseMoved",
                    MouseKind::Down => "mousePressed",
                    MouseKind::Up => "mouseReleased",
                    MouseKind::Wheel => "mouseWheel",
                };
                let button = match button {
                    MouseButton::None => "none",
                    MouseButton::Left => "left",
                    MouseButton::Middle => "middle",
                    MouseButton::Right => "right",
                };
                let event = json!({
                    "type": kind, "x": x, "y": y, "button": button, "clickCount": count,
                    "deltaX": dx, "deltaY": dy, "modifiers": modifiers,
                });
                // A move and a turn of the wheel are answered only with the next picture the page
                // draws, which may take seconds: all the person does next would wait behind it.
                if matches!(kind, "mouseMoved" | "mouseWheel") {
                    self.tell("Input.dispatchMouseEvent", event)?;
                } else {
                    self.call("Input.dispatchMouseEvent", event).await?;
                }
            }
            Input::Key {
                down,
                key,
                code,
                key_code,
                modifiers,
            } => {
                self.key(down, &key, &code, key_code, modifiers).await?;
            }
            Input::Text { text } => {
                self.call("Input.insertText", json!({"text": text})).await?;
            }
        }
        Ok(())
    }

    pub(crate) async fn key(
        &self,
        down: bool,
        key: &str,
        code: &str,
        key_code: u32,
        modifiers: u8,
    ) -> Result<(), BrowserError> {
        // What the key writes, when it writes: with Ctrl or Command it is a shortcut.
        let writes = match key {
            "Enter" => Some("\r"),
            _ => Some(key).filter(|key| key.chars().count() == 1 && modifiers & 0b0110 == 0),
        };
        let kind = match (down, writes) {
            (false, _) => "keyUp",
            (true, Some(_)) => "keyDown",
            (true, None) => "rawKeyDown",
        };
        let mut event = json!({
            "type": kind, "key": key, "code": code, "modifiers": modifiers,
            "windowsVirtualKeyCode": key_code, "nativeVirtualKeyCode": key_code,
        });
        if down && let Some(text) = writes {
            event["text"] = text.into();
        }
        self.call("Input.dispatchKeyEvent", event).await?;
        Ok(())
    }

    /// The tree of the document, frames and shadows included. What it says is secret stays so.
    pub(crate) async fn dom(&self) -> Result<(Dom, HashSet<i64>), BrowserError> {
        let document = self
            .call("DOM.getDocument", json!({"depth": -1, "pierce": true}))
            .await?;
        let dom = Dom::read(&document["root"]);
        let mut state = self.state();
        let now = dom.elements().filter(|one| one.secret().is_some());
        state.secrets.extend(now.map(Element::backend));
        let secrets = state.secrets.clone();
        drop(state);
        Ok((dom, secrets))
    }

    /// What hides itself in a picture of the page stays secret from then on.
    fn keep_masked(&self, painted: &Value) -> HashSet<i64> {
        let masked = unseen::masked(painted);
        self.state().secrets.extend(&masked);
        masked
    }

    /// The same, for a page that was not read.
    pub(crate) async fn mark_masked(&self) -> Result<(), BrowserError> {
        let painted = self.call("DOMSnapshot.captureSnapshot", unseen::asked());
        self.keep_masked(&painted.await?);
        Ok(())
    }

    /// The accessible tree of the page and its frames, as text.
    pub(crate) async fn outline(&self) -> Result<String, BrowserError> {
        Ok(self.shown().await?.0)
    }

    /// The outline, and whether the page has a video.
    pub(crate) async fn shown(&self) -> Result<(String, bool), BrowserError> {
        let (dom, mut secrets) = self.dom().await?;
        let painted = self.call("DOMSnapshot.captureSnapshot", unseen::asked());
        let (trees, painted) = tokio::try_join!(self.trees(), painted)?;
        secrets.extend(self.keep_masked(&painted));
        let unseen = unseen::unseen(&painted);
        let outline = read::outline(&trees, &secrets, &unseen, &self.known());
        Ok((outline, video::has_video(&dom)))
    }

    /// The accessible trees of the page and its frames, the main one first.
    pub(crate) async fn trees(&self) -> Result<Vec<Value>, BrowserError> {
        let mut trees = Vec::new();
        for id in self.frames().await? {
            // One of another site is apart from this page, and is not read.
            let read = self.call("Accessibility.getFullAXTree", json!({"frameId": id}));
            if let Ok(found) = read.await {
                trees.push(found);
            }
        }
        Ok(trees)
    }

    /// The frames of the page as the browser lists them, the main one first.
    pub(crate) async fn frames(&self) -> Result<Vec<Value>, BrowserError> {
        let mut tree = self.call("Page.getFrameTree", json!({})).await?;
        let mut ids = Vec::new();
        let mut frames = vec![tree["frameTree"].take()];
        while let Some(mut frame) = frames.pop() {
            ids.push(frame["frame"]["id"].take());
            if let Value::Array(children) = frame["childFrames"].take() {
                frames.extend(children.into_iter().rev());
            }
        }
        Ok(ids)
    }

    /// A world of our own in the page, where its scripts change nothing of what ours see.
    pub(crate) async fn world(&self, name: &str) -> Result<Value, BrowserError> {
        let frames = self.frames().await?;
        let main = frames.first().ok_or(BrowserError::Gone)?;
        self.world_in(&self.session()?, main, name).await
    }

    /// The same, in one frame of one session.
    pub(crate) async fn world_in(
        &self,
        session: &str,
        frame: &Value,
        name: &str,
    ) -> Result<Value, BrowserError> {
        let asked = json!({"frameId": frame, "worldName": name});
        let mut world = self
            .cdp
            .call(Some(session), "Page.createIsolatedWorld", asked)
            .await?;
        Ok(world["executionContextId"].take())
    }

    /// Runs a script of ours where the scripts of the page cannot change what it sees.
    pub(crate) async fn evaluate(&self, expression: String) -> Result<Value, BrowserError> {
        let world = self.world("anarchy").await?;
        let answered = self
            .call(
                "Runtime.evaluate",
                json!({"expression": expression, "contextId": world}),
            )
            .await?;
        Ok(answered["result"].clone())
    }

    /// The node a script of ours points at, by the number the tree knows it by.
    pub(crate) async fn node_of(&self, expression: String) -> Result<Option<i64>, BrowserError> {
        let found = self.evaluate(expression).await?;
        let Some(object) = found["objectId"].as_str() else {
            return Ok(None);
        };
        let described = self
            .call("DOM.describeNode", json!({"objectId": object}))
            .await?;
        Ok(described["node"]["backendNodeId"].as_i64())
    }

    /// Calls a function of ours on a node, with one value.
    pub(crate) async fn on_node(
        &self,
        backend: i64,
        function: &str,
        value: Value,
    ) -> Result<Value, BrowserError> {
        let node = self
            .call("DOM.resolveNode", json!({"backendNodeId": backend}))
            .await?;
        let answered = self
            .call(
                "Runtime.callFunctionOn",
                json!({
                    "objectId": node["object"]["objectId"], "functionDeclaration": function,
                    "arguments": [{"value": value}], "returnByValue": true,
                }),
            )
            .await?;
        Ok(answered["result"]["value"].clone())
    }

    /// A picture of what is on the screen now, at most `width` across.
    pub(crate) async fn picture(&self, width: f64) -> Result<String, BrowserError> {
        let size = self.size();
        // Small, whatever the screen of who watched: it costs the agent by its size.
        let clip = json!({
            "x": 0, "y": 0, "width": size.width, "height": size.height,
            "scale": (width / f64::from(size.width)).min(1.0) / size.scale,
        });
        let taken = self
            .call(
                "Page.captureScreenshot",
                json!({"format": "jpeg", "quality": PICTURE_QUALITY, "clip": clip}),
            )
            .await;
        Ok(text_of(&taken?["data"]))
    }
}

fn text_of(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

/// A window of its own, so that it is drawn however many others there are.
async fn new_window(cdp: &Cdp) -> Result<String, BrowserError> {
    let blank = json!({"url": BLANK, "newWindow": true});
    let made = cdp.call(None, "Target.createTarget", blank).await?;
    Ok(text_of(&made["targetId"]))
}

/// An address as it may be said. The site is what it is: only what comes after it may hold what
/// was written.
fn said_url(url: String, known: &Known) -> String {
    if url == BLANK {
        return String::new();
    }
    let after = url
        .find("://")
        .and_then(|at| url[at + 3..].find('/').map(|path| at + 3 + path));
    match after {
        Some(at) => format!("{}{}", &url[..at], known.scrub(&url[at..])),
        None => url,
    }
}
