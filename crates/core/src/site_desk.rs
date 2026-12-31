//! A bot at the site of a person: how it is set up, what a visitor of the window may do and what
//! reaches the person. The visitor is taken for the most dangerous one there is.

use std::{
    collections::HashSet,
    sync::{Mutex, PoisonError},
    time::Duration,
};

use anarchy_store::{
    Agent, AgentId, Desk, ItemId, MessageId, PersonId, SiteLine, Speaker, StoreError, Visiting,
};
use tokio::{
    sync::{Semaphore, SemaphorePermit},
    time::timeout,
};

use crate::{
    Core, CoreError, Event, Inner,
    notices::Happened,
    now,
    prompt::one_line,
    stranger::{UNKNOWN_COST, may_face_strangers},
};

/// What a visitor may write at once.
pub const LONGEST_SAID: usize = 1_000;
/// Answers a desk gives in a day, whatever they cost.
const MOST_A_DAY: u32 = 300;
/// Answers being written for strangers at the same moment: they must not take the server from who
/// lives on it.
const AT_ONCE: usize = 2;
/// How long a stranger waits for one of those places: the line must not grow without end.
const LONGEST_IN_LINE: Duration = Duration::from_secs(30);
/// Lines of the talk the bot reads back.
const READ_BACK: usize = 12;
/// How much of the chosen document is read to a visitor.
const LONGEST_DOCUMENT: usize = 20_000;
/// A talk is kept this long after its last line.
pub(crate) const VISIT_KEPT_MS: i64 = 30 * DAY_MS;
const DAY_MS: i64 = 24 * 60 * 60 * 1000;
const LEAST_DAILY: f64 = 0.05;
const MOST_DAILY: f64 = 100.0;
const LONGEST_HOST: usize = 253;

/// What the desks share while they answer.
#[derive(Debug)]
pub(crate) struct Desks {
    /// Visits whose answer is being written: one at a time each.
    busy: Mutex<HashSet<String>>,
    places: Semaphore,
}

impl Default for Desks {
    fn default() -> Self {
        Self {
            busy: Mutex::default(),
            places: Semaphore::new(AT_ONCE),
        }
    }
}

impl Desks {
    /// One of the few places of an answer to a stranger, held while it is written. `None` when
    /// none came free in time.
    pub(crate) async fn place(&self) -> Option<SemaphorePermit<'_>> {
        let waited = timeout(LONGEST_IN_LINE, self.places.acquire());
        waited.await.ok()?.ok()
    }
}

/// Holds a visit while its answer is written.
struct Held<'a> {
    desks: &'a Desks,
    visit: &'a str,
}

impl<'a> Held<'a> {
    fn take(desks: &'a Desks, visit: &'a str) -> Option<Self> {
        let busy = desks.busy.lock();
        let free = busy
            .unwrap_or_else(PoisonError::into_inner)
            .insert(visit.to_owned());
        // Made only when it is free: one made for nothing would free the other's as it goes.
        free.then(|| Self { desks, visit })
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        let mut busy = self
            .desks
            .busy
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        busy.remove(self.visit);
    }
}

/// What the person sets of a desk.
#[derive(Debug, Clone)]
pub struct DeskPlan {
    pub live: bool,
    /// The site as typed: only its host is kept.
    pub site: String,
    pub document: Option<ItemId>,
    pub daily_usd: f64,
}

/// What a window shows of its desk.
#[derive(Debug, Clone)]
pub struct Window {
    pub desk: Desk,
    pub name: String,
    pub shape: &'static str,
    pub color: &'static str,
}

/// What came of what a visitor wrote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heard {
    Answered,
    /// Nothing is said of money, or of who is behind the window.
    Resting,
    /// The answer to what they wrote before is still being written.
    Busy,
}

/// The host of what was typed as the site: the one place the window may be shown. Nothing that
/// could be read as more than a host gets through, as it goes into a policy of the browser.
fn site_host(typed: &str) -> Option<String> {
    let typed = typed.trim();
    let rest = typed
        .strip_prefix("https://")
        .or_else(|| typed.strip_prefix("http://"))
        .unwrap_or(typed);
    let host = rest.split(['/', '?', '#']).next()?.to_ascii_lowercase();
    let (name, port) = match host.split_once(':') {
        Some((name, port)) => (name, Some(port)),
        None => (host.as_str(), None),
    };
    let label = |part: &str| {
        !part.is_empty()
            && !part.starts_with('-')
            && !part.ends_with('-')
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    };
    let named = name.contains('.') || name == "localhost";
    let port = port.is_none_or(|port| port.parse::<u16>().is_ok());
    (host.len() <= LONGEST_HOST && named && port && name.split('.').all(label)).then_some(host)
}

