//! Signing in with a password that is kept, and what a site asks after it: the code of an
//! authenticator app or one that comes by e-mail. What only the person can do is asked of them.
//! The bot is told nothing of what is written.

use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard, OnceLock, PoisonError},
    time::Duration,
};

use anarchy_browser::{Fill, Survey, Unfilled, Want};
use anarchy_store::{PersonId, SitePasswordId};
use tokio::time::{Instant, sleep};

use super::{
    authenticator::{self, Key},
    mailed, short_site,
    tools::{SiteDesk, failed},
};
use crate::{
    log,
    mail::InboxEnd,
    notices::{CallWords, call_words},
    now,
    vault::Secret,
};

/// How long after the password was written a code is still for it.
const JUST_AFTER: i64 = 10 * 60 * 1000;
/// The page is looked at this often, this many times, for what was written to leave it.
const LOOK_EVERY: Duration = Duration::from_millis(500);
const LOOKS: usize = 10;
/// How often the inboxes are read while a code is waited for.
const MAIL_EVERY: Duration = Duration::from_secs(3);
/// A code of an application is tried now and once more in its next step.
const TRIES: usize = 2;
/// How many steps of the clock ahead one may be waited for.
const AHEAD: u64 = 2;

const SENT: &str = "Filled in and sent. The page now:";
const SENT_WITH_CODE: &str = "Filled in and sent, with the code of entry. The page now:";
const PRESS: &str = "Filled in. Press the button of the page to send it. The page now:";
const AGAIN: &str = "The password was written there a moment ago and is not written again. If it \
    was not sent, press the button of the page. The page now:";
const GO_BACK: &str = "A code is written only right after the password. Go back to where the \
    password is typed and call site_sign_in there.";
const CALLED: &str = "The person was already asked to sign in on this site and has not come yet. \
    Do not try another way: finish what you can without it.";
const NEEDS_PERSON: &str = "Only the person can go on from here.";
const NOT_ALLOWED: &str = "You may no longer use a password of this site.";

/// What is said of a sign-in, and the page as it is after; or why it was not done.
type Said = Result<(&'static str, String), String>;

/// That the person is to be called to sign in themselves.
#[derive(Debug)]
pub(crate) struct PersonCall {
    pub(crate) password: SitePasswordId,
    /// What they are told to do, and why.
    pub(crate) task: String,
}

/// Why only the person can go on.
#[derive(Debug, Clone, Copy)]
enum Stuck {
    Refused,
    Code,
    CodeRefused,
    TwoCodes,
    NoCode,
}

impl Stuck {
    fn said(self, words: &CallWords) -> &'static str {
        match self {
            Self::Refused => words.refused,
            Self::Code => words.code,
            Self::CodeRefused => words.code_refused,
            Self::TwoCodes => words.two_codes,
            Self::NoCode => words.no_code,
        }
    }
}

/// Which password is on its way into a page.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Which {
    /// One the person saved here.
    Kept(SitePasswordId),
    /// One of a password vault, which is kept nowhere here.
    Outside(String),
}

/// Where each password was written lately, by which a code is told to be of that sign-in.
#[derive(Debug, Default)]
pub(crate) struct Entries(Mutex<HashMap<Which, Entry>>);

#[derive(Debug, Clone)]
struct Entry {
    /// The window and the profile of the browser.
    names: (String, String),
    at: i64,
    /// Nothing told whether it was taken, so it is not written again by itself.
    unsure: bool,
    /// Where the inboxes ended before the password was sent.
    inboxes: Vec<InboxEnd>,
    /// A code that came by e-mail was written already.
    mailed: bool,
}

impl Entries {
    fn lock(&self) -> MutexGuard<'_, HashMap<Which, Entry>> {
        // Nothing done under this lock can panic.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn of(&self, id: &Which, names: &(String, String)) -> Option<Entry> {
        let entry = self.lock().get(id).cloned()?;
        (entry.names == *names && now() - entry.at < JUST_AFTER).then_some(entry)
    }

    fn keep(&self, id: Which, entry: Entry) {
        let since = now() - JUST_AFTER;
        let mut entries = self.lock();
        entries.retain(|_, one| one.at > since);
        entries.insert(id, entry);
    }

    /// What was written of it says nothing anymore: the person saved it, or it was refused.
    pub(super) fn forget(&self, id: &SitePasswordId) {
        self.drop(&Which::Kept(id.clone()));
    }

    fn drop(&self, id: &Which) {
        self.lock().remove(id);
    }
}

