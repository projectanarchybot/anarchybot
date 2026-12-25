//! Asking whether the person is really there, of who is away from the computer: the page goes to
//! the site, which asks for the password of the account, and brings back a confirmation signed
//! for this home, for that page and for that one thing.

use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use anarchy_line::{Confirmation, SiteAsk, challenge, is_this_computer};
use anarchy_store::BrowserId;
use anyhow::{Context, Result, bail};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Deserialize;

use super::Anywhere;

/// How long the page has to come back.
const WAITS: Duration = Duration::from_secs(15 * 60);

/// What asks whether the person is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Sensitive {
    SetTerminal,
    SetPrivate,
    SetNetwork,
    LeaveAccount,
    SetAutostart,
    SetAwake,
    Export,
    SetAccountSure,
}

struct Question {
    action: Sensitive,
    challenge: String,
    until: Instant,
}

/// What was asked and not yet answered, one of each browser.
#[derive(Default)]
pub(super) struct Questions(Mutex<HashMap<BrowserId, Question>>);

impl Questions {
    fn all(&self) -> MutexGuard<'_, HashMap<BrowserId, Question>> {
        // Nothing done under this lock can panic halfway.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn clear(&self) {
        self.all().clear();
    }
}

impl Anywhere {
    /// Where the page at `back` goes for the person to say they are there to do `action`. `back`
    /// is a port of this computer, or the name of this home.
    ///
    /// # Errors
    ///
    /// Fails on a computer of no account, or when `back` is neither.
    pub(crate) fn ask_person(
        &self,
        browser: &BrowserId,
        action: Sensitive,
        back: &str,
    ) -> Result<String> {
        let linked = self.account().context("this computer is of no account")?;
        let ours = match linked.port {
            443 => linked.name,
            port => format!("{}:{port}", linked.name),
        };
        if back != ours && !is_this_computer(back) {
            bail!("{back} is not this computer");
        }
        // Only its challenge matters: the site sends the confirmation to this very home, and the
        // home takes it from this very page.
        let secret = URL_SAFE_NO_PAD.encode(crate::access::random::<32>()?);
        let asked = SiteAsk {
            mark: self.mark()?,
            challenge: challenge(&secret).context("a secret with no challenge")?,
            back: back.to_owned(),
        };
        let url = format!("{}confirm#{}", self.asked_of()?, asked.fragment());
        let now = Instant::now();
        let mut questions = self.questions.all();
        questions.retain(|_, one| now < one.until);
        let question = Question {
            action,
            challenge: asked.challenge,
            until: now + WAITS,
        };
        questions.insert(browser.clone(), question);
        Ok(url)
    }

    /// Whether `written` says the person is there to do `action`, asked by this page. Once.
    pub(crate) fn confirmed(&self, browser: &BrowserId, action: Sensitive, written: &str) -> bool {
        let Some(read) = self.confirmation(written) else {
            return false;
        };
        let now = Instant::now();
        let mut questions = self.questions.all();
        let asked = questions
            .get(browser)
            .is_some_and(|one| one.action == action && one.challenge == read.of && now < one.until);
        if asked {
            questions.remove(browser);
        }
        asked
    }

    fn confirmation(&self, written: &str) -> Option<Confirmation> {
        let (key, home, now) = self.signed_for()?;
        Confirmation::read(written, &key, &home, now)
    }
}
