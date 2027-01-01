//! Where the tools act: a page of the bot's browser, or the tab the person gave. What a use takes
//! is judged the same on both, from the same tree.

use std::{collections::HashSet, sync::Arc};

use anarchy_engine::LastPress;
use serde_json::Value;

use crate::{
    BrowserError,
    act::FOCUSED,
    dom::{Dom, Element},
    given::{self, Tab},
    hush::Known,
    last,
    page::Page,
    proof::Looking,
    read, unseen, video,
};

#[derive(Clone, Copy)]
pub(crate) enum Surface<'a> {
    Own(&'a Page),
    Given(&'a Arc<Tab>),
}

/// Where one is, and when asked what is shown there.
pub(crate) struct Reading {
    pub(crate) url: String,
    pub(crate) title: String,
    /// What the dialogs said.
    pub(crate) said: Vec<String>,
    pub(crate) outline: Option<String>,
    /// Whether what is shown has a video.
    pub(crate) video: bool,
    /// Whether what is shown asks the person to prove they are human.
    pub(crate) proof: bool,
}

impl Surface<'_> {
    pub(crate) async fn dom(self) -> Result<(Dom, HashSet<i64>), BrowserError> {
        match self {
            Self::Own(page) => page.dom().await,
            Self::Given(tab) => {
                let now = tab.snapshot().await?;
                Ok((now.dom, now.secrets))
            }
        }
    }

    /// The tree with what a picture is checked against: the accessible trees, which are asked of
    /// the bot's browser only when something was written for the person.
    pub(crate) async fn with_trees(self) -> Result<(Dom, HashSet<i64>, Vec<Value>), BrowserError> {
        match self {
            Self::Own(page) => {
                let (dom, secrets) = page.dom().await?;
                let trees = match page.known().is_empty() {
                    true => Vec::new(),
                    false => page.trees().await?,
                };
                Ok((dom, secrets, trees))
            }
            Self::Given(tab) => {
                let now = tab.snapshot().await?;
                let trees = vec![given::accessible(&now)];
                Ok((now.dom, now.secrets, trees))
            }
        }
    }

    pub(crate) fn known(self) -> Known {
        match self {
            Self::Own(page) => page.known(),
            Self::Given(tab) => tab.known(),
        }
    }

    /// The node that has the focus, as of the last tree read.
    pub(crate) async fn focused(self) -> Result<Option<i64>, BrowserError> {
        match self {
            Self::Own(page) => page.node_of(FOCUSED.to_owned()).await,
            Self::Given(tab) => Ok(tab.focused()),
        }
    }

    pub(crate) async fn last(self, button: Element<'_>) -> Result<LastPress, BrowserError> {
        match self {
            Self::Own(page) => last::read(page, button).await,
            Self::Given(tab) => last::of_tab(tab, button).await,
        }
    }

    pub(crate) async fn reading(self, shows: bool) -> Result<Reading, BrowserError> {
        match self {
            Self::Own(page) => {
                let place = page.place().await?;
                let said = page.take_said();
                let (outline, video, proof) = match shows {
                    true => {
                        let looking = async { Looking::new(page).look(false).await };
                        let (shown, look) = tokio::join!(page.shown(), looking);
                        let (outline, video) = shown?;
                        let proof = look.is_some_and(|look| look.asked);
                        (Some(outline), video, proof)
                    }
                    false => (None, false, false),
                };
                Ok(Reading {
                    url: place.url,
                    title: place.title,
                    said,
                    outline,
                    video,
                    proof,
                })
            }
            Self::Given(tab) => {
                let now = tab.snapshot().await?;
                let known = tab.known();
                let outline = shows.then(|| {
                    let trees = [given::accessible(&now)];
                    let unseen = unseen::unseen(&given::laid_out(&now));
                    read::outline(&trees, &now.secrets, &unseen, &known)
                });
                Ok(Reading {
                    title: now.title,
                    url: now.url,
                    said: Vec::new(),
                    video: shows && video::has_video(&now.dom),
                    proof: false,
                    outline,
                })
            }
        }
    }

    /// Whether a text is on the page. Where something was written for the person, it is looked
    /// for after that is taken out: otherwise waiting for a guess would tell whether it is right.
    pub(crate) async fn shows(self, text: &str) -> Result<bool, BrowserError> {
        let known = self.known();
        match self {
            Self::Own(page) if known.is_empty() => {
                let shows = format!("document.body?.innerText.includes({})", Value::from(text));
                Ok(page.evaluate(shows).await?["value"] == true)
            }
            Self::Own(page) => {
                let shown = page.evaluate("document.body?.innerText".to_owned()).await?;
                let shown = shown["value"].as_str();
                Ok(shown.is_some_and(|shown| known.scrub(shown).contains(text)))
            }
            Self::Given(_) => {
                let outline = self.reading(true).await?.outline;
                Ok(outline.is_some_and(|outline| outline.contains(text)))
            }
        }
    }
}
