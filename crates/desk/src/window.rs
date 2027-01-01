//! The window of the program: the Chromium of the computer as an application window, with a
//! profile of its own, driven through a pipe. Links to other sites open in the usual browser.

use std::{collections::HashSet, ffi::OsString, fs, path::Path, sync::Arc, time::Duration};

use anarchy_browser::{Cdp, Event};
use anarchy_platform::{chromium, process::Tree, program};
use serde_json::{Value, json};
use tokio::{
    sync::broadcast::{self, error::RecvError},
    task::JoinHandle,
    time::timeout,
};

/// The profile of the window, in the data folder.
const PROFILE: &str = "window";
/// How long a browser has to answer the first time.
const STARTS_WITHIN: Duration = Duration::from_secs(20);
/// How long it has to end by itself before it is ended.
const ENDS_WITHIN: Duration = Duration::from_secs(5);
/// How long the screen has to shrink the window or to show it, and how often it is looked at.
const TURNS_WITHIN: Duration = Duration::from_secs(1);
const TURNS_EVERY: Duration = Duration::from_millis(20);

pub(crate) struct Window {
    cdp: Cdp,
    /// The machine the program is served by: its pages stay in the window.
    host: String,
    ended: JoinHandle<()>,
}

impl Window {
    /// Opens `address` in a window of `browser`. `None` when it does not work as asked.
    pub(crate) async fn open(browser: &Path, data: &Path, address: &str) -> Option<Self> {
        let driven = match chromium::spawn_seen(browser, &arguments(data, address)) {
            Ok(driven) => driven,
            Err(error) => {
                tracing::warn!(%error, "the browser did not start");
                return None;
            }
        };
        let mut errors = driven.errors;
        // Read so that it never waits for room to write.
        tokio::spawn(async move { tokio::io::copy(&mut errors, &mut tokio::io::sink()).await });
        let cdp = Cdp::start(driven.input, driven.output);
        let events = cdp.events();
        let asked = cdp.call_within(STARTS_WITHIN, None, "Browser.getVersion", json!({}));
        if let Err(error) = asked.await {
            tracing::warn!(%error, "the browser does not answer");
            return None;
        }
        let discover = json!({"discover": true});
        cdp.call(None, "Target.setDiscoverTargets", discover)
            .await
            .ok()?;
        let host = host(address).to_owned();
        let ended = tokio::spawn(watch(cdp.clone(), events, driven.tree, host.clone()));
        Some(Self { cdp, host, ended })
    }

    /// Resolves once the window is closed.
    pub(crate) async fn closed(&mut self) {
        // An error means that the watch itself is gone, and the window with it.
        let _ = (&mut self.ended).await;
    }

    /// Brings the window to the front, at `route` when one is said.
    pub(crate) async fn front(&self, route: &str) -> bool {
        self.try_front(route).await.is_some()
    }

    async fn try_front(&self, route: &str) -> Option<()> {
        let targets = self.ask_browser("Target.getTargets", json!({})).await?;
        let page = targets["targetInfos"]
            .as_array()?
            .iter()
            .filter(|target| target["type"] == "page")
            .find(|target| host(text(&target["url"])) == self.host)?;
        let target = json!({"targetId": page["targetId"]});
        self.ask_browser("Target.activateTarget", target.clone())
            .await?;
        let window = self
            .ask_browser("Browser.getWindowForTarget", target)
            .await?;
        let was = text(&window["bounds"]["windowState"]);
        // Shrunk and shown again: what brings it over the others where activating does not.
        let states = ["minimized", "normal"].into_iter();
        let back = Some(was).filter(|was| matches!(*was, "maximized" | "fullscreen"));
        for state in states.chain(back) {
            self.turn(&window["windowId"], state).await?;
        }
        if !route.is_empty() {
            let here = text(&page["url"]).split('#').next().unwrap_or_default();
            let attach = json!({"targetId": page["targetId"], "flatten": true});
            let attached = self.ask_browser("Target.attachToTarget", attach).await?;
            let session = text(&attached["sessionId"]);
            let to = json!({"url": format!("{here}{route}")});
            self.cdp
                .call(Some(session), "Page.navigate", to)
                .await
                .ok()?;
            let detach = json!({"sessionId": session});
            self.ask_browser("Target.detachFromTarget", detach).await?;
        }
        Some(())
    }

    /// Puts the window in `state` and waits for the screen to have done it: the browser answers
    /// before, and a window asked to come back before it has shrunk would stay shrunk.
    async fn turn(&self, window: &Value, state: &str) -> Option<()> {
        let bounds = json!({"windowId": window, "bounds": {"windowState": state}});
        self.ask_browser("Browser.setWindowBounds", bounds).await?;
        let turned = async {
            loop {
                let asked = json!({"windowId": window});
                let now = self.ask_browser("Browser.getWindowBounds", asked).await?;
                if (text(&now["bounds"]["windowState"]) == "minimized") == (state == "minimized") {
                    return Some(());
                }
                tokio::time::sleep(TURNS_EVERY).await;
            }
        };
        // A screen that never shrinks its windows has nothing to wait for.
        timeout(TURNS_WITHIN, turned).await.unwrap_or(Some(()))
    }

