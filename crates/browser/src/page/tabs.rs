//! The tabs of a page: each a window of the browser, one of them shown and one the bot works in.
//! What is not waited for is stopped, so that it takes no processor.

use std::{collections::HashSet, sync::atomic::Ordering};

use serde::Serialize;
use serde_json::{Value, json};

use super::{Page, State, new_window, said_url, text_of};
use crate::{BrowserError, act::site_of};

/// How many tabs a browser holds. Each takes memory.
pub(super) const MOST_TABS: usize = 8;
const MOST_SELECTED: usize = 100_000;
/// The field that has the focus, through shadows and frames of the same site.
const FOCUSED: &str = "(()=>{let a=document.activeElement;for(;;){\
    const d=a?.shadowRoot??a?.contentDocument;if(!d?.activeElement)return a;a=d.activeElement}})()";

/// One window of the page.
pub(super) struct Tab {
    pub(super) target: String,
    pub(super) session: String,
    /// The one it was opened from, which is shown again once it closes.
    opener: Option<String>,
    /// Whether the person opened it: the bot does not take it as its own.
    theirs: bool,
    url: String,
    title: String,
    stopped: bool,
}

/// A tab as the screen lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TabSeen {
    pub id: String,
    pub title: String,
    pub url: String,
    pub shown: bool,
}

impl State {
    pub(super) fn shown_tab(&self) -> Option<&Tab> {
        self.tab(&self.shown)
    }

    fn tab(&self, target: &str) -> Option<&Tab> {
        self.tabs.iter().find(|tab| tab.target == target)
    }

    /// Those something is waited for in: the one seen, the bot's, and the ones they were opened
    /// from, which a window such as one to sign in answers to.
    fn awake(&self) -> HashSet<String> {
        let mut awake = HashSet::new();
        if self.resting {
            return awake;
        }
        for from in [&self.shown, &self.bot] {
            let mut next = Some(from.clone());
            while let Some(target) = next {
                next = self.tab(&target).and_then(|tab| tab.opener.clone());
                if !awake.insert(target) {
                    break;
                }
            }
        }
        awake
    }
}

impl Page {
    pub(crate) fn tabs(&self) -> Vec<TabSeen> {
        let known = self.known();
        let state = self.state();
        let seen = |tab: &Tab| TabSeen {
            id: tab.target.clone(),
            title: known.scrub(&tab.title).into_owned(),
            url: said_url(tab.url.clone(), &known),
            shown: tab.target == state.shown,
        };
        state.tabs.iter().map(seen).collect()
    }

    /// Says again where each tab is, once what is fetched at a site changed.
    pub(crate) fn whole_changed(&self) {
        for tab in &self.state().tabs {
            let site = site_of(&tab.url);
            self.running.rule.at(&tab.target, site.as_deref());
        }
    }

    /// Takes a window as one more tab, shown.
    pub(super) async fn enter(
        &self,
        target: String,
        opener: Option<String>,
        theirs: bool,
    ) -> Result<(), BrowserError> {
        let attach = json!({"targetId": target, "flatten": true});
        let attached = self.cdp.call(None, "Target.attachToTarget", attach).await?;
        let session = text_of(&attached["sessionId"]);
        let (before, kept) = {
            let mut state = self.state();
            let before = state.shown_tab().map(|tab| tab.session.clone());
            if !theirs {
                state.bot = target.clone();
            }
            state.shown = target.clone();
            state.loading = false;
            state.tabs.push(Tab {
                target,
                session: session.clone(),
                opener,
                theirs,
                url: String::new(),
                title: String::new(),
                stopped: false,
            });
            (before.filter(|_| state.casting), state.only.is_some())
        };
        self.running.tabs.fetch_add(1, Ordering::Relaxed);
        if let Some(before) = before {
            self.cdp
                .tell(Some(&before), "Page.stopScreencast", json!({}));
        }
        if kept {
            self.intercept(&session, true).await?;
        }
        let at = Some(session.as_str());
        self.cdp.call(at, "Page.enable", json!({})).await?;
        // No file of the computer is ever chosen.
        let files = json!({"enabled": true});
        self.cdp
            .call(at, "Page.setInterceptFileChooserDialog", files)
            .await?;
        self.settle_tabs();
        self.apply(&session).await
    }

