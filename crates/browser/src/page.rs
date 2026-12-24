//! One page of a browser: where it is, what it shows, and what is done to it. A window the page
//! opens takes its place until it closes, so that there is always one to be seen.

use std::{
    collections::HashSet,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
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
    BrowserError,
    cdp::{Cdp, Event},
    dom::{Dom, Element},
    hush::{Hush, Known},
    read,
    sites::allows_site,
};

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
    /// What the browser is told once somebody took it, so that it sends the next.
    ack: i64,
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
    /// The windows of this page, each by its target and its session, the one shown last.
    open: Vec<(String, String)>,
    size: Size,
    casting: bool,
    loading: bool,
    /// What the dialogs of the page said since it was last asked.
    said: Vec<String>,
    /// Fields that were ever for the person alone: one shown as text later is still hidden.
    secrets: HashSet<i64>,
    /// What was written into this page and goes with it, such as the code of a card.
    said_here: Vec<String>,
    /// The only sites the page itself may load, while the bot uses it.
    only: Option<Vec<String>>,
}

pub(crate) struct Page {
    pub(crate) cdp: Cdp,
    state: Mutex<State>,
    /// Told when where it is, or what it is doing, changes.
    pub(crate) changed: watch::Sender<()>,
    pub(crate) frames: watch::Sender<Option<Arc<Frame>>>,
    loading: watch::Sender<bool>,
    hushed: Arc<Hush>,
}

