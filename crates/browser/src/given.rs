//! A tab the person gave to a bot, in their own browser: one more place the same tools act in,
//! judged by the same rules. An extension holds the tab, does what is asked of it and tells what
//! it shows; nothing it says is taken for more than what the page holds.

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::{
    sync::{mpsc, oneshot, watch},
    time::timeout,
};

use crate::{
    BrowserError,
    act::site_of,
    dom::{Dom, Element},
    forbidden::forbidden,
    hush::{Hush, Known},
    pool::{Browsers, key_of},
    read::MARKED,
    unseen::STYLES,
    use_of::Use,
};

/// What the extension has to answer in: a page may take long to load.
const ANSWERS_WITHIN: Duration = Duration::from_secs(30);
/// The most of a page that is read.
const MOST_NODES: usize = 20_000;
const TAKEN_BACK: &str = "The person took their tab back, so nothing more is done in it.";
const LEFT: &str = "The tab went to another site, or to a page no bot is let into, so it is no \
    longer yours. Ask the person to give it to you again.";
const UNREAD: &str = "the tab could not be read";

/// What is asked of the extension.
#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Wanted {
    /// The page as it is, with these styles of each element.
    Snapshot {
        styles: &'static [&'static str],
    },
    Click {
        node: i64,
    },
    Type {
        node: i64,
        text: String,
        submit: bool,
    },
    Choose {
        node: i64,
        option: String,
    },
    Press {
        key: String,
    },
    Scroll {
        down: bool,
    },
    Back,
    Open {
        url: String,
    },
    /// The script that reads the video of the page, told what of it is wanted.
    Video {
        spec: Value,
    },
    /// What pressing this button would send.
    Last {
        node: i64,
    },
    /// What is seen of the tab, with these nodes left out.
    Picture {
        hide: Vec<i64>,
    },
}

/// One thing asked, and where the answer goes.
#[derive(Debug)]
pub struct Ask {
    pub wanted: Wanted,
    pub reply: oneshot::Sender<Value>,
}

/// Who gives which tab to whom.
#[derive(Debug, Clone)]
pub struct Gift {
    pub conversation: String,
    pub agent: String,
    pub person: String,
    /// The browser the extension is in.
    pub device: String,
    pub url: String,
}

/// Why a tab is no longer the bot's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    /// The person took it back, closed it or ended the device.
    Person,
    /// It went to a page it was not given for.
    Left,
}

impl Ending {
    pub(crate) fn told(self) -> &'static str {
        match self {
            Self::Person => TAKEN_BACK,
            Self::Left => LEFT,
        }
    }
}

#[derive(Default)]
struct State {
    url: String,
    /// What may be said of its pages is told from these, of the bot that reads.
    hush: Arc<Hush>,
    /// The sites acted on without asking again: the one it was given at, to begin with.
    sites: HashSet<String>,
    /// Fields of the person, which stay so.
    secrets: HashSet<i64>,
    focused: Option<i64>,
}

pub struct Tab {
    gift: Gift,
    site: String,
    asks: mpsc::Sender<Ask>,
    ended: watch::Sender<Option<Ending>>,
    state: Mutex<State>,
}

impl std::fmt::Debug for Tab {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Tab")
            .field("gift", &self.gift)
            .finish_non_exhaustive()
    }
}

/// One node of the page, each after the one that holds it.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Node {
    id: i64,
    /// Its place in the list.
    parent: Option<usize>,
    /// As the document writes it: `INPUT`, `#text`.
    name: String,
    /// Names and values, one after the other.
    attributes: Vec<String>,
    text: String,
    /// What a field holds, which its attributes do not say. Never of a field of the person.
    value: Option<String>,
    /// `checked`, `disabled`, `required`, `expanded` or `selected`.
    states: Vec<String>,
    /// The values of the styles asked for, of an element that is laid out.
    style: Option<Vec<String>>,
    /// Left, top, width and height, of what is laid out.
    bounds: Option<[f64; 4]>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Told {
    url: String,
    title: String,
    nodes: Vec<Node>,
    focused: Option<i64>,
}

/// The page of the tab as it was just told.
pub(crate) struct Snapshot {
    pub(crate) url: String,
    pub(crate) title: String,
    pub(crate) dom: Dom,
    pub(crate) secrets: HashSet<i64>,
    pub(crate) nodes: Vec<Node>,
}