    /// Stops those nothing is waited for in, and lets the others go on.
    fn settle_tabs(&self) {
        let mut state = self.state();
        let awake = state.awake();
        for tab in &mut state.tabs {
            let stop = !awake.contains(&tab.target);
            if tab.stopped != stop {
                tab.stopped = stop;
                let at = Some(tab.session.as_str());
                // Freezing also hides the window, and going on does not show it again: emulated
                // focus does, and is dropped first so that it can be hidden.
                let focus = json!({"enabled": !stop});
                self.cdp
                    .tell(at, "Emulation.setFocusEmulationEnabled", focus);
                let life = if stop { "frozen" } else { "active" };
                let life = json!({"state": life});
                self.cdp.tell(at, "Page.setWebLifecycleState", life);
            }
        }
    }

    /// Stops all of it while nothing is waited for in it, or lets it go on.
    pub(crate) fn rest(&self, resting: bool) {
        tracing::warn!(resting, "PROBE rest");
        self.state().resting = resting;
        self.settle_tabs();
    }

    /// Another, empty, which is shown. False when the browser holds as many as it may.
    pub(crate) async fn new_tab(&self) -> Result<bool, BrowserError> {
        if self.running.tabs.load(Ordering::Relaxed) >= MOST_TABS {
            return Ok(false);
        }
        self.state().by_person = true;
        let target = new_window(&self.cdp).await?;
        self.enter(target, None, true).await?;
        self.changed.send_replace(());
        Ok(true)
    }

    /// Shows the one the person chose.
    pub(crate) async fn switch_tab(&self, target: &str) -> Result<(), BrowserError> {
        self.state().by_person = true;
        self.show_tab(target).await
    }

    /// Closes one the person chose, unless it is the only one.
    pub(crate) async fn close_tab(&self, target: &str) -> Result<(), BrowserError> {
        {
            let mut state = self.state();
            if state.tabs.len() < 2 || state.tab(target).is_none() {
                return Ok(());
            }
            state.by_person = true;
        }
        let which = json!({"targetId": target});
        self.cdp.call(None, "Target.closeTarget", which).await?;
        self.gone(target).await
    }

    /// Goes back to the tab the bot works in, awake, before it looks or acts.
    pub(crate) async fn to_bot(&self) -> Result<(), BrowserError> {
        let bot = {
            let mut state = self.state();
            state.by_person = false;
            state.resting = false;
            state.bot.clone()
        };
        self.show_tab(&bot).await
    }

    async fn show_tab(&self, target: &str) -> Result<(), BrowserError> {
        let change = {
            let mut state = self.state();
            let next = state.tab(target).map(|tab| tab.session.clone());
            let before = state.shown_tab().map(|tab| tab.session.clone());
            let change = next.filter(|_| state.shown != target);
            if change.is_some() {
                state.shown = target.to_owned();
                state.loading = false;
            }
            change.map(|next| (before.filter(|_| state.casting), next))
        };
        self.settle_tabs();
        if let Some((before, next)) = change {
            if let Some(before) = before {
                self.cdp
                    .tell(Some(&before), "Page.stopScreencast", json!({}));
            }
            self.apply(&next).await?;
            self.changed.send_replace(());
        }
        Ok(())
    }

    /// Forgets a window that closed, and shows the one it was opened from, or the one before.
    async fn gone(&self, target: &str) -> Result<(), BrowserError> {
        let next = {
            let mut state = self.state();
            let Some(at) = state.tabs.iter().position(|tab| tab.target == target) else {
                return Ok(());
            };
            let closed = state.tabs.remove(at);
            let back = closed
                .opener
                .filter(|opener| state.tab(opener).is_some())
                .or_else(|| {
                    let near = state.tabs.get(at.saturating_sub(1));
                    near.map(|tab| tab.target.clone())
                })
                .unwrap_or_default();
            if state.bot == target {
                state.bot = back.clone();
            }
            (state.shown == target).then_some(back)
        };
        self.running.tabs.fetch_sub(1, Ordering::Relaxed);
        self.running.rule.at(target, None);
        if let Some(back) = next {
            // Named so that showing it is a change.
            self.state().shown = String::new();
            self.show_tab(&back).await?;
        }
        self.changed.send_replace(());
        Ok(())
    }

