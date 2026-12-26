//! A proof of being human the person was called to do. It is noticed once it is over, and never
//! touched: nothing here presses, writes or reads a picture.

use std::{future::pending, sync::Arc, time::Duration};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::time::sleep;

use crate::{act::Area, page::Page, pool::Browsers};

/// How often the page is looked at while the person has it and leaves it alone.
const EVERY: Duration = Duration::from_secs(1);
/// How many of the first looks, once the person takes it, bring the proof into view: the page is
/// still being laid out in the size of their screen.
const BRINGS: u8 = 2;
/// How many looks in a row must say it is over: a page between two states says nothing.
const SURE: u32 = 2;
const LOOK: &str = include_str!("proof.js");

/// Where the box of a proof stands on the page, in the pixels of the page.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ProofBox {
    #[serde(flatten)]
    pub area: Area,
    /// In a frame of the service that asks for it, whose own box is smaller than the frame.
    pub framed: bool,
}

/// What a page shows of a proof at one moment.
#[derive(Debug, Clone, Default, Deserialize)]
pub(crate) struct Look {
    url: String,
    /// Whether it finished loading.
    done: bool,
    /// Whether something of a proof is on it.
    pub(crate) asked: bool,
    at: Option<ProofBox>,
    /// The places where a widget leaves what was proven, and those of them that hold it.
    answers: u32,
    answered: u32,
}

/// What was seen since the person was called, against which each look is judged.
struct Proof {
    first: Look,
    /// Whether anything of a proof was ever seen.
    asked: bool,
}

impl Proof {
    fn new(first: Look) -> Self {
        let asked = first.asked;
        Self { first, asked }
    }

    /// Whether what was proven waits to be sent, or the page went on and asks for no proof. When
    /// in doubt it is not over: the person still has the button that gives the browser back.
    fn over(&mut self, now: &Look) -> bool {
        self.asked |= now.asked;
        let filled =
            now.answers > 0 && now.answered == now.answers && now.answered > self.first.answered;
        let left = !now.asked && (self.asked || now.url != self.first.url);
        now.done && now.url.starts_with("http") && (filled || left)
    }
}

/// Looks at one tab of a page, in a world of our own that is made once for each document.
pub(crate) struct Looking<'a> {
    page: &'a Page,
    tab: Option<String>,
    world: Option<Value>,
}

impl<'a> Looking<'a> {
    pub(crate) fn new(page: &'a Page) -> Self {
        Self {
            page,
            tab: None,
            world: None,
        }
    }

    /// `None` when it cannot be told, such as while another tab is shown. With `bring`, a proof out
    /// of what shows of the page is scrolled to.
    pub(crate) async fn look(&mut self, bring: bool) -> Option<Look> {
        let session = self.page.session().ok()?;
        if *self.tab.get_or_insert_with(|| session.clone()) != session {
            return None;
        }
        // A world goes with its document: once more with a new one.
        for _ in 0..2 {
            let world = match &self.world {
                Some(world) => world.clone(),
                None => self.page.world("anarchy").await.ok()?,
            };
            let expression = format!("({LOOK})({bring})");
            let asked =
                json!({"expression": expression, "contextId": world, "returnByValue": true});
            match self.page.call("Runtime.evaluate", asked).await {
                Ok(mut answered) => {
                    self.world = Some(world);
                    return serde_json::from_value(answered["result"]["value"].take()).ok();
                }
                Err(_) => self.world = None,
            }
        }
        None
    }
}

impl Browsers {
    /// Waits for the person to pass the proof the page of this conversation asks of them, while
    /// they have the browser; then gives it back and says who they were. Waits for ever while
    /// nothing is noticed. Until it ends, the bot changes nothing on that page.
    pub async fn passed_proof(&self, conversation: &str) -> Option<String> {
        let window = self.window(conversation);
        let Some(shown) = window.shown() else {
            return pending().await;
        };
        let _asked = window.ask_proof(Arc::clone(&shown.page));
        let mut looking = Looking::new(&shown.page);
        let mut proof = looking.look(false).await.map(Proof::new);
        let mut held = window.held.subscribe();
        loop {
            // Nothing is read while the person does not have it.
            if held.wait_for(|held| *held).await.is_err() {
                return pending().await;
            }
            // Said at once, so that who has it is taken to the box.
            let mut brings = BRINGS;
            if let Some(now) = looking.look(true).await {
                brings -= 1;
                window.found_proof(now.at);
            }
            let mut sure = 0;
            while window.is_held() {
                sleep(EVERY).await;
                if shown.page.is_loading() || !shown.page.is_open() {
                    sure = 0;
                    continue;
                }
                let Some(now) = looking.look(brings > 0).await else {
                    sure = 0;
                    continue;
                };
                brings = brings.saturating_sub(1);
                window.found_proof(now.at);
                if !window.is_quiet() {
                    sure = 0;
                    continue;
                }
                match &mut proof {
                    Some(proof) => sure = if proof.over(&now) { sure + 1 } else { 0 },
                    None => proof = Some(Proof::new(now)),
                }
                // Looked at again: they may have touched it while the page was read.
                if sure >= SURE && window.is_held() && window.is_quiet() {
                    return window.hand_back();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(url: &str, asked: bool, answers: u32, answered: u32) -> Look {
        Look {
            url: url.to_owned(),
            done: true,
            asked,
            at: None,
            answers,
            answered,
        }
    }

    #[test]
    fn it_is_over_only_when_the_page_shows_so() {
        let at = "https://a.example/check";
        let start = || Proof::new(look(at, true, 1, 0));

        assert!(!start().over(&look(at, true, 1, 0)), "as it was");
        assert!(start().over(&look(at, true, 1, 1)), "the box is marked");
        assert!(!start().over(&look(at, true, 2, 1)), "one of two");
        assert!(start().over(&look(at, false, 0, 0)), "no longer asked");
        assert!(
            !start().over(&look("https://a.example/two", true, 1, 0)),
            "asked again on another page"
        );
        assert!(
            !start().over(&look("chrome-error://x", false, 0, 0)),
            "a page that failed"
        );
        let loading = Look {
            done: false,
            ..look(at, false, 0, 0)
        };
        assert!(!start().over(&loading), "still loading");

        let mut unknown = Proof::new(look(at, false, 0, 0));
        assert!(!unknown.over(&look(at, false, 0, 0)), "nothing recognized");
        assert!(unknown.over(&look("https://a.example/in", false, 0, 0)));
    }
}