impl Tab {
    fn state(&self) -> MutexGuard<'_, State> {
        // Nothing done under this lock can panic halfway.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    #[must_use]
    pub fn ending(&self) -> Option<Ending> {
        *self.ended.borrow()
    }

    /// Told once, when the tab stops being the bot's.
    #[must_use]
    pub fn ended(&self) -> watch::Receiver<Option<Ending>> {
        self.ended.subscribe()
    }

    /// Takes the tab from the bot at once: what is under way in it is given up.
    pub fn end(&self, why: Ending) {
        self.ended.send_if_modified(|ended| {
            let first = ended.is_none();
            if first {
                *ended = Some(why);
            }
            first
        });
    }

    pub(crate) fn url(&self) -> String {
        self.state().url.clone()
    }

    /// The site it was given at, which is the only one it is used on.
    pub(crate) fn site(&self) -> &str {
        &self.site
    }

    pub(crate) fn known(&self) -> Known {
        self.state().hush.known(&[])
    }

    pub(crate) fn focused(&self) -> Option<i64> {
        self.state().focused
    }

    pub(crate) fn sites(&self) -> HashSet<String> {
        self.state().sites.clone()
    }

    pub(crate) fn allow(&self, site: String) {
        self.state().sites.insert(site);
    }

    /// Asks the extension, and gives up as soon as the tab is no longer the bot's.
    pub(crate) async fn ask(&self, wanted: Wanted) -> Result<Value, BrowserError> {
        let mut ended = self.ended.subscribe();
        let answered = async {
            let (reply, answer) = oneshot::channel();
            let asked = self.asks.send(Ask { wanted, reply }).await;
            asked.map_err(|_| BrowserError::Gone)?;
            let answer = timeout(ANSWERS_WITHIN, answer).await;
            answer
                .map_err(|_| BrowserError::Silent)?
                .map_err(|_| BrowserError::Gone)
        };
        tokio::select! {
            biased;
            _ = ended.wait_for(Option::is_some) => Err(BrowserError::Gone),
            answered = answered => answered,
        }
    }

    pub(crate) async fn snapshot(&self) -> Result<Snapshot, BrowserError> {
        let told = self.ask(Wanted::Snapshot { styles: &STYLES }).await?;
        let mut told: Told =
            serde_json::from_value(told).map_err(|_| BrowserError::Refused(UNREAD.to_owned()))?;
        // Looked at here too, whatever the extension refused on its own.
        if forbidden(&told.url) || site_of(&told.url).as_deref() != Some(&self.site) {
            self.end(Ending::Left);
            return Err(BrowserError::Gone);
        }
        told.nodes.truncate(MOST_NODES);
        let mut dom = Dom::default();
        for node in &told.nodes {
            let (pairs, _) = node.attributes.as_chunks::<2>();
            let mut attributes: HashMap<_, _> = pairs
                .iter()
                .map(|[name, value]| (name.to_ascii_lowercase(), value.clone()))
                .collect();
            // A box is as the person left it, not as the page first wrote it.
            attributes.remove("checked");
            if node.states.iter().any(|state| state == "checked") {
                attributes.insert("checked".to_owned(), String::new());
            }
            let (name, text) = (&node.name, node.text.clone());
            dom.add(node.id, name, attributes, text, node.parent);
        }
        let secret = dom.elements().filter(|one| one.secret().is_some());
        let mut state = self.state();
        state.url.clone_from(&told.url);
        state.focused = told.focused;
        state.secrets.extend(secret.map(Element::backend));
        let secrets = state.secrets.clone();
        drop(state);
        Ok(Snapshot {
            url: told.url,
            title: told.title,
            dom,
            secrets,
            nodes: told.nodes,
        })
    }
}

fn role(element: Element<'_>) -> &str {
    let said = element.attribute("role").unwrap_or_default();
    if let Some(role) = said.split_whitespace().next() {
        return role;
    }
    let kind = element
        .attribute("type")
        .unwrap_or_default()
        .to_ascii_lowercase();
    match element.name() {
        "#TEXT" => "StaticText",
        "#DOCUMENT" => "RootWebArea",
        "A" if element.attribute("href").is_some() => "link",
        "BUTTON" | "SUMMARY" => "button",
        "INPUT" => match kind.as_str() {
            "submit" | "button" | "reset" | "image" | "file" => "button",
            "checkbox" => "checkbox",
            "radio" => "radio",
            "range" => "slider",
            "number" => "spinbutton",
            "search" => "searchbox",
            _ => "textbox",
        },
        "TEXTAREA" => "textbox",
        "SELECT" => "combobox",
        "OPTION" => "option",
        "H1" | "H2" | "H3" | "H4" | "H5" | "H6" => "heading",
        "IMG" => "image",
        "LI" => "listitem",
        "UL" | "OL" => "list",
        "NAV" => "navigation",
        "MAIN" => "main",
        "TABLE" => "table",
        "TR" => "row",
        "TD" => "cell",
        "TH" => "columnheader",
        "FORM" => "form",
        _ if element.is_typed_in() => "textbox",
        _ => "generic",
    }
}

