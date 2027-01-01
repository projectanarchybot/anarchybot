//! The browser of the agents, as the team gives it to them and to the person.

use std::{
    collections::{HashMap, HashSet},
    mem::take,
    path::PathBuf,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use anarchy_browser::{
    Browsers, HomeWay, IDLE, LocalPorts, Own, Paid, Profile, Proxy, Request, Room, Setup, Through,
    Use, Viewer,
};
use anarchy_engine::{Deed, LastPress, Needs, ToolReply};
use anarchy_store::{
    AgentId, Answer, BrowserProfile, ConversationId, Language, MessageId, Paired, PersonId,
    ProfileId, StepKind, TurnId,
};

use crate::{
    BrowserState, Core, CoreError, Event, Inner, log, pay_alone::Alone, prompt, vault::Secret,
};

const LONGEST_PROFILE_NAME: usize = 60;
const LONGEST_PROXY_WORD: usize = 500;

/// What the browser of the agents is run with.
#[derive(Debug, Clone)]
pub struct Browsing {
    /// The Chromium of the machine. Without one, and without where to get one, no agent gets a
    /// browser.
    pub program: Option<PathBuf>,
    /// Where the latest release of the browser this program downloads is asked, when the machine
    /// has none. Absent where nothing is ever downloaded.
    pub releases: Option<String>,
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
            releases: None,
            profiles: data.join("browser"),
            sandbox: true,
            idle: IDLE,
            closed_hosts: Vec::new(),
            own_ports: Vec::new(),
            find: PathBuf::from("find"),
        }
    }

    pub(crate) fn start(self, own: Option<Arc<dyn Own>>) -> std::io::Result<Arc<Browsers>> {
        let find = Arc::new(self.find.clone());
        let own_ports: Arc<HashSet<u16>> = Arc::new(self.own_ports.into_iter().collect());
        let ports: LocalPorts = Arc::new(move |folder| {
            let (find, own_ports) = (Arc::clone(&find), Arc::clone(&own_ports));
            Box::pin(async move {
                let mut ports = anarchy_tools::listening(&find, folder.as_ref()).await;
                ports.retain(|port| !own_ports.contains(port));
                ports
            })
        });
        Ok(Browsers::new(Setup {
            program: self.program,
            own,
            profiles: std::path::absolute(self.profiles)?,
            sandbox: self.sandbox,
            find: self.find,
            closed: self.closed_hosts,
            ports,
            trusted: Vec::new(),
            idle: self.idle,
            // The one place the memory of the machine is read for this.
            room: Room::of(anarchy_platform::machine::memory_left),
        }))
    }
}

/// The name under which the browser keeps what one person signed in to: who made it (a bot, or a
/// shared profile) has the bare one, and whoever else its own, so that what one signs in to no
/// other sees. Without a person, as in an answer that mixes what several said, it is one with
/// nobody's sign-ins.
fn profile_name(kept: &str, made: bool, person: Option<&PersonId>) -> String {
    match person {
        Some(_) if made => kept.to_owned(),
        Some(person) => format!("{kept}@{person}"),
        None => format!("{kept}@"),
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
    /// Something was done in it in this turn.
    pub(crate) used: Arc<AtomicBool>,
}

impl BrowserOf {
    /// A use of it, for whom the turn answers right now.
    pub(crate) async fn using(&self, request: Request) -> Result<Use, CoreError> {
        let person = match self.turn {
            Some(turn) => self.inner.store.turn_asker(turn).await?,
            None => None,
        };
        let (agent, profile) = self.inner.browsing_as(&self.agent, person.as_ref()).await?;
        Ok(Use {
            conversation: self.conversation.to_string(),
            agent,
            bot: self.agent.to_string(),
            person: person.map(|person| person.to_string()),
            folder: self.folder.clone(),
            request,
            sites: None,
            profile,
            paid: None,
        })
    }
}

/// How wide the picture kept under an answer is: twice what it is drawn at.
const ENDING_WIDTH: f64 = 480.0;

impl Core {
    /// The picture of how the page ended under an answer, for the person whose browser it was.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn page_picture(
        &self,
        conversation_id: ConversationId,
        message_id: MessageId,
        person: PersonId,
    ) -> Result<Option<String>, CoreError> {
        let store = &self.inner.store;
        Ok(store
            .page_picture(conversation_id, message_id, person)
            .await?)
    }
}