    /// A command to the whole browser, and what it answers.
    async fn ask_browser(&self, method: &str, params: Value) -> Option<Value> {
        self.cdp.call(None, method, params).await.ok()
    }

    /// Closes the window.
    pub(crate) async fn close(mut self) {
        self.cdp.tell(None, "Browser.close", json!({}));
        self.closed().await;
    }
}

fn arguments(data: &Path, address: &str) -> Vec<OsString> {
    let folder = data.join(PROFILE);
    let kept = fs::read_to_string(folder.join("Default/Preferences")).unwrap_or_default();
    let mut profile = OsString::from("--user-data-dir=");
    profile.push(folder);
    let mut args = vec![
        "--remote-debugging-pipe".into(),
        profile,
        format!("--app={address}").into(),
        "--no-first-run".into(),
        "--no-default-browser-check".into(),
        "--password-store=basic".into(),
        "--disable-features=Translate".into(),
    ];
    if cfg!(target_os = "linux") {
        // Names the window after the entry of the menu of applications, on X11 and on Wayland.
        args.push("--class=anarchy-bot".into());
    }
    args.extend(place(&kept, address).into_iter().map(OsString::from));
    args
}

/// Where and how large the window was when it was closed. Chromium writes it under the name of the
/// machine and the path, and does not find it again when there is a dot in them, as there is in
/// every address of ours. It brings what would be out of the screen back to it by itself.
fn place(preferences: &str, address: &str) -> Vec<String> {
    let preferences: Value = serde_json::from_str(preferences).unwrap_or_default();
    let whole = address.split(['?', '#']).next().unwrap_or_default();
    let after = whole.split_once("://").map_or("", |(_, after)| after);
    let path = after.find('/').map_or("/", |at| &after[at..]);
    let name = format!("{}_{path}", host(address));
    let kept = &preferences["browser"]["app_window_placement"];
    let place = name.split('.').fold(kept, |at, part| &at[part]);
    if place["maximized"] == true {
        return vec!["--start-maximized".to_owned()];
    }
    let side = |name: &str| place[name].as_i64();
    let (Some(left), Some(top)) = (side("left"), side("top")) else {
        return Vec::new();
    };
    let (Some(right), Some(bottom)) = (side("right"), side("bottom")) else {
        return Vec::new();
    };
    vec![
        format!("--window-size={},{}", right - left, bottom - top),
        format!("--window-position={left},{top}"),
    ]
}

/// Sends the links to other sites out, and ends the browser with its last window.
async fn watch(
    cdp: Cdp,
    mut events: broadcast::Receiver<Arc<Event>>,
    mut tree: Tree,
    host: String,
) {
    let mut pages = Pages::new(host);
    loop {
        let event = tokio::select! {
            event = events.recv() => event,
            _ = tree.wait() => return,
        };
        let event = match event {
            Ok(event) => event,
            Err(RecvError::Lagged(_)) => continue,
            Err(RecvError::Closed) => break,
        };
        match pages.take(&event.method, &event.params) {
            Then::Nothing => {}
            Then::SendOut { target, address } => {
                // On a thread of its own: the opener of Linux waits for the browser.
                tokio::task::spawn_blocking(move || {
                    if let Err(error) = program::open_in_browser(&address) {
                        tracing::warn!(%error, "could not open a link");
                    }
                });
                cdp.tell(None, "Target.closeTarget", json!({"targetId": target}));
            }
            Then::Close => {
                cdp.tell(None, "Browser.close", json!({}));
                break;
            }
        }
    }
    // Dropping the tree ends what is left.
    let _ = timeout(ENDS_WITHIN, tree.wait()).await;
}

#[derive(Debug, PartialEq, Eq)]
enum Then {
    Nothing,
    /// A page of another site: it opens in the usual browser.
    SendOut {
        target: String,
        address: String,
    },
    /// No window is left.
    Close,
}

/// The windows and tabs of the browser. Each is judged by the first address it gets: one that
/// starts here and is sent on, as a sign in to a service is, stays.
struct Pages {
    host: String,
    open: HashSet<String>,
    judged: HashSet<String>,
}

impl Pages {
    fn new(host: String) -> Self {
        Self {
            host,
            open: HashSet::new(),
            judged: HashSet::new(),
        }
    }