/// Whether nothing of an element, nor of what is inside it, is read.
fn is_left_out(element: Element<'_>) -> bool {
    matches!(
        element.name(),
        "HEAD" | "SCRIPT" | "STYLE" | "NOSCRIPT" | "TEMPLATE"
    ) || element.attribute("aria-hidden") == Some("true")
        || element.name() == "INPUT"
            && element
                .attribute("type")
                .is_some_and(|kind| kind.eq_ignore_ascii_case("hidden"))
}

/// The page as the browser would tell it to who cannot see it, told from its nodes.
pub(crate) fn accessible(snapshot: &Snapshot) -> Value {
    let nodes = &snapshot.nodes;
    let mut children = vec![Vec::new(); nodes.len()];
    let mut ignored = vec![false; nodes.len()];
    let mut told = Vec::with_capacity(nodes.len());
    for (at, node) in nodes.iter().enumerate() {
        let parent = node.parent.filter(|parent| *parent < at);
        if let Some(parent) = parent {
            children[parent].push(at.to_string());
        }
        let Some(element) = snapshot.dom.element(node.id) else {
            continue;
        };
        ignored[at] = is_left_out(element) || parent.is_some_and(|parent| ignored[parent]);
        let role = role(element);
        let name = match role {
            "StaticText" => node.text.clone(),
            "heading" | "image" => element.said().unwrap_or_default(),
            _ if MARKED.contains(&role) => element.said().unwrap_or_default(),
            _ => element
                .attribute("aria-label")
                .unwrap_or_default()
                .to_owned(),
        };
        let mut properties: Vec<_> = node
            .states
            .iter()
            .map(|state| json!({"name": state, "value": {"value": true}}))
            .collect();
        let tabbed = element.attribute("tabindex").is_some_and(|at| at != "-1");
        if tabbed || element.is_typed_in() {
            properties.push(json!({"name": "focusable", "value": {"value": true}}));
        }
        if role == "heading"
            && let Some(level) = element.name().strip_prefix('H')
            && let Ok(level) = level.parse::<u8>()
        {
            properties.push(json!({"name": "level", "value": {"value": level}}));
        }
        told.push(json!({
            "nodeId": at.to_string(), "backendDOMNodeId": node.id, "ignored": ignored[at],
            "role": {"value": role}, "name": {"value": name},
            "value": {"value": node.value}, "properties": properties,
        }));
    }
    for (node, inside) in told.iter_mut().zip(children) {
        node["childIds"] = inside.into();
    }
    json!({"nodes": told})
}

/// The page as laid out, in the shape of a snapshot of the browser, for what nobody sees to be
/// told from it.
pub(crate) fn laid_out(snapshot: &Snapshot) -> Value {
    let mut strings = vec![String::new()];
    let mut kept = |text: &str| {
        strings.push(text.to_owned());
        strings.len() - 1
    };
    let (mut parents, mut backends, mut index, mut styles, mut bounds, mut texts) = (
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
    );
    for (at, node) in snapshot.nodes.iter().enumerate() {
        parents.push(node.parent.and_then(|parent| i64::try_from(parent).ok()));
        backends.push(node.id);
        let Some(placed) = node.bounds else { continue };
        index.push(at);
        let style = node.style.iter().flatten();
        styles.push(style.map(|value| kept(value)).collect::<Vec<_>>());
        bounds.push(placed);
        let said = node.name.eq_ignore_ascii_case("#text");
        texts.push(if said { kept(&node.text) } else { 0 });
    }
    json!({"strings": strings, "documents": [{
        "nodes": {"parentIndex": parents, "backendNodeId": backends},
        "layout": {"nodeIndex": index, "styles": styles, "bounds": bounds, "text": texts},
    }]})
}