impl Inner {
    /// Keeps under an answer a small picture of how the page ended, when the turn used the
    /// browser. It is of whoever's browser that was.
    pub(crate) async fn keep_ending(&self, of: &BrowserOf, turn: TurnId, answer_id: &MessageId) {
        if !of.used.load(Ordering::Acquire) || self.unkept.has(&of.conversation) {
            return;
        }
        let kept = async {
            let person = self.store.turn_asker(turn).await?;
            let (name, _) = self.browsing_as(&of.agent, person.as_ref()).await?;
            let window = of.conversation.to_string();
            let Some(jpeg) = self.browsers.ending(&window, &name, ENDING_WIDTH).await else {
                return Ok(None);
            };
            let person = person.unwrap_or_else(PersonId::owner);
            let kept = self
                .store
                .keep_page_picture(answer_id.clone(), person, jpeg)
                .await?;
            Ok::<_, CoreError>(kept)
        };
        match kept.await {
            Ok(Some((conversation_id, card))) => self.tell(Event::Carded {
                conversation_id,
                message_id: answer_id.clone(),
                card: Box::new(card),
            }),
            Ok(None) => {}
            Err(error) => log("could not keep how a page ended", &error),
        }
    }

    /// Closes what was left alone, and with little memory left in the machine what is at rest.
    pub(crate) async fn tidy_browsers(&self) {
        self.browsers.tidy().await;
        match self.store.waiting_requests().await {
            Ok(waiting) => {
                let asking = waiting
                    .into_iter()
                    .map(|one| one.conversation_id.to_string())
                    .collect();
                self.browsers.make_room(&asking).await;
            }
            // Without knowing what waits for the person, nothing is closed for room.
            Err(error) => log("could not read what waits for the person", &error),
        }
        self.keep_signed().await;
    }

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
        Ok(profile_name(&agent.to_string(), made, person))
    }

    /// Erases what the browser keeps of the bots, people and profiles that were removed. Also run
    /// as the program starts, for what a stop left half done.
    pub(crate) async fn sweep_browsers(&self) -> Result<(), CoreError> {
        let kept = match self.browsers.kept().await {
            Ok(kept) => kept,
            Err(error) => {
                log("could not see what the browser keeps", &error);
                return Ok(());
            }
        };
        for name in self.store.gone_browsers(kept).await? {
            // One that cannot go is tried again at the next removal and start.
            match self.browsers.forget(&name).await {
                Ok(()) => self.store.forget_browser_logins(name).await?,
                Err(error) => log("could not erase the browser of who was removed", &error),
            }
        }
        Ok(())
    }

    /// Closes what runs for who may no longer have the bot work. What they signed in to is kept.
    pub(crate) async fn close_browsers(&self, pairs: &[Paired]) {
        for pair in pairs.iter().filter(|pair| pair.kept_from) {
            match self.browsing_as(&pair.agent_id, Some(&pair.person)).await {
                Ok((name, profile)) => {
                    let folder = profile.shared.as_deref().unwrap_or(&name);
                    self.browsers.close(folder).await;
                }
                Err(error) => log("could not close the browser of a bot", &error),
            }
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
    /// Set when the press pays with no yes of the person, counted already.
    pub(crate) alone: Option<Alone>,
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
                if let Some(alone) = self.alone {
                    self.of.inner.not_paid(alone).await;
                }
                return ToolReply::failed("The browser could not be used.");
            }
        };
        using.sites = self.sites;
        let video = matches!(using.request, Request::Video { .. });
        if let Request::Video { language, .. } = &mut using.request {
            let person = using.person.as_deref().and_then(|one| one.parse().ok());
            let person = person.unwrap_or_else(PersonId::owner);
            *language = match self.of.inner.language_of(person).await {
                Ok(Language::En) => "en".to_owned(),
                Ok(Language::Es) => "es".to_owned(),
                _ => "pt".to_owned(),
            };
        }
        let paying = self.alone.map(|alone| {
            let pressed = Arc::new(AtomicBool::new(false));
            using.paid = Some(Paid {
                bill: alone.bill.clone(),
                pressed: Arc::clone(&pressed),
            });
            (alone, pressed)
        });
        let (conversation, profile) = (using.conversation.clone(), using.agent.clone());
        let stamp = self.stamp.as_deref();
        let mut done = self
            .of
            .inner
            .browsers
            .act(using, self.needs, &self.at, stamp)
            .await;
        if done.ok {
            self.of
                .inner
                .calls
                .browsed(&self.of.conversation, &self.of.agent);
        }
        if let Some(sound) = done.sound.take() {
            self.of.inner.write_video(&sound, &mut done).await;
        }
        if let Some(page) = done.page {
            // Words of a video are not a page read again, which is told by what changed.
            let page = match video {
                true => page,
                false => self.readings.told(page),
            };
            done.text.push('\n');
            done.text.push_str(&prompt::marked(&page));
        }
        if let Some((alone, pressed)) = paying {
            let inner = &self.of.inner;
            // Only what was certainly never pressed stops counting.
            if !pressed.load(Ordering::Acquire) {
                inner.not_paid(alone).await;
            } else if let Some(told) = inner
                .went(&self.of.conversation, &conversation, &profile, alone)
                .await
            {
                done.text = format!("{told}\n{}", done.text);
            }
        }
        if done.ok {
            self.of.used.store(true, Ordering::Release);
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
    if deed == Deed::Locate {
        return StepKind::Location;
    }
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
        Deed::Locate => StepKind::Location,
    }
}