    fn take(&mut self, method: &str, params: &Value) -> Then {
        if method == "Target.targetDestroyed" {
            let gone = self.open.remove(text(&params["targetId"]));
            return if gone && self.open.is_empty() {
                Then::Close
            } else {
                Then::Nothing
            };
        }
        let info = &params["targetInfo"];
        let told = matches!(method, "Target.targetCreated" | "Target.targetInfoChanged");
        if !told || info["type"] != "page" {
            return Then::Nothing;
        }
        let target = text(&info["targetId"]).to_owned();
        self.open.insert(target.clone());
        let address = text(&info["url"]);
        if self.judged.contains(&target) || address.is_empty() || address == "about:blank" {
            return Then::Nothing;
        }
        self.judged.insert(target.clone());
        let web = address.starts_with("http://") || address.starts_with("https://");
        let there = host(address);
        if !web || there == self.host || matches!(there, "127.0.0.1" | "localhost") {
            return Then::Nothing;
        }
        // Closing it says it is gone, which must not count as the last window.
        self.open.remove(&target);
        Then::SendOut {
            target,
            address: address.to_owned(),
        }
    }
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

/// The machine of an address of the web, without its port.
fn host(address: &str) -> &str {
    let after = address.split_once("://").map_or("", |(_, after)| after);
    let named = after.split(['/', '?', '#']).next().unwrap_or_default();
    let named = named.rsplit_once('@').map_or(named, |(_, named)| named);
    match named.rsplit_once(':') {
        Some((name, port)) if port.bytes().all(|byte| byte.is_ascii_digit()) => name,
        _ => named,
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Result, ensure};

    use super::*;

    fn says(pages: &mut Pages, id: &str, url: &str) -> Then {
        let info = json!({"targetInfo": {"targetId": id, "type": "page", "url": url}});
        pages.take("Target.targetInfoChanged", &info)
    }

    fn gone(pages: &mut Pages, id: &str) -> Then {
        pages.take("Target.targetDestroyed", &json!({"targetId": id}))
    }

    /// Catches a link of another site that stays in the window, and a sign in to a service that
    /// the window sends away halfway.
    #[test]
    fn only_a_page_that_starts_on_another_site_goes_to_the_usual_browser() -> Result<()> {
        let mut pages = Pages::new("house.example".to_owned());
        ensure!(says(&mut pages, "main", "https://house.example/enter?once=1") == Then::Nothing);

        ensure!(says(&mut pages, "link", "about:blank") == Then::Nothing);
        let out = says(&mut pages, "link", "https://other.example:443/page");
        ensure!(matches!(out, Then::SendOut { .. }), "{out:?}");
        ensure!(gone(&mut pages, "link") == Then::Nothing);

        ensure!(says(&mut pages, "service", "https://house.example:8443/visit") == Then::Nothing);
        ensure!(says(&mut pages, "service", "https://service.example/sign") == Then::Nothing);
        ensure!(says(&mut pages, "app", "http://localhost:3000/") == Then::Nothing);
        Ok(())
    }

    /// Catches a browser left running with no window, and one closed with a window still open.
    #[test]
    fn the_browser_ends_with_its_last_window() -> Result<()> {
        let mut pages = Pages::new("127.0.0.1".to_owned());
        says(&mut pages, "one", "http://127.0.0.1:1/");
        says(&mut pages, "two", "http://127.0.0.1:1/other");
        ensure!(gone(&mut pages, "one") == Then::Nothing);
        ensure!(gone(&mut pages, "two") == Then::Close);
        Ok(())
    }

    /// Catches a window that forgets the size the person gave it.
    #[test]
    fn the_window_opens_where_it_was_closed() -> Result<()> {
        let address = "http://127.0.0.1:4317/enter?once=1#/janela";
        let kept = |maximized: bool| {
            let place =
                json!({"left": 10, "top": 24, "right": 830, "bottom": 664, "maximized": maximized});
            let places = json!({"127": {"0": {"0": {"1_/enter": place}}}});
            json!({"browser": {"app_window_placement": places}}).to_string()
        };
        let there = ["--window-size=820,640", "--window-position=10,24"];
        ensure!(place(&kept(false), address) == there);
        ensure!(place(&kept(true), address) == ["--start-maximized"]);
        // The first time, and a page of another path.
        ensure!(place("", address).is_empty());
        ensure!(place(&kept(false), "http://127.0.0.1:4317/").is_empty());
        Ok(())
    }

    /// Catches an address read as another machine than it names.
    #[test]
    fn the_machine_of_an_address_is_read() -> Result<()> {
        ensure!(host("http://127.0.0.1:7777/enter") == "127.0.0.1");
        ensure!(host("https://a.example?x=1") == "a.example");
        ensure!(host("https://a.example:1@b.example/") == "b.example");
        ensure!(host("mailto:someone@a.example").is_empty());
        Ok(())
    }
}