impl Browsers {
    /// Gives a tab to a bot for one conversation. `None` at an address no bot is let into. What
    /// the same browser, or the same conversation, had given before is taken back.
    pub fn give(&self, gift: Gift) -> Option<(Arc<Tab>, mpsc::Receiver<Ask>)> {
        let site = site_of(&gift.url).filter(|_| !forbidden(&gift.url))?;
        let (asks, asked) = mpsc::channel(1);
        let tab = Arc::new(Tab {
            site: site.clone(),
            asks,
            ended: watch::Sender::new(None),
            state: Mutex::new(State {
                url: gift.url.clone(),
                sites: HashSet::from([site]),
                ..State::default()
            }),
            gift,
        });
        let mut given = self.given_tabs();
        given.retain(|other| {
            let replaced = other.gift.device == tab.gift.device
                || other.gift.conversation == tab.gift.conversation;
            if replaced {
                other.end(Ending::Person);
            }
            !replaced && other.ending().is_none()
        });
        given.push(Arc::clone(&tab));
        Some((tab, asked))
    }

    /// The tab this bot holds in this conversation, for who the turn answers.
    #[must_use]
    pub fn given(&self, conversation: &str, agent: &str, person: &str) -> Option<Arc<Tab>> {
        let given = self.given_tabs();
        let held = given.iter().find(|tab| {
            tab.gift.conversation == conversation
                && tab.gift.agent == agent
                && tab.gift.person == person
                && tab.ending().is_none()
        });
        held.map(Arc::clone)
    }

    /// The tab a use of the tools is in, when it is in one, ready to be used.
    pub(crate) fn tab_of(&self, using: &Use) -> Option<Arc<Tab>> {
        let person = using.person.as_deref()?;
        let tab = self.given(&using.conversation, &using.bot, person)?;
        tab.state().hush = self.hush_of(&key_of(&using.agent, &using.profile));
        Some(tab)
    }
}

#[cfg(test)]
mod tests {
    use anarchy_engine::Needs;
    use anyhow::{Context as _, Result, ensure};

    use super::*;
    use crate::{
        Request,
        pool::{IDLE, Room, Setup},
        profile::Profile,
    };

    const SITE: &str = "https://loja.exemplo.com/pedido";

    fn browsers() -> Arc<Browsers> {
        Browsers::new(Setup {
            program: None,
            own: None,
            profiles: std::env::temp_dir(),
            sandbox: true,
            find: "find".into(),
            closed: Vec::new(),
            ports: Arc::new(|_| Box::pin(async { Vec::new() })),
            idle: IDLE,
            room: Room::of(|| None),
            trusted: Vec::new(),
        })
    }

    fn gift(conversation: &str, url: &str) -> Gift {
        Gift {
            conversation: conversation.to_owned(),
            agent: "nina".to_owned(),
            person: "owner".to_owned(),
            device: "chrome".to_owned(),
            url: url.to_owned(),
        }
    }

    fn using(conversation: &str, request: Request) -> Use {
        Use {
            conversation: conversation.to_owned(),
            agent: "nina".to_owned(),
            bot: "nina".to_owned(),
            person: Some("owner".to_owned()),
            folder: std::env::temp_dir(),
            request,
            sites: None,
            profile: Profile::default(),
            paid: None,
        }
    }

    /// A page with a title, a field of password and a button, as an extension tells it.
    fn page(url: &str) -> Value {
        json!({"url": url, "title": "Pedido", "nodes": [
            {"id": 1, "name": "#document"},
            {"id": 2, "parent": 0, "name": "BODY"},
            {"id": 3, "parent": 1, "name": "H1"},
            {"id": 4, "parent": 2, "name": "#text", "text": "Seu pedido"},
            {"id": 5, "parent": 1, "name": "INPUT", "attributes": ["type", "password"]},
            {"id": 6, "parent": 1, "name": "BUTTON"},
            {"id": 7, "parent": 5, "name": "#text", "text": "Continuar"},
        ]})
    }

    /// An extension that shows that page and says it did whatever else it is asked.
    fn imitated(mut asked: mpsc::Receiver<Ask>, page: Value) {
        tokio::spawn(async move {
            while let Some(ask) = asked.recv().await {
                let answer = match ask.wanted {
                    Wanted::Snapshot { .. } => page.clone(),
                    // Its video is in a frame the extension cannot look into.
                    Wanted::Video { .. } => json!({"state": "none", "framed": true}),
                    _ => json!({"done": true}),
                };
                // One who gave up no longer waits.
                let _ = ask.reply.send(answer);
            }
        });
    }