impl Page {
    /// A window of its own, so that it is drawn however many others there are.
    pub(crate) async fn open(
        cdp: Cdp,
        size: Size,
        hushed: Arc<Hush>,
    ) -> Result<Arc<Self>, BrowserError> {
        let events = cdp.events();
        let made = cdp
            .call(
                None,
                "Target.createTarget",
                json!({"url": BLANK, "newWindow": true}),
            )
            .await?;
        let target = text_of(&made["targetId"]);
        let page = Arc::new(Self {
            cdp,
            state: Mutex::new(State {
                open: Vec::new(),
                size,
                casting: false,
                loading: false,
                said: Vec::new(),
                secrets: HashSet::new(),
                said_here: Vec::new(),
                only: None,
            }),
            hushed,
            changed: watch::Sender::new(()),
            frames: watch::Sender::new(None),
            loading: watch::Sender::new(false),
        });
        page.enter(target).await?;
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

    fn session(&self) -> Result<String, BrowserError> {
        let state = self.state();
        let shown = state.open.last().map(|(_, session)| session.clone());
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

    /// Takes a window as the one of this page.
    async fn enter(&self, target: String) -> Result<(), BrowserError> {
        let attached = self
            .cdp
            .call(
                None,
                "Target.attachToTarget",
                json!({"targetId": target, "flatten": true}),
            )
            .await?;
        let session = text_of(&attached["sessionId"]);
        let (size, casting, kept) = {
            let mut state = self.state();
            state.open.push((target, session.clone()));
            (state.size, state.casting, state.only.is_some())
        };
        if kept {
            self.intercept(&session, true).await?;
        }
        let cdp = &self.cdp;
        let at = Some(session.as_str());
        cdp.call(at, "Page.enable", json!({})).await?;
        // No file of the computer is ever chosen.
        cdp.call(
            at,
            "Page.setInterceptFileChooserDialog",
            json!({"enabled": true}),
        )
        .await?;
        self.apply(&session, size, casting).await
    }

    async fn apply(&self, session: &str, size: Size, casting: bool) -> Result<(), BrowserError> {
        let at = Some(session);
        let metrics = json!({
            "width": size.width, "height": size.height,
            "deviceScaleFactor": size.scale, "mobile": false,
        });
        self.cdp
            .call(at, "Emulation.setDeviceMetricsOverride", metrics)
            .await?;
        if casting {
            let pixels = |side: u32| (f64::from(side) * size.scale).round();
            let options = json!({
                "format": "jpeg", "quality": PICTURE_QUALITY,
                "maxWidth": pixels(size.width), "maxHeight": pixels(size.height),
            });
            self.cdp.call(at, "Page.startScreencast", options).await?;
        }
        Ok(())
    }

    /// Keeps the page itself to these sites: neither a link nor a redirect loads another. With
    /// none, any is loaded again.
    pub(crate) async fn keep_to(&self, sites: Option<&[String]>) -> Result<(), BrowserError> {
        let (was, sessions): (bool, Vec<String>) = {
            let mut state = self.state();
            let was = state.only.is_some();
            state.only = sites.map(<[String]>::to_vec);
            let sessions = state.open.iter().map(|(_, session)| session.clone());
            (was, sessions.collect())
        };
        if was || sites.is_some() {
            for session in sessions {
                self.intercept(&session, sites.is_some()).await?;
            }
        }
        Ok(())
    }

    /// Has each document asked of us before it is loaded, or no longer.
    async fn intercept(&self, session: &str, on: bool) -> Result<(), BrowserError> {
        let (method, params) = if on {
            let documents = json!({"patterns": [{"resourceType": "Document"}]});
            ("Fetch.enable", documents)
        } else {
            ("Fetch.disable", json!({}))
        };
        self.cdp.call(Some(session), method, params).await.map(drop)
    }

    /// Lets a document that was held be loaded, or not. What a page frames is part of what it
    /// shows, so only where the page itself goes counts.
    fn paused(&self, session: &str, params: &Value) {
        let allowed = {
            let state = self.state();
            let window = state.open.iter().find(|(_, one)| one == session);
            let Some((target, _)) = window else {
                return;
            };
            let url = params["request"]["url"].as_str().unwrap_or_default();
            params["frameId"].as_str() != Some(target.as_str())
                || state
                    .only
                    .as_ref()
                    .is_none_or(|sites| allows_site(sites, url))
        };
        let request = &params["requestId"];
        let (method, answer) = if allowed {
            ("Fetch.continueRequest", json!({"requestId": request}))
        } else {
            let answer = json!({"requestId": request, "errorReason": "BlockedByClient"});
            ("Fetch.failRequest", answer)
        };
        self.cdp.tell(Some(session), method, answer);
    }

    async fn follow(self: Arc<Self>, mut events: broadcast::Receiver<Arc<Event>>) {
        loop {
            match events.recv().await {
                Ok(event) => self.heard(&event).await,
                Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(broadcast::error::RecvError::Closed) => break,
            }
            if self.state().open.is_empty() {
                break;
            }
        }
    }

    async fn heard(&self, event: &Event) {
        let params = &event.params;
        let Some(session) = &event.session else {
            return self.heard_of_windows(event).await;
        };
        // Of any window of this page, shown or not.
        if event.method == "Fetch.requestPaused" {
            return self.paused(session, params);
        }
        let shown = self.session().ok();
        if event.session != shown {
            return;
        }
        match event.method.as_str() {
            "Page.screencastFrame" => {
                let jpeg = params["data"]
                    .as_str()
                    .and_then(|data| STANDARD.decode(data).ok());
                if let Some(jpeg) = jpeg {
                    let frame = Frame {
                        jpeg: jpeg.into(),
                        ack: params["sessionId"].as_i64().unwrap_or_default(),
                    };
                    self.frames.send_replace(Some(Arc::new(frame)));
                }
            }
            "Page.javascriptDialogOpening" => {
                // Only a warning and the question of leaving are gone on with.
                let kind = params["type"].as_str().unwrap_or_default();
                let accept = matches!(kind, "alert" | "beforeunload");
                self.cdp.tell(
                    shown.as_deref(),
                    "Page.handleJavaScriptDialog",
                    json!({"accept": accept}),
                );
                let message = text_of(&params["message"]);
                if !message.is_empty() {
                    self.state().said.push(message);
                }
            }
            "Page.frameStartedLoading" | "Page.frameStoppedLoading" => {
                // Only the page as a whole, whose frame has the name of its window.
                let target = self.state().open.last().map(|(target, _)| target.clone());
                if params["frameId"].as_str() == target.as_deref() {
                    let loading = event.method == "Page.frameStartedLoading";
                    self.state().loading = loading;
                    self.loading.send_replace(loading);
                    self.changed.send_replace(());
                }
            }
            "Page.frameNavigated" | "Page.navigatedWithinDocument" => {
                self.changed.send_replace(());
            }
            _ => {}
        }
    }

    /// A window opened from this one takes its place, and gives it back when it closes.
    async fn heard_of_windows(&self, event: &Event) {
        let info = &event.params["targetInfo"];
        match event.method.as_str() {
            "Target.targetCreated" if info["type"] == "page" => {
                let opener = info["openerId"].as_str();
                let ours = self
                    .state()
                    .open
                    .iter()
                    .any(|(target, _)| Some(target.as_str()) == opener);
                if ours {
                    if let Err(error) = self.enter(text_of(&info["targetId"])).await {
                        tracing::debug!(%error, "could not follow a new window");
                    }
                    self.changed.send_replace(());
                }
            }
            "Target.targetDestroyed" => {
                let gone = event.params["targetId"].as_str();
                let back = {
                    let mut state = self.state();
                    let before = state.open.len();
                    state
                        .open
                        .retain(|(target, _)| Some(target.as_str()) != gone);
                    let closed = before != state.open.len();
                    let shown = state.open.last().map(|(_, session)| session.clone());
                    closed.then_some(shown.map(|shown| (shown, state.size, state.casting)))
                };
                let closed = back.is_some();
                if let Some(Some((session, size, casting))) = back
                    && let Err(error) = self.apply(&session, size, casting).await
                {
                    tracing::debug!(%error, "could not go back to the window before");
                }
                if closed {
                    self.changed.send_replace(());
                }
            }
            _ => {}
        }
    }

    pub(crate) async fn close(&self) {
        let windows = std::mem::take(&mut self.state().open);
        for (target, _) in windows {
            // Failing means it is already gone.
            let _ = self
                .cdp
                .call(None, "Target.closeTarget", json!({"targetId": target}))
                .await;
        }
        self.changed.send_replace(());
    }

    pub(crate) fn is_open(&self) -> bool {
        !self.state().open.is_empty()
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
            url: if current == BLANK {
                String::new()
            } else {
                // The site is what it is: only what comes after it may hold what was written.
                let after = current
                    .find("://")
                    .and_then(|at| current[at + 3..].find('/').map(|path| at + 3 + path));
                match after {
                    Some(at) => format!("{}{}", &current[..at], known.scrub(&current[at..])),
                    None => current,
                }
            },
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

    pub(crate) async fn resize(&self, size: Size) -> Result<(), BrowserError> {
        let size = size.within_bounds();
        let casting = {
            let mut state = self.state();
            if state.size == size {
                return Ok(());
            }
            state.size = size;
            state.casting
        };
        let session = self.session()?;
        if casting {
            self.cdp
                .call(Some(&session), "Page.stopScreencast", json!({}))
                .await?;
        }
        self.apply(&session, size, casting).await
    }

    pub(crate) fn size(&self) -> Size {
        self.state().size
    }

    /// Takes pictures of what changes, or stops: nothing is captured while nobody looks.
    pub(crate) async fn cast(&self, on: bool) -> Result<(), BrowserError> {
        let size = {
            let mut state = self.state();
            if state.casting == on {
                return Ok(());
            }
            state.casting = on;
            state.size
        };
        let session = self.session()?;
        if on {
            self.apply(&session, size, true).await
        } else {
            self.cdp
                .call(Some(&session), "Page.stopScreencast", json!({}))
                .await?;
            self.frames.send_replace(None);
            Ok(())
        }
    }

    /// Somebody took a picture, and the next may come.
    pub(crate) fn taken(&self, frame: &Frame) {
        if let Ok(session) = self.session() {
            let ack = json!({"sessionId": frame.ack});
            self.cdp
                .tell(Some(&session), "Page.screencastFrameAck", ack);
        }
    }

    pub(crate) async fn input(&self, input: Input) -> Result<(), BrowserError> {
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
                self.call("Input.dispatchMouseEvent", event).await?;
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

    /// The accessible tree of the page and its frames, as text.
    pub(crate) async fn outline(&self) -> Result<String, BrowserError> {
        let (_, secrets) = self.dom().await?;
        let trees = self.trees().await?;
        Ok(read::outline(&trees, &secrets, &self.known()))
    }

    /// The accessible trees of the page and its frames, the main one first.
    pub(crate) async fn trees(&self) -> Result<Vec<Value>, BrowserError> {
        let tree = self.call("Page.getFrameTree", json!({})).await?;
        let mut trees = Vec::new();
        let mut frames = vec![&tree["frameTree"]];
        while let Some(frame) = frames.pop() {
            let id = &frame["frame"]["id"];
            // One of another site is apart from this page, and is not read.
            let read = self.call("Accessibility.getFullAXTree", json!({"frameId": id}));
            if let Ok(found) = read.await {
                trees.push(found);
            }
            frames.extend(frame["childFrames"].as_array().into_iter().flatten().rev());
        }
        Ok(trees)
    }

    /// A world of our own in the page, where its scripts change nothing of what ours see.
    pub(crate) async fn world(&self, name: &str) -> Result<Value, BrowserError> {
        let tree = self.call("Page.getFrameTree", json!({})).await?;
        let mut world = self
            .call(
                "Page.createIsolatedWorld",
                json!({"frameId": tree["frameTree"]["frame"]["id"], "worldName": name}),
            )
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

    /// A picture of what is on the screen now.
    pub(crate) async fn picture(&self) -> Result<String, BrowserError> {
        let size = self.size();
        // Small, whatever the screen of who watched: it costs the agent by its size.
        let clip = json!({
            "x": 0, "y": 0, "width": size.width, "height": size.height,
            "scale": (1024.0 / f64::from(size.width)).min(1.0) / size.scale,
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
