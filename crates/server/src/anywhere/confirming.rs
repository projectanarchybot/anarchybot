//! Asking whether the person is really there, of who is away from the computer: the page goes to
//! the site, which asks for the password of the account, and brings back a confirmation signed
//! for this home, for that page and for that one thing.

use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use anarchy_line::{Confirmation, is_this_computer};
use anarchy_store::BrowserId;
use anyhow::{Context, Result, bail};
use serde::Deserialize;

use super::Anywhere;
use crate::https;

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
    /// is a port of this computer, or the name of this home. `None` while the bridge is not
    /// reached, when the site is not known to be anywhere.
    ///
    /// # Errors
    ///
    /// Fails on a computer of no account, or when `back` is neither.
    pub(crate) fn ask_person(
        &self,
        browser: &BrowserId,
        action: Sensitive,
        back: &str,
    ) -> Result<Option<String>> {
        let linked = self.account().context("this computer is of no account")?;
        let ours = https::authority(&linked.name, linked.port);
        if back != ours && !is_this_computer(back) {
            bail!("{back} is not this computer");
        }
        let Some(site) = self.site_now() else {
            return Ok(None);
        };
        // Its secret is not kept: the site sends the confirmation to this very home, and the home
        // takes it from this very page.
        let asked = self.site_page("confirm", back)?;
        let now = Instant::now();
        let mut questions = self.questions.all();
        questions.retain(|_, one| now < one.until);
        let question = Question {
            action,
            challenge: asked.challenge,
            until: now + WAITS,
        };
        questions.insert(browser.clone(), question);
        Ok(Some(format!("{site}{}", asked.page)))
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