/// Whether this is a tool of the browser, and what it was asked.
pub(crate) fn parse(tool: &str, input: &serde_json::Value) -> Option<Result<Request, String>> {
    Request::parse(tool, input)
}

impl Core {
    /// What connects the browsers by another computer of the account.
    pub fn go_by_homes(&self, through: Through) {
        self.inner.browsers.set_through(through);
    }

    /// Whether this machine has a browser to give to agents, here or to come.
    #[must_use]
    pub fn has_browser(&self) -> bool {
        self.inner.browsers.available()
    }

    /// How the browser this program downloads stands. None where the machine has one of its own,
    /// or nothing is ever downloaded.
    #[must_use]
    pub fn own_browser(&self) -> Option<BrowserState> {
        let own = self.inner.own_browser.as_ref()?;
        Some(own.status()).filter(|state| *state != BrowserState::Here)
    }

    /// Gets it now, putting first what the system lacks. The person asked.
    pub fn get_browser(&self) {
        if let Some(own) = self.inner.own_browser.clone() {
            self.inner.spawn(async move { own.get_now().await });
        }
    }

    /// The browser of a conversation, for the person to look at and to take over.
    ///
    /// # Errors
    ///
    /// Fails when there is no such conversation.
    pub async fn watch_browser(
        &self,
        conversation_id: ConversationId,
        person: &PersonId,
    ) -> Result<Viewer, CoreError> {
        let browsers = &self.inner.browsers;
        let viewer = browsers.watch(&conversation_id.to_string(), true, &person.to_string());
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

    /// Fetches everything at a site, advertising included, or no longer.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn keep_browser_whole(&self, site: String, whole: bool) -> Result<(), CoreError> {
        self.inner
            .store
            .keep_browser_whole(site.clone(), whole)
            .await?;
        self.inner.browsers.keep_whole(&site, whole);
        Ok(())
    }