impl Core {
    /// The desk of a bot, when it has one, and whether its engine lets it face strangers.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn desk(&self, agent: AgentId) -> Result<(Option<Desk>, bool), CoreError> {
        let bot = self.inner.store.agent(agent.clone()).await?;
        let able = may_face_strangers(bot.profile.engine);
        Ok((self.inner.store.desk(agent).await?, able))
    }

    /// Makes or changes the desk of a bot, which `person` answers for from now on.
    ///
    /// # Errors
    ///
    /// Fails when something of it cannot be used, or the bot cannot face strangers.
    pub async fn put_desk(
        &self,
        person: PersonId,
        agent: AgentId,
        plan: DeskPlan,
    ) -> Result<(), CoreError> {
        let inner = &self.inner;
        let bot = inner.store.agent(agent.clone()).await?;
        if plan.live && !may_face_strangers(bot.profile.engine) {
            return Err(CoreError::Invalid("this bot cannot answer strangers"));
        }
        let site =
            site_host(&plan.site).ok_or(CoreError::Invalid("write the site, as loja.com"))?;
        if !(LEAST_DAILY..=MOST_DAILY).contains(&plan.daily_usd) {
            return Err(CoreError::Invalid("say how much it may spend in a day"));
        }
        if let Some(document) = &plan.document {
            let sight = Some(person.clone());
            let text = inner.store.document_text(sight, document.clone()).await?;
            if text.trim().is_empty() {
                return Err(CoreError::Invalid("this file has no text to read"));
            }
        }
        let desk = Desk {
            agent,
            person,
            live: plan.live,
            site,
            document: plan.document.map(|document| document.to_string()),
            daily_usd: plan.daily_usd,
            // Used only when the desk is new: one that is there keeps its own.
            token: MessageId::random().to_string(),
        };
        inner.store.put_desk(desk).await?;
        inner.tell(Event::Workspace);
        Ok(())
    }

    /// The visitors of a desk, the latest first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn visitors(&self, agent: AgentId) -> Result<Vec<Visiting>, CoreError> {
        Ok(self.inner.store.visitors_of(agent).await?)
    }

    /// The talk of a visitor of a desk.
    ///
    /// # Errors
    ///
    /// Fails when there is no such visit.
    pub async fn visit_talk(
        &self,
        agent: AgentId,
        visit: String,
    ) -> Result<Vec<SiteLine>, CoreError> {
        let talk = self.inner.store.talk_at_desk(agent, visit).await?;
        talk.ok_or(StoreError::NotFound("visit").into())
    }

    /// The person answers a visitor, in the talk of that visitor.
    ///
    /// # Errors
    ///
    /// Fails when there is no such visit, or nothing was written.
    pub async fn answer_visitor(
        &self,
        agent: AgentId,
        visit: String,
        text: &str,
    ) -> Result<(), CoreError> {
        let text = said(text)?;
        self.visit_talk(agent.clone(), visit.clone()).await?;
        let store = &self.inner.store;
        store
            .say_at_desk(agent, visit, Speaker::Person, text, now())
            .await?;
        Ok(())
    }

    /// The window a token names, while its desk is on.
    ///
    /// # Errors
    ///
    /// Fails when there is none.
    pub async fn window(&self, token: &str) -> Result<Window, CoreError> {
        let (desk, bot) = self.inner.desk_of(token).await?;
        Ok(Window {
            desk,
            name: bot.profile.name,
            shape: bot.profile.shape.as_str(),
            color: bot.profile.color.as_str(),
        })
    }

    /// What was said in the talk of a visitor, empty for one that wrote nothing yet.
    ///
    /// # Errors
    ///
    /// Fails when the window is not there.
    pub async fn window_talk(&self, token: &str, visit: &str) -> Result<Vec<SiteLine>, CoreError> {
        let (desk, _) = self.inner.desk_of(token).await?;
        let talk = self.inner.store.talk_at_desk(desk.agent, visit.to_owned());
        Ok(talk.await?.unwrap_or_default())
    }

    /// Takes what a visitor wrote and answers it.
    ///
    /// # Errors
    ///
    /// Fails when the window is not there, what was written cannot be taken, or no answer came.
    pub async fn visitor_says(
        &self,
        token: &str,
        visit: &str,
        text: &str,
    ) -> Result<Heard, CoreError> {
        let inner = &self.inner;
        let (desk, bot) = inner.desk_of(token).await?;
        let text = said(text)?;
        let Some(_held) = Held::take(&inner.desks, visit) else {
            return Ok(Heard::Busy);
        };
        let Some(_place) = inner.desks.place().await else {
            return Ok(Heard::Resting);
        };
        let day = now() / DAY_MS;
        let (spent, asked) = inner.store.desk_spent(desk.agent.clone(), day).await?;
        let resting = bot.retired
            || inner.pause.on()
            || bot.paused_until.is_some_and(|until| until > now())
            // Its program may have been changed since the window was turned on.
            || !may_face_strangers(bot.profile.engine);
        if spent >= desk.daily_usd || asked >= MOST_A_DAY || resting {
            return Ok(Heard::Resting);
        }
        let say = |who, text| {
            let store = &inner.store;
            store.say_at_desk(desk.agent.clone(), visit.to_owned(), who, text, now())
        };
        say(Speaker::Visitor, text).await?;
        let talk = self.window_talk(token, visit).await?;
        let document = match &desk.document {
            Some(document) => {
                let sight = Some(desk.person.clone());
                let id: ItemId = document.parse().map_err(|_| CoreError::Unanswered)?;
                let text = inner.store.document_text(sight, id).await?;
                Some(text.chars().take(LONGEST_DOCUMENT).collect::<String>())
            }
            None => None,
        };
        let place = format!("the site {}", desk.site);
        let talk = written(&talk);
        let answered = inner
            .answer_stranger(&bot, &place, document.as_deref(), &talk)
            .await;
        if matches!(answered, Err(CoreError::OverLimit)) {
            return Ok(Heard::Resting);
        }
        // Every run counts, answered or not: what a visitor writes must not make it free.
        let cost = answered.as_ref().map_or(UNKNOWN_COST, |(_, cost)| *cost);
        inner
            .store
            .count_desk(desk.agent.clone(), day, cost)
            .await?;
        let answer = answered?.0.ok_or(CoreError::Unanswered)?;
        say(Speaker::Bot, answer).await?;
        Ok(Heard::Answered)
    }

    /// A visitor asks for a person, who is told once until they answer.
    ///
    /// # Errors
    ///
    /// Fails when the window is not there, or nothing was written yet.
    pub async fn visitor_wants_person(&self, token: &str, visit: &str) -> Result<(), CoreError> {
        let inner = &self.inner;
        let (desk, bot) = inner.desk_of(token).await?;
        let store = &inner.store;
        // Nobody is called to a talk in which nothing was written.
        let talk = store.talk_at_desk(desk.agent.clone(), visit.to_owned());
        if talk.await?.is_none() {
            return Err(StoreError::NotFound("visit").into());
        }
        if store
            .want_person(desk.agent.clone(), visit.to_owned())
            .await?
        {
            inner.notices.happened(Happened::VisitorWaits {
                agent_id: desk.agent,
                name: bot.profile.name,
                person: desk.person,
            });
        }
        Ok(())
    }
}