/// One password of a site on its way into the page.
struct Way<'a> {
    desk: &'a SiteDesk,
    person: PersonId,
    site: &'a str,
    id: Which,
    names: (String, String),
    key: Option<Key>,
    by_mail: bool,
    called: &'a OnceLock<PersonCall>,
}

impl SiteDesk {
    /// Signs in on the page with what the person keeps for its site.
    pub(super) async fn sign_in(
        &self,
        person: PersonId,
        site: &str,
        called: &OnceLock<PersonCall>,
    ) -> Said {
        let found = self
            .inner
            .password_for(person.clone(), site.to_owned(), self.agent.clone())
            .await
            .map_err(|error| failed("could not open a password", &error))?;
        let Some((id, user, password)) = found else {
            return self.sign_in_from_vault(person, site, called).await;
        };
        let store = &self.inner.store;
        // By a leave the person gave: the password is of this bot.
        store.leaves_used(vec![format!(
            "site:{}:{}",
            id.as_str(),
            self.agent.as_str()
        )]);
        let waits = store.site_call_waits(id.clone(), now()).await;
        if waits.map_err(|error| failed("could not look for a call", &error.into()))? {
            return Err(CALLED.to_owned());
        }
        let second = store.second_step(person.clone(), id.clone()).await;
        let second = second.map_err(|error| failed("could not read a password", &error.into()))?;
        let key = self.inner.code_key(&id, second.key.as_ref());
        let way = Way {
            desk: self,
            person,
            site,
            names: self.names().await?,
            key: key.map_err(|error| failed("could not open a key", &error))?,
            by_mail: second.by_mail,
            id: Which::Kept(id),
            called,
        };
        self.enter(way, second.refused, &user, &password).await
    }

    /// Signs in with the login of a password vault that names the site.
    async fn sign_in_from_vault(
        &self,
        person: PersonId,
        site: &str,
        called: &OnceLock<PersonCall>,
    ) -> Said {
        let found = self.inner.outside_login(&person, &self.agent, site).await;
        let login = found.map_err(|error| failed("could not read the vaults", &error))?;
        let login = login.ok_or(NOT_ALLOWED)?;
        let key = login.code.as_ref();
        let way = Way {
            desk: self,
            person,
            site,
            names: self.names().await?,
            key: key.and_then(|key| authenticator::read(key.expose())),
            by_mail: false,
            id: Which::Outside(login.which.clone()),
            called,
        };
        let refused = self.inner.vaults.is_refused(&login.which);
        self.enter(way, refused, &login.user, &login.password).await
    }

    /// Writes what the page asks for of a sign-in.
    async fn enter(&self, way: Way<'_>, refused: bool, user: &str, password: &Secret) -> Said {
        let site = way.site;
        let seen = self.survey(site, Want::SignIn).await?;
        if seen.password {
            if refused {
                return way.call(Stuck::Refused).await;
            }
            way.password(&seen, user, password).await
        } else if seen.code > 0 {
            way.code_alone(seen.code).await
        } else {
            // A way in that asks for the name first.
            let fill = Fill::SignIn {
                user,
                password: password.expose(),
                code: None,
            };
            let filled = self.fill(site, fill).await?;
            let said = if filled.sent { SENT } else { PRESS };
            Ok((said, filled.page))
        }
    }
}