    /// The tab of the page, given to a bot.
    fn given_the_page() -> Result<(Arc<Browsers>, Arc<Tab>)> {
        let browsers = browsers();
        let (tab, asked) = browsers.give(gift("a", SITE)).context("not given")?;
        imitated(asked, page(SITE));
        Ok((browsers, tab))
    }

    async fn run(browsers: &Browsers, request: Request) -> (Needs, crate::Done) {
        let using = using("a", request);
        let intent = browsers.inspect(&using).await;
        let done = browsers.act(using, intent.needs, &intent.at, None).await;
        (intent.needs, done)
    }

    #[tokio::test]
    async fn the_given_tab_is_read_and_pressed_but_its_passwords_are_the_persons() -> Result<()> {
        let (browsers, _tab) = given_the_page()?;

        let (needs, read) = run(&browsers, Request::Read { part: 1 }).await;
        let shown = read.page.context("nothing read")?;
        ensure!(needs == Needs::Nothing && read.ok, "{}", read.text);
        ensure!(shown.contains("- heading \"Seu pedido\""), "{shown}");
        ensure!(shown.contains("[e5] (the person types this"), "{shown}");

        let click = Request::Click {
            r#ref: "e6".to_owned(),
        };
        let (needs, pressed) = run(&browsers, click).await;
        ensure!(needs == Needs::Nothing && pressed.ok, "{}", pressed.text);

        let write = Request::Type {
            r#ref: "e5".to_owned(),
            text: "x".to_owned(),
            submit: false,
        };
        let (needs, written) = run(&browsers, write).await;
        // Nothing is asked: there is no window of the program to hand over to the person.
        ensure!(needs == Needs::Nothing && !written.ok, "{}", written.text);
        ensure!(
            written.text.contains("in their own tab"),
            "{}",
            written.text
        );
        Ok(())
    }

    #[tokio::test]
    async fn a_video_in_a_frame_of_another_address_is_said_to_be_out_of_reach() -> Result<()> {
        let (browsers, _tab) = given_the_page()?;
        let video = Request::Video {
            from: 0,
            language: "pt".to_owned(),
        };

        let (needs, done) = run(&browsers, video).await;

        ensure!(needs == Needs::Nothing && !done.ok, "{}", done.text);
        ensure!(
            done.text.contains("frame of another address"),
            "{}",
            done.text
        );
        Ok(())
    }

    #[tokio::test]
    async fn what_no_bot_is_let_into_is_not_given_and_a_tab_that_goes_there_is_lost() -> Result<()>
    {
        let browsers = browsers();
        for url in ["chrome://settings", "https://banco.exemplo.com/conta"] {
            ensure!(browsers.give(gift("a", url)).is_none(), "{url}");
        }

        let (tab, asked) = browsers.give(gift("a", SITE)).context("not given")?;
        imitated(asked, page("https://outro.exemplo.com/"));
        let (_, read) = run(&browsers, Request::Read { part: 1 }).await;

        ensure!(read.text == LEFT && !read.ok, "{}", read.text);
        ensure!(tab.ending() == Some(Ending::Left));
        ensure!(browsers.given("a", "nina", "owner").is_none());
        Ok(())
    }

    #[tokio::test]
    async fn taking_the_tab_back_gives_up_what_is_under_way() -> Result<()> {
        let browsers = browsers();
        let (tab, mut asked) = browsers.give(gift("a", SITE)).context("not given")?;
        let taking = async {
            // Asked, and never answered.
            let _waiting = asked.recv().await;
            tab.end(Ending::Person);
            std::future::pending::<()>().await;
        };
        let read = run(&browsers, Request::Read { part: 1 });
        let (_, read) = tokio::select! {
            read = read => read,
            () = taking => anyhow::bail!("never"),
        };

        ensure!(read.text == TAKEN_BACK && !read.ok, "{}", read.text);
        ensure!(browsers.given("a", "nina", "owner").is_none());
        Ok(())
    }

    #[test]
    fn one_browser_gives_one_tab_at_a_time() -> Result<()> {
        let browsers = browsers();
        let (first, _asked) = browsers.give(gift("a", SITE)).context("not given")?;
        let (second, _also) = browsers.give(gift("b", SITE)).context("not given")?;

        ensure!(first.ending() == Some(Ending::Person));
        ensure!(second.ending().is_none());
        ensure!(browsers.given("b", "nina", "owner").is_some());
        ensure!(browsers.given("b", "nina", "maria").is_none());
        Ok(())
    }
}