    /// The profiles of the browser a person sees.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn browser_profiles(
        &self,
        person: PersonId,
    ) -> Result<Vec<BrowserProfile>, CoreError> {
        Ok(self.inner.store.browser_profiles(person).await?)
    }

    /// Creates or changes a profile. Without a password, keeps the one it has.
    ///
    /// # Errors
    ///
    /// Fails when a name or the other address cannot be used, or it cannot be saved.
    pub async fn put_browser_profile(
        &self,
        person: PersonId,
        mut profile: BrowserProfile,
        password: Option<Secret>,
    ) -> Result<(), CoreError> {
        profile.name = profile.name.trim().to_owned();
        let word = |text: &str, longest| {
            text.chars().count() <= longest && !text.contains(char::is_control)
        };
        if !word(&profile.name, LONGEST_PROFILE_NAME)
            || (profile.name.is_empty() && !profile.id.is_first())
        {
            return Err(CoreError::Invalid("this name cannot be kept"));
        }
        let kept = |text: Option<String>| text.map(|one| one.trim().to_owned());
        profile.proxy = kept(profile.proxy).filter(|one| !one.is_empty());
        profile.proxy_user =
            kept(profile.proxy_user).filter(|one| !one.is_empty() && profile.proxy.is_some());
        // Of the owner alone: it is their house whose internet this goes out by. It takes the
        // place of an address.
        profile.home = profile.home.filter(|_| person == PersonId::owner());
        if let Some(home) = &profile.home {
            if !word(&home.name, LONGEST_PROFILE_NAME) || !word(&home.key, LONGEST_PROXY_WORD) {
                return Err(CoreError::Invalid("this cannot be kept"));
            }
            (profile.proxy, profile.proxy_user) = (None, None);
        }
        let password = password.filter(|_| profile.proxy_user.is_some());
        let words = [
            profile.proxy_user.as_deref(),
            password.as_ref().map(Secret::expose),
        ];
        if !words
            .into_iter()
            .flatten()
            .all(|one| word(one, LONGEST_PROXY_WORD))
        {
            return Err(CoreError::Invalid("this cannot be kept"));
        }
        if let Some(address) = &profile.proxy {
            let proxy = Proxy {
                address: address.clone(),
                user: None,
                password: None,
                local: person == PersonId::owner(),
            };
            if !proxy.is_reachable().await {
                return Err(CoreError::Invalid("this address cannot be used"));
            }
        }
        let sealed = match password {
            Some(password) => {
                let vault = self.inner.accounts.vault()?;
                Some(vault.seal(&proxy_id(&profile.id), &password)?)
            }
            None => None,
        };
        let store = &self.inner.store;
        Ok(store.put_browser_profile(person, profile, sealed).await?)
    }

    /// Removes a profile, with what it was signed in to. Its bots go back to the first.
    ///
    /// # Errors
    ///
    /// Fails when there is no such profile.
    pub async fn remove_browser_profile(
        &self,
        person: PersonId,
        id: ProfileId,
    ) -> Result<(), CoreError> {
        self.inner.store.remove_browser_profile(person, id).await?;
        self.inner.sweep_browsers().await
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

/// The folder of a profile besides the first.
fn folder_of(id: &ProfileId) -> String {
    format!("p-{id}")
}

/// What the password of the other address of a profile is sealed for.
fn proxy_id(id: &ProfileId) -> String {
    format!("browser:{id}")
}

impl Inner {
    /// The browser a bot uses when it answers this person: the name it goes by and how it is kept.
    /// A shared profile too is kept apart for each person, and one private to another is not
    /// used. Without its password, the other address lets nothing out.
    pub(crate) async fn browsing_as(
        &self,
        agent: &AgentId,
        person: Option<&PersonId>,
    ) -> Result<(String, Profile), CoreError> {
        let name = self.browser_profile(agent, person).await?;
        let (kept, sealed) = self
            .store
            .browser_profile_of(agent.clone(), person.cloned())
            .await?;
        let password = match &sealed {
            Some(sealed) => {
                let opened = self.accounts.vault()?.unseal(&proxy_id(&kept.id), sealed)?;
                Some(opened.expose().to_owned())
            }
            None => None,
        };
        let proxy = kept.proxy.map(|address| Proxy {
            address,
            user: kept.proxy_user,
            password,
            local: kept.proxy_local,
        });
        let made = person == Some(&kept.owner);
        let shared =
            (!kept.id.is_first()).then(|| profile_name(&folder_of(&kept.id), made, person));
        // Only a browser that may be lent one is started so that it can be.
        let certificate = match person {
            Some(person) => {
                let asked = self
                    .store
                    .certificate_secret(person.clone(), agent.clone(), None);
                asked.await?.is_some()
            }
            None => false,
        };
        let profile = Profile {
            shared,
            only: kept.private.then(|| kept.owner.to_string()),
            proxy,
            home: kept.home.map(|home| HomeWay {
                key: home.key,
                name: home.name,
                or_here: home.or_here,
            }),
            certificate,
        };
        Ok((name, profile))
    }

    /// Gives the browsers what the person chose for them.
    pub(crate) async fn load_browser(&self) -> Result<(), CoreError> {
        self.sweep_browsers().await?;
        for site in self.store.browser_whole().await? {
            self.browsers.keep_whole(&site, true);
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
