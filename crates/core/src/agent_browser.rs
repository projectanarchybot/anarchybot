//! The browser of the agents, as the team gives it to them and to the person.

use std::{
    collections::{HashMap, HashSet},
    mem::take,
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use anarchy_browser::{Browsers, IDLE, LocalPorts, Request, Setup, Use, Viewer};
use anarchy_engine::{Deed, LastPress, Needs, ToolReply};
use anarchy_store::{AgentId, Answer, ConversationId, Paired, PersonId, StepKind, TurnId};

use crate::{Core, CoreError, Inner, log, prompt};

/// What the browser of the agents is run with.
#[derive(Debug, Clone)]
pub struct Browsing {
    /// The Chromium of the machine. Without one, no agent gets a browser.
    pub program: Option<PathBuf>,
    /// Holds the profile of each agent.
    pub profiles: PathBuf,
    /// Off only inside a container.
    pub sandbox: bool,
    /// How long one left alone is kept.
    pub idle: Duration,
    /// The names the server is reached by, which no page reaches.
    pub closed_hosts: Vec<String>,
    /// The ports of the server, which are no app of a project.
    pub own_ports: Vec<u16>,
    /// The `find` that lists what listens.
    pub find: PathBuf,
}

impl Browsing {
    /// With no browser.
    pub(crate) fn none(data: &std::path::Path) -> Self {
        Self {
            program: None,
            profiles: data.join("browser"),
            sandbox: true,
            idle: IDLE,
            closed_hosts: Vec::new(),
            own_ports: Vec::new(),
            find: PathBuf::from("find"),
        }
    }

    pub(crate) fn start(self) -> std::io::Result<Arc<Browsers>> {
        let find = Arc::new(self.find.clone());
        let own: Arc<HashSet<u16>> = Arc::new(self.own_ports.into_iter().collect());
        let ports: LocalPorts = Arc::new(move |folder| {
            let (find, own) = (Arc::clone(&find), Arc::clone(&own));
            Box::pin(async move {
                let mut ports = anarchy_tools::listening(&find, folder.as_ref()).await;
                ports.retain(|port| !own.contains(port));
                ports
            })
        });
        Ok(Browsers::new(Setup {
            program: self.program,
            profiles: std::path::absolute(self.profiles)?,
            sandbox: self.sandbox,
            find: self.find,
            closed: self.closed_hosts,
            ports,
            idle: self.idle,
        }))
    }
}

/// The name under which the browser keeps the profile of a bot for one person: who made the bot
/// has the bare one, and whoever else its own, so that what one signs in to no other sees. Without
/// a person, as in an answer that mixes what several said, it is one with nobody's sign-ins.
fn profile_name(agent: &AgentId, made: bool, person: Option<&PersonId>) -> String {
    match person {
        Some(_) if made => agent.to_string(),
        Some(person) => format!("{agent}@{person}"),
        None => format!("{agent}@"),
    }
}

/// The bot of a profile name.
#[must_use]
pub fn bot_of_profile(name: &str) -> &str {
    name.split_once('@').map_or(name, |(agent, _)| agent)
}

/// Whose browser a turn uses, and from where.
#[derive(Debug, Clone)]
pub(crate) struct BrowserOf {
    pub(crate) inner: Arc<Inner>,
    /// Absent in a process started ahead, which uses nothing before its turn.
    pub(crate) turn: Option<TurnId>,
    pub(crate) conversation: ConversationId,
    pub(crate) agent: AgentId,
    pub(crate) folder: PathBuf,
}

impl BrowserOf {
    /// A use of it, for whom the turn answers right now.
    pub(crate) async fn using(&self, request: Request) -> Result<Use, CoreError> {
        let person = match self.turn {
            Some(turn) => self.inner.store.turn_asker(turn).await?,
            None => None,
        };
        let agent = self
            .inner
            .browser_profile(&self.agent, person.as_ref())
            .await?;
        Ok(Use {
            conversation: self.conversation.to_string(),
            agent,
            folder: self.folder.clone(),
            request,
            sites: None,
        })
    }
}

impl Inner {
    /// The name under which the browser keeps the profile of a bot for one person.
    pub(crate) async fn browser_profile(
        &self,
        agent: &AgentId,
        person: Option<&PersonId>,
    ) -> Result<String, CoreError> {
        let made = match person {
            Some(person) => self.store.maker_of(agent.clone()).await? == *person,
            None => false,
        };
        Ok(profile_name(agent, made, person))
    }

    /// Erases every profile of the bots and people `of` picks.
    pub(crate) async fn forget_browsers(
        &self,
        of: impl Fn(&Paired) -> bool,
    ) -> Result<(), CoreError> {
        for pair in self.store.bots_by_person().await? {
            if !of(&pair) {
                continue;
            }
            let name = profile_name(&pair.agent_id, pair.made, Some(&pair.person));
            if let Err(error) = self.browsers.forget(&name).await {
                log("could not erase the browser of a bot", &error);
            }
        }
        Ok(())
    }

    /// Closes what runs for who may no longer have the bot work. What they signed in to is kept.
    pub(crate) async fn close_browsers(&self, pairs: &[Paired]) {
        for pair in pairs.iter().filter(|pair| pair.kept_from) {
            let name = profile_name(&pair.agent_id, pair.made, Some(&pair.person));
            self.browsers.close(&name).await;
        }
    }
}

/// One use of the browser, ready to be done.
pub(crate) struct Browse {
    pub(crate) of: BrowserOf,
    pub(crate) request: Request,
    /// The only sites it may be at. Absent: any.
    pub(crate) sites: Option<Vec<String>>,
    /// What it was judged to take, and where.
    pub(crate) needs: Needs,
    pub(crate) at: String,
    /// What the page held when the person was asked about a last button.
    pub(crate) stamp: Option<String>,
    pub(crate) readings: Arc<Readings>,
}

/// What each page read in a turn last said, so that reading it again tells only what changed.
/// Only of the turn: what it was told then is still before the agent.
#[derive(Debug, Default)]
pub(crate) struct Readings(Mutex<HashMap<String, String>>);

/// Bytes under which a page is told whole again, which costs less than saying what changed.
const WORTH_COMPARING: usize = 1_000;

impl Readings {
    /// What is told of a page as it is now.
    fn told(&self, page: String) -> String {
        if page.len() < WORTH_COMPARING {
            return page;
        }
        // It begins with its address.
        let address = page.lines().next().unwrap_or_default().to_owned();
        // Nothing done under this lock can panic.
        let mut pages = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match pages.insert(address, page.clone()) {
            Some(before) => changes(&before, &page).unwrap_or(page),
            None => page,
        }
    }
}

/// The lines that came and went, when they are few. `None` when the page is better told whole.
fn changes(before: &str, now: &str) -> Option<String> {
    let mut had: HashMap<&str, u32> = HashMap::new();
    for line in before.lines() {
        *had.entry(line).or_default() += 1;
    }
    let mut new = Vec::new();
    for line in now.lines() {
        match had.get_mut(line).filter(|left| **left > 0) {
            Some(left) => *left -= 1,
            None => new.push(line),
        }
    }
    let mut gone = Vec::new();
    for line in before.lines() {
        if let Some(left) = had.get_mut(line).filter(|left| **left > 0) {
            *left -= 1;
            gone.push(line);
        }
    }
    if (new.len() + gone.len()) * 2 >= now.lines().count() {
        return None;
    }
    // Its address and title, which say which page this is.
    let mut told: Vec<String> = now.lines().take(2).map(str::to_owned).collect();
    if new.is_empty() && gone.is_empty() {
        told.push("Nothing changed since you last read it.".to_owned());
    } else {
        told.push("As you last read it, but for these lines:".to_owned());
        told.extend(gone.iter().map(|line| format!("- {line}")));
        told.extend(new.iter().map(|line| format!("+ {line}")));
    }
    Some(told.join("\n"))
}

impl Browse {
    pub(crate) async fn run(self) -> ToolReply {
        let mut using = match self.of.using(self.request).await {
            Ok(using) => using,
            Err(error) => {
                log("could not say whose browser a turn uses", &error);
                return ToolReply::failed("The browser could not be used.");
            }
        };
        using.sites = self.sites;
        let stamp = self.stamp.as_deref();
        let mut done = self
            .of
            .inner
            .browsers
            .act(using, self.needs, &self.at, stamp)
            .await;
        if let Some(page) = done.page {
            done.text.push('\n');
            done.text
                .push_str(&prompt::marked(&self.readings.told(page)));
        }
        ToolReply {
            text: done.text,
            ok: done.ok,
            picture: done.picture,
        }
    }
}

/// The most rows the person is asked about.
const MOST_ROWS: usize = 12;
const LONGEST_ROW: usize = 200;

/// Puts what the bot said of a last button into what is asked about it, and gives its question.
/// The rows the bot wrote stand for those of the page, and the total the page shows stands for
/// the one the bot wrote.
pub(crate) fn told(input: &serde_json::Value, last: &mut LastPress) -> Option<String> {
    let said = |name: &str| input.get(name).cloned().unwrap_or_default();
    let rows: Vec<(String, String)> = serde_json::from_value(said("details")).unwrap_or_default();
    let mut rows: Vec<_> = rows
        .into_iter()
        .filter(|(label, value)| !label.trim().is_empty() && !value.trim().is_empty())
        .collect();
    if rows.is_empty() {
        rows = take(&mut last.rows);
    }
    rows.truncate(MOST_ROWS);
    if let Some(total) = &last.total {
        let named = |label: &str| label.to_lowercase().contains("total");
        match rows.iter_mut().find(|(label, _)| named(label)) {
            Some((_, value)) => value.clone_from(total),
            None => rows.push(("Total".to_owned(), total.clone())),
        }
    }
    let cut = |text: String| text.chars().take(LONGEST_ROW).collect::<String>();
    last.rows = rows
        .into_iter()
        .map(|(label, value)| (cut(label), cut(value)))
        .collect();
    serde_json::from_value::<String>(said("question"))
        .ok()
        .map(cut)
        .filter(|question| !question.trim().is_empty())
}

/// A use of a tool of the browser whose input makes no sense.
pub(crate) fn misused(why: &str) -> ToolReply {
    ToolReply::failed(format!("The tool was not understood: {why}."))
}

/// What the step of a use of the browser is shown as.
pub(crate) fn step_kind(deed: Deed, needs: Needs) -> StepKind {
    match needs {
        Needs::Person => return StepKind::Handover,
        Needs::Confirm => return StepKind::Confirm,
        _ => {}
    }
    match deed {
        Deed::Open | Deed::Back => StepKind::Web,
        Deed::Look | Deed::Wait | Deed::Scroll | Deed::Picture => StepKind::Read,
        Deed::Click | Deed::Choose | Deed::Key | Deed::Download => StepKind::Press,
        Deed::Type => StepKind::Fill,
        Deed::HandOver => StepKind::Handover,
    }
}

/// Whether this is a tool of the browser, and what it was asked.
pub(crate) fn parse(tool: &str, input: &serde_json::Value) -> Option<Result<Request, String>> {
    Request::parse(tool, input)
}

impl Core {
    /// Whether this machine has a browser to give to agents.
    #[must_use]
    pub fn has_browser(&self) -> bool {
        self.inner.browsers.available()
    }

    /// The browser of a conversation, for the person to look at, and to take over when `acts`.
    ///
    /// # Errors
    ///
    /// Fails when there is no such conversation.
    pub async fn watch_browser(
        &self,
        conversation_id: ConversationId,
        acts: bool,
    ) -> Result<Viewer, CoreError> {
        let browsers = &self.inner.browsers;
        let viewer = browsers.watch(&conversation_id.to_string(), acts);
        self.inner.store.conversation(conversation_id).await?;
        Ok(viewer)
    }

    /// Whether a browser shown under this profile has what `person` signed in to.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn browses_as(&self, profile: &str, person: &PersonId) -> Result<bool, CoreError> {
        let Ok(agent) = bot_of_profile(profile).parse::<AgentId>() else {
            return Ok(false);
        };
        Ok(self.inner.browser_profile(&agent, Some(person)).await? == profile)
    }

    /// The person gives the browser back, which answers whoever waited for them to do something
    /// in it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read or written.
    pub async fn give_browser_back(
        &self,
        conversation_id: &ConversationId,
        viewer: &Viewer,
        by: Option<PersonId>,
    ) -> Result<(), CoreError> {
        viewer.give_back();
        for asked in self.inner.store.waiting_requests().await? {
            if asked.conversation_id == *conversation_id
                && asked.approval.kind == StepKind::Handover
            {
                self.inner
                    .answer_request(asked.approval.id, Answer::Once, by.clone())
                    .await?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;

    #[test]
    fn the_total_asked_about_is_the_one_the_page_shows() {
        let input = serde_json::json!({
            "question": "Book the room?",
            "details": [["Dates", "12 to 16"], ["Total", "R$ 10,00"], ["", "empty"]],
        });
        let mut last = LastPress {
            total: Some("R$ 1.480,00".to_owned()),
            ..LastPress::default()
        };

        assert_eq!(told(&input, &mut last).as_deref(), Some("Book the room?"));
        let row = |name: &str, value: &str| (name.to_owned(), value.to_owned());
        assert_eq!(
            last.rows,
            [row("Dates", "12 to 16"), row("Total", "R$ 1.480,00")]
        );
    }

    #[test]
    fn a_page_read_again_tells_only_what_changed() -> Result<()> {
        let readings = Readings::default();
        let rows: String = (0..100).map(|row| format!("row number {row}\n")).collect();
        let page = format!("Address: http://a\nTitle: Bills\n{rows}");

        assert_eq!(readings.told(page.clone()), page);
        let same = readings.told(page.clone());
        let paid = readings.told(page.replace("row number 7\n", "row number 7, paid\n"));

        assert!(
            same.ends_with("Nothing changed since you last read it."),
            "{same}"
        );
        let (_, lines) = paid.split_once("these lines:\n").context("told whole")?;
        assert_eq!(lines, "- row number 7\n+ row number 7, paid");
        let other = page.replace("row number", "line");
        assert_eq!(readings.told(other.clone()), other);
        Ok(())
    }
}