    /// Windows opening and closing, and where the ones of this page are.
    pub(super) async fn heard_of_windows(&self, method: &str, params: &Value) {
        let info = &params["targetInfo"];
        let done = match method {
            "Target.targetCreated" if info["type"] == "page" => {
                let opener = info["openerId"].as_str().unwrap_or_default().to_owned();
                let theirs = {
                    let state = self.state();
                    let from = state.tab(&opener);
                    from.map(|tab| tab.theirs || state.by_person)
                };
                let Some(theirs) = theirs else {
                    return;
                };
                let target = text_of(&info["targetId"]);
                if self.running.tabs.load(Ordering::Relaxed) >= MOST_TABS {
                    let which = json!({"targetId": target});
                    self.cdp.tell(None, "Target.closeTarget", which);
                    return;
                }
                let entered = self.enter(target, Some(opener), theirs).await;
                self.changed.send_replace(());
                entered
            }
            "Target.targetInfoChanged" => {
                self.located(info["targetId"].as_str().unwrap_or_default(), info);
                Ok(())
            }
            "Target.targetDestroyed" => {
                let target = params["targetId"].as_str().unwrap_or_default();
                self.gone(target).await
            }
            _ => Ok(()),
        };
        if let Err(error) = done {
            tracing::debug!(%error, "could not follow the windows of a page");
        }
    }

    /// Asks what a tab is called once it loaded: the browser only says where it went.
    pub(super) async fn retitle(&self, session: &str) -> Result<(), BrowserError> {
        let target = {
            let state = self.state();
            let tab = state.tabs.iter().find(|tab| tab.session == session);
            tab.map(|tab| tab.target.clone())
        };
        let Some(target) = target else {
            return Ok(());
        };
        let which = json!({"targetId": target});
        let asked = self.cdp.call(None, "Target.getTargetInfo", which).await?;
        self.located(&target, &asked["targetInfo"]);
        Ok(())
    }

    /// Takes where a tab is and what it is called.
    fn located(&self, target: &str, info: &Value) {
        let url = info["url"].as_str().unwrap_or_default();
        let changed = {
            let mut state = self.state();
            let tab = state.tabs.iter_mut().find(|tab| tab.target == target);
            tab.is_some_and(|tab| {
                self.running.rule.at(&tab.target, site_of(url).as_deref());
                let title = text_of(&info["title"]);
                let changed = tab.url != url || tab.title != title;
                (tab.url, tab.title) = (url.to_owned(), title);
                changed
            })
        };
        if changed {
            self.changed.send_replace(());
        }
    }

    /// What is selected in the page, for the person who drives it. Nothing from a field of
    /// password, of code or of a card.
    pub(crate) async fn selection(&self) -> Result<String, BrowserError> {
        let (_, secrets) = self.dom().await?;
        let focused = self.node_of(FOCUSED.to_owned()).await?;
        if focused.is_some_and(|node| secrets.contains(&node)) {
            return Ok(String::new());
        }
        let script = format!(
            "(()=>{{const a={FOCUSED};if(a?.type==='password')return '';\
             if(typeof a?.selectionStart==='number')\
             return a.value.slice(a.selectionStart,a.selectionEnd);\
             return String((a?.ownerDocument??document).getSelection())}})()"
        );
        let chosen = self.evaluate(script).await?;
        let chosen = chosen["value"].as_str().unwrap_or_default();
        let chosen: String = chosen.chars().take(MOST_SELECTED).collect();
        Ok(self.known().scrub(&chosen).into_owned())
    }
}