impl Inner {
    /// The desk of a token and its bot, both still there.
    async fn desk_of(&self, token: &str) -> Result<(Desk, Agent), CoreError> {
        let desk = self.store.desk_at(token.to_owned()).await?;
        let desk = desk.ok_or(StoreError::NotFound("window"))?;
        let bot = self.store.agent(desk.agent.clone()).await?;
        Ok((desk, bot))
    }
}

fn said(text: &str) -> Result<String, CoreError> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > LONGEST_SAID {
        return Err(CoreError::Invalid("write a shorter message"));
    }
    Ok(text.to_owned())
}

/// The end of a talk as the bot reads it, each line its own, so that no line passes for another.
fn written(talk: &[SiteLine]) -> String {
    let from = talk.len().saturating_sub(READ_BACK);
    let lines: Vec<String> = talk[from..]
        .iter()
        .map(|line| {
            let who = match line.who {
                Speaker::Visitor => "visitor",
                Speaker::Bot => "you",
                Speaker::Person => "a person of the place",
            };
            format!("{who}: {}", one_line(&line.text))
        })
        .collect();
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writing twice before the answer comes must neither stop the server nor free the first.
    #[test]
    fn a_visit_has_one_answer_written_at_a_time() {
        let desks = Desks::default();
        let first = Held::take(&desks, "a");
        assert!(first.is_some());
        assert!(Held::take(&desks, "a").is_none());
        assert!(Held::take(&desks, "a").is_none());
        drop(first);
        assert!(Held::take(&desks, "a").is_some());
    }

    /// The host goes into a policy of the browser: nothing may smuggle a second source in.
    #[test]
    fn only_a_host_is_taken_as_the_site() {
        for (typed, host) in [
            ("loja.exemplo.com", "loja.exemplo.com"),
            (" https://Loja.Exemplo.com/entrega?x=1 ", "loja.exemplo.com"),
            ("http://localhost:8080/a", "localhost:8080"),
        ] {
            assert_eq!(site_host(typed).as_deref(), Some(host), "{typed}");
        }
        for typed in [
            "",
            "loja",
            "*.exemplo.com",
            "loja.exemplo.com; script-src *",
            "loja.exemplo.com https://evil.example",
            "'unsafe-inline'",
            "javascript:alert(1)",
            "user@exemplo.com",
            "-a.com",
            "a..com",
            "a.com:notaport",
        ] {
            assert_eq!(site_host(typed), None, "{typed}");
        }
    }
}