impl Way<'_> {
    async fn password(&self, seen: &Survey, user: &str, password: &Secret) -> Said {
        let entries = &self.desk.inner.entries;
        let before = entries.of(&self.id, &self.names);
        if before.is_some_and(|entry| entry.unsure) {
            return Ok((AGAIN, self.reading().await?));
        }
        // A way in that asks for the code together with the password.
        let code = match (seen.code, &self.key) {
            (0, _) => None,
            (_, Some(key)) => match self.next_code(key).await? {
                Some(code) => Some(code),
                None => return self.call(Stuck::CodeRefused).await,
            },
            (_, None) => return self.call(Stuck::Code).await,
        };
        let inboxes = if self.by_mail {
            let ends = self.desk.inner.inbox_ends(self.person.clone()).await;
            ends.map_err(|error| failed("could not read the e-mail accounts", &error))?
        } else {
            Vec::new()
        };
        let fill = Fill::SignIn {
            user,
            password: password.expose(),
            code: code.as_ref().map(Secret::expose),
        };
        let filled = self.desk.fill(self.site, fill).await?;
        if let Which::Kept(id) = &self.id {
            self.desk.used(id.clone()).await;
        }
        let mut entry = Entry {
            names: self.names.clone(),
            at: now(),
            unsure: true,
            inboxes,
            mailed: false,
        };
        // Kept before the page is looked at again, which may be cut short.
        entries.keep(self.id.clone(), entry.clone());
        if !filled.sent {
            return Ok((PRESS, filled.page));
        }
        let boxes = match self.watch(|seen| !seen.password).await {
            Some(seen) if seen.password => {
                if !seen.wrong {
                    return Ok((SENT, self.reading().await?));
                }
                match &self.id {
                    Which::Kept(id) => {
                        let refused = self.desk.inner.store.refuse_site_password(id.clone());
                        refused
                            .await
                            .map_err(|error| failed("could not keep a refusal", &error.into()))?;
                    }
                    Which::Outside(which) => self.desk.inner.vaults.refuse(which),
                }
                entries.drop(&self.id);
                return self.call(Stuck::Refused).await;
            }
            seen => seen.map_or(0, |seen| seen.code),
        };
        entry.unsure = false;
        entries.keep(self.id.clone(), entry.clone());
        if boxes > 0 {
            return self.code(entry, boxes).await;
        }
        let said = if code.is_some() { SENT_WITH_CODE } else { SENT };
        Ok((said, self.reading().await?))
    }

    /// A page that asks only for the code.
    async fn code_alone(&self, boxes: usize) -> Said {
        match self.desk.inner.entries.of(&self.id, &self.names) {
            Some(entry) => self.code(entry, boxes).await,
            None if self.key.is_some() || self.by_mail => Err(GO_BACK.to_owned()),
            None => self.call(Stuck::Code).await,
        }
    }

    /// Writes the code the page asks for after the password of `entry`.
    async fn code(&self, entry: Entry, boxes: usize) -> Said {
        match &self.key {
            Some(key) => self.code_of_the_application(key, entry).await,
            None if self.by_mail && !entry.inboxes.is_empty() => {
                self.code_by_mail(entry, boxes).await
            }
            None => self.call(Stuck::Code).await,
        }
    }

    async fn code_of_the_application(&self, key: &Key, entry: Entry) -> Said {
        for _ in 0..TRIES {
            let Some(code) = self.next_code(key).await? else {
                break;
            };
            if let Some(said) = self.send_code(&code, &entry).await? {
                return Ok(said);
            }
        }
        self.call(Stuck::CodeRefused).await
    }

    async fn code_by_mail(&self, mut entry: Entry, boxes: usize) -> Said {
        if entry.mailed {
            return self.call(Stuck::CodeRefused).await;
        }
        let until = Instant::now() + self.desk.inner.code_wait;
        loop {
            let codes = self.codes_arrived(&entry.inboxes, boxes).await;
            match codes.as_slice() {
                [] if Instant::now() < until => sleep(MAIL_EVERY).await,
                [] => return self.call(Stuck::NoCode).await,
                [code] => {
                    // Kept first: one code of one e-mail is written once.
                    entry.mailed = true;
                    let entries = &self.desk.inner.entries;
                    entries.keep(self.id.clone(), entry.clone());
                    let code = Secret::new(code.clone());
                    return match self.send_code(&code, &entry).await? {
                        Some(said) => Ok(said),
                        None => self.call(Stuck::CodeRefused).await,
                    };
                }
                _ => return self.call(Stuck::TwoCodes).await,
            }
        }
    }

    /// Writes a code and sends it. `None` when the page still asks for one.
    async fn send_code(
        &self,
        code: &Secret,
        entry: &Entry,
    ) -> Result<Option<(&'static str, String)>, String> {
        let fill = Fill::Code {
            code: code.expose(),
        };
        let filled = self.desk.fill(self.site, fill).await?;
        if !filled.sent {
            return Ok(Some((PRESS, filled.page)));
        }
        let seen = self.watch(|seen| seen.code == 0).await;
        if seen.is_some_and(|seen| seen.code > 0) {
            return Ok(None);
        }
        let entry = Entry {
            unsure: false,
            ..entry.clone()
        };
        self.desk.inner.entries.keep(self.id.clone(), entry);
        Ok(Some((SENT_WITH_CODE, self.reading().await?)))
    }

    /// The codes the messages of the site that arrived since the password was sent hold.
    async fn codes_arrived(&self, inboxes: &[InboxEnd], boxes: usize) -> Vec<String> {
        let mut found = Vec::new();
        for end in inboxes {
            let of = |from: &str| mailed::is_from(from, self.site);
            match self.desk.inner.arrived_after(end, of).await {
                Ok(arrived) => {
                    for one in arrived {
                        for code in mailed::codes(&one.subject, &one.text) {
                            // Split into boxes, it has as many digits as there are boxes.
                            if (boxes < 2 || code.len() == boxes) && !found.contains(&code) {
                                found.push(code);
                            }
                        }
                    }
                }
                Err(error) => log("could not read an e-mail account", &error),
            }
        }
        found
    }

    /// The code of the first step of the clock whose code was not written yet, once it holds.
    async fn next_code(&self, key: &Key) -> Result<Option<Secret>, String> {
        let first = key.step_at(now());
        for step in first..=first + AHEAD {
            if self.claim(step).await? {
                let wait = u64::try_from(key.begins(step) - now()).unwrap_or_default();
                sleep(Duration::from_millis(wait)).await;
                return Ok(Some(key.code(step)));
            }
        }
        Ok(None)
    }

    /// Whether the code of a step of the clock was not written yet, which it then is.
    async fn claim(&self, step: u64) -> Result<bool, String> {
        let inner = &self.desk.inner;
        match &self.id {
            Which::Kept(id) => {
                let number = i64::try_from(step).unwrap_or(i64::MAX);
                let claimed = inner.store.claim_code_step(id.clone(), number).await;
                claimed.map_err(|error| failed("could not keep a code as written", &error.into()))
            }
            Which::Outside(which) => Ok(inner.vaults.claim(which, step)),
        }
    }

    /// The page once `done` holds of it, or as it was last seen when the time is up. `None` when
    /// it is of another site by then.
    async fn watch(&self, done: impl Fn(&Survey) -> bool) -> Option<Survey> {
        let browsers = &self.desk.inner.browsers;
        let (conversation, profile) = &self.names;
        let mut last = None;
        for _ in 0..LOOKS {
            let seen = browsers.survey(conversation, profile, self.site, Want::SignIn);
            match seen.await {
                Ok(seen) if done(&seen) => return Some(seen),
                Ok(seen) => last = Some(seen),
                Err(Unfilled::OtherSite) => return None,
                // The page is changing.
                Err(_) => {}
            }
            sleep(LOOK_EVERY).await;
        }
        last
    }

    async fn reading(&self) -> Result<String, String> {
        let (conversation, profile) = &self.names;
        let reading = self.desk.inner.browsers.reading(conversation, profile);
        reading
            .await
            .map_err(|error| format!("The page could not be read: {error}."))
    }

    /// Has the person called, in their language, and stops.
    async fn call(&self, why: Stuck) -> Said {
        let language = self.desk.inner.language_of(self.person.clone()).await;
        let language = language.map_err(|error| failed("could not read the language", &error))?;
        let words = call_words(language);
        let site = short_site(self.site);
        let task = format!("{} {site}: {}", words.enter, why.said(words));
        match &self.id {
            // One use calls once: a second would find it set.
            Which::Kept(id) => {
                let _ = self.called.set(PersonCall {
                    password: id.clone(),
                    task,
                });
                Err(NEEDS_PERSON.to_owned())
            }
            Which::Outside(_) => Err(format!(
                "{NEEDS_PERSON} Hand the browser over to them, and tell them: {task}"
            )),
        }
    }
}
