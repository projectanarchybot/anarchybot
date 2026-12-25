//! The services of the store: the table the program came with, and what a list of the releases
//! changed in it since. What the screen says of each is with its other words; here is what the
//! server acts on. Read when first asked for, never at the start.
//!
//! A list only ever says words, adds a service that is entered in the ordinary ways, or marks one
//! as out. How a known one is entered, what is registered for it, what is asked of it and which of
//! its tools move money are the program's own: a list can add a care, never take one away. An
//! address of a known one moves only when nothing was registered for it, and a linked account keeps
//! the old one until the person enters again.

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, LazyLock, PoisonError, RwLock},
};

use anarchy_tools::{Address, Reach};
use serde::{Deserialize, Serialize};

use anarchy_store::Connector;

use crate::{Core, Event, ready_services::READY_SERVICES};

/// The same file the screen reads.
const TABLE: &str = include_str!("services.json");

/// What a list of the store has to say it is, and in which shape.
const LIST: &str = "store";
const FORMAT: u32 = 1;
const MOST_SERVICES: usize = 2_000;
const LONGEST_KEY: usize = 40;
const LONGEST_NAME: usize = 60;
/// One sentence of the words of a service, and how many it has.
const LONGEST_SENTENCE: usize = 300;
const SENTENCES: usize = 5;
/// The same words the screen groups them by.
const SUBJECTS: [&str; 9] = [
    "tasks", "money", "design", "meetings", "files", "home", "work", "data", "sites",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Enters {
    /// The person signs in at the service, in their browser.
    Browser,
    /// It asks nothing of who calls.
    Open,
    /// The person types a key of theirs.
    Key,
    /// One entry for several services of a company, each entered on its own.
    Parts,
    /// The person signs in, for one of the apps here to use.
    App,
    /// A chat service where people talk to the bot.
    Chat,
    /// A password vault the person set apart for the bots.
    Vault,
    /// A program on this computer, reached at an address of the machine with a key of its own.
    Local,
}

impl Enters {
    /// The ways a list may bring a new service in by: they need nothing the program does not have.
    fn is_ordinary(self) -> bool {
        matches!(self, Self::Browser | Self::Open)
    }
}

/// How a service stands in the list of the store.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Listing {
    #[default]
    Checked,
    /// It does not answer: it is not offered to who does not have it.
    Down,
    /// It left the list: whoever linked it goes on, and nobody checks it any more.
    Left,
}

/// What it is for and three things to ask, in each language of the screen.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub(crate) struct Words {
    pt: Vec<String>,
    en: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Service {
    pub(crate) key: String,
    pub(crate) name: String,
    pub(crate) address: String,
    pub(crate) enters: Enters,
    /// What it is for, by one word.
    pub(crate) subject: String,
    pub(crate) site: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) privacy: String,
    /// Only for who makes programs.
    #[serde(default, skip_serializing_if = "is_false")]
    pub(crate) dev: bool,
    /// Of Brazil, shown apart.
    #[serde(default, skip_serializing_if = "is_false")]
    pub(crate) brazil: bool,
    /// What the bots read and write through it passes through its company.
    #[serde(default, skip_serializing_if = "is_false")]
    pub(crate) middle: bool,
    /// Money moves through it: in doubt, its tools are asked.
    #[serde(default, skip_serializing_if = "is_false")]
    pub(crate) money: bool,
    /// Its tools that move money and do not say so by their names.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) pays: Vec<String>,
    /// What has to be registered before anyone uses it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) registration: Option<String>,
    /// The service this one is a part of, which is the only one listed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) part: Option<String>,
    /// What is asked of the service, where it is not what the service says it offers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) scopes: Option<String>,
    /// Told only by a list: the table of the program is told of in its own words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) words: Option<Words>,
    #[serde(skip)]
    pub(crate) listing: Listing,
    /// The address the program came with, where a list moved it.
    #[serde(skip)]
    pub(crate) moved_from: Option<String>,
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_false(value: &bool) -> bool {
    !*value
}

/// A list of the store that was read and can be used.
#[derive(Debug, Clone, Deserialize)]
pub struct StoreList {
    list: String,
    format: u32,
    /// The version of the program it was made for.
    version: String,
    /// Only grows, so that an older list is not taken again for the newest.
    serial: u64,
    services: Vec<Service>,
    #[serde(default)]
    down: Vec<String>,
    #[serde(default)]
    left: Vec<String>,
}

impl StoreList {
    /// `None` when it is not a whole list of a shape that is known, with everything in it as it
    /// should be. One thing wrong refuses it all.
    #[must_use]
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let list: Self = serde_json::from_slice(bytes).ok()?;
        let known = list.list == LIST && list.format == FORMAT;
        let mut keys = HashSet::new();
        let mut addresses = HashSet::new();
        let fine = known
            && !list.services.is_empty()
            && list.services.len() <= MOST_SERVICES
            && list.services.iter().all(|one| {
                is_sound(one)
                    && keys.insert(one.key.as_str())
                    && addresses.insert(one.address.as_str())
            });
        fine.then_some(list)
    }

    #[must_use]
    pub fn serial(&self) -> u64 {
        self.serial
    }

    #[must_use]
    pub fn version(&self) -> &str {
        &self.version
    }
}

fn is_sound(service: &Service) -> bool {
    let key = &service.key;
    let written = |text: &str, longest: usize| {
        !text.trim().is_empty()
            && text.chars().count() <= longest
            && !text.contains(char::is_control)
    };
    // Only words are told of in these, and a link never runs anything.
    let page = |address: &str| address.starts_with("https://") && written(address, 500);
    let sentences = |said: &[String]| {
        said.len() == SENTENCES && said.iter().all(|one| written(one, LONGEST_SENTENCE))
    };
    let reachable = Address::parse(&service.address).is_ok_and(|at| match service.enters {
        Enters::Local => at.reach() == Reach::Machine,
        _ => at.is_encrypted() && at.is_of_the_web(),
    });
    (1..=LONGEST_KEY).contains(&key.len())
        && key
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        && written(&service.name, LONGEST_NAME)
        && SUBJECTS.contains(&service.subject.as_str())
        && reachable
        && page(&service.site)
        && (service.privacy.is_empty() || page(&service.privacy))
        && service
            .words
            .as_ref()
            .is_none_or(|words| sentences(&words.pt) && sentences(&words.en))
}

/// What a list changed, for the screen, which has the table of the program.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct StoreChanges {
    /// Services that are new, or said otherwise than the program came with.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub services: Vec<Service>,
    /// Keys of those that do not answer: told of, and not linked meanwhile.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub down: Vec<String>,
    /// Keys of those that left the list: no longer offered.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub gone: Vec<String>,
}

impl StoreChanges {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.services.is_empty() && self.down.is_empty() && self.gone.is_empty()
    }
}

/// The services as they stand.
#[derive(Debug)]
pub(crate) struct Table {
    services: Vec<Service>,
}

#[derive(Deserialize)]
struct Written {
    services: Vec<Service>,
}

/// Nothing when the file cannot be read, which a test rules out.
static BUNDLED: LazyLock<Arc<Table>> = LazyLock::new(|| {
    let services = serde_json::from_str::<Written>(TABLE)
        .map(|table| table.services)
        .unwrap_or_default();
    Arc::new(Table { services })
});

impl Table {
    /// The one the program came with.
    pub(crate) fn bundled() -> Arc<Self> {
        Arc::clone(&BUNDLED)
    }

    /// The one the program came with, changed by `list`.
    fn with(list: &StoreList) -> Self {
        let bundled = Self::bundled();
        let mut listed: HashMap<&str, &Service> = list
            .services
            .iter()
            .map(|one| (one.key.as_str(), one))
            .collect();
        let mut services: Vec<Service> = bundled
            .services
            .iter()
            .map(|own| match listed.remove(own.key.as_str()) {
                Some(told) => changed(own, told),
                None => own.clone(),
            })
            .collect();
        // In the order of the list, and never one that is read by its key.
        services.extend(
            list.services
                .iter()
                .filter(|one| listed.contains_key(one.key.as_str()))
                .filter(|one| one.enters.is_ordinary() && one.words.is_some())
                .filter(|one| !READY_SERVICES.iter().any(|ready| ready.key == one.key))
                .map(|one| Service {
                    registration: None,
                    part: None,
                    scopes: None,
                    ..one.clone()
                }),
        );
        for service in &mut services {
            if list.left.contains(&service.key) {
                service.listing = Listing::Left;
            } else if list.down.contains(&service.key) {
                service.listing = Listing::Down;
            }
        }
        Self { services }
    }

    pub(crate) fn services(&self) -> impl Iterator<Item = &Service> + Clone {
        self.services.iter()
    }

    pub(crate) fn service(&self, key: &str) -> Option<&Service> {
        self.services.iter().find(|service| service.key == key)
    }

    /// The service a connector is of: by where it came from, or else by where it leads, so that
    /// one added by its address is judged as the same service.
    pub(crate) fn of(&self, key: Option<&str>, address: &str) -> Option<&Service> {
        match key {
            Some(key) => self.service(key),
            None => self.services.iter().find(|service| {
                service.address == address || service.moved_from.as_deref() == Some(address)
            }),
        }
    }

    fn changes(&self) -> StoreChanges {
        let bundled = Self::bundled();
        let marked = |listing| {
            self.services()
                .filter(|one| one.listing == listing)
                .map(|one| one.key.clone())
                .collect()
        };
        let services = self
            .services()
            .filter(|one| {
                bundled.service(&one.key).is_none_or(|own| {
                    let as_it_came = Service {
                        listing: own.listing,
                        moved_from: None,
                        ..(*one).clone()
                    };
                    as_it_came != *own
                })
            })
            .cloned()
            .collect();
        StoreChanges {
            services,
            down: marked(Listing::Down),
            gone: marked(Listing::Left),
        }
    }
}

/// A service of the program as a list says it.
fn changed(own: &Service, told: &Service) -> Service {
    // What was registered somewhere is only sent where the program knows.
    let movable = own.enters.is_ordinary() && own.registration.is_none() && own.part.is_none();
    let moved = movable && told.address != own.address;
    let mut pays = own.pays.clone();
    pays.extend(
        told.pays
            .iter()
            .filter(|tool| !own.pays.contains(tool))
            .cloned(),
    );
    Service {
        name: told.name.clone(),
        subject: told.subject.clone(),
        site: told.site.clone(),
        privacy: told.privacy.clone(),
        dev: told.dev,
        brazil: told.brazil,
        money: own.money || told.money,
        middle: own.middle || told.middle,
        pays,
        words: told.words.clone(),
        address: if moved { &told.address } else { &own.address }.clone(),
        moved_from: moved.then(|| own.address.clone()),
        ..own.clone()
    }
}

/// The table in use, which a list taken while the program runs replaces.
#[derive(Debug)]
pub(crate) struct Catalogue(RwLock<Arc<Table>>);

impl Default for Catalogue {
    fn default() -> Self {
        Self(RwLock::new(Table::bundled()))
    }
}

impl Catalogue {
    pub(crate) fn now(&self) -> Arc<Table> {
        // Nothing done under this lock can panic.
        Arc::clone(&self.0.read().unwrap_or_else(PoisonError::into_inner))
    }

    pub(crate) fn take(&self, list: &StoreList) {
        let table = Arc::new(Table::with(list));
        // Nothing done under this lock can panic.
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = table;
    }

    pub(crate) fn changes(&self) -> StoreChanges {
        self.now().changes()
    }
}

impl Service {
    /// Whether using `tool` of it may move money.
    pub(crate) fn pays_with(&self, tool: &str) -> bool {
        crate::policy::pays(tool, self.money) || self.pays.iter().any(|named| named == tool)
    }
}

/// How an account linked from the store stands against its list, when there is something to say.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum StoreListing {
    /// The service answers at another address: entering again takes it there.
    Moved,
    /// It does not answer.
    Down,
    /// It left the list, and nobody checks it any more.
    Unchecked,
}

impl Core {
    /// Takes a list of the store for what the program came with, from now on.
    pub fn take_store_list(&self, list: &StoreList) {
        self.inner.catalogue.take(list);
        self.inner.tell(Event::Connectors);
    }

    #[must_use]
    pub fn store_changes(&self) -> StoreChanges {
        self.inner.catalogue.changes()
    }

    #[must_use]
    pub fn store_listing(&self, connector: &Connector) -> Option<StoreListing> {
        let key = connector.service.as_deref()?;
        let table = self.inner.catalogue.now();
        let service = table.service(key).filter(|_| connector.by_key.is_none())?;
        match service.listing {
            Listing::Down => Some(StoreListing::Down),
            Listing::Left => Some(StoreListing::Unchecked),
            Listing::Checked => {
                (connector.address != self.inner.address_of(service)).then_some(StoreListing::Moved)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Context as _;
    use serde_json::{Value, json};

    use super::*;

    fn entry(key: &str, address: &str, enters: &str) -> Value {
        json!({
            "key": key, "name": key, "address": address, "enters": enters, "subject": "work",
            "site": "https://example.com",
        })
    }

    fn told(serial: u64, services: Vec<Value>, more: Value) -> Vec<u8> {
        let mut list = json!({
            "list": "store", "format": 1, "version": "1.0.0", "serial": serial,
            "services": services,
        });
        if let (Some(list), Some(more)) = (list.as_object_mut(), more.as_object()) {
            list.extend(more.clone());
        }
        list.to_string().into_bytes()
    }

    fn words() -> Value {
        json!({"pt": ["a", "b", "c", "d", "e"], "en": ["a", "b", "c", "d", "e"]})
    }

    #[test]
    fn every_service_has_its_own_key_and_an_address_that_can_be_linked() {
        let table = Table::bundled();
        let mut keys = HashSet::new();
        let mut addresses = HashSet::new();
        assert!(table.services.len() > 100, "{}", table.services.len());
        for service in table.services() {
            assert!(keys.insert(&service.key), "{}", service.key);
            assert!(addresses.insert(&service.address), "{}", service.address);
            assert!(is_sound(service), "{}: {}", service.key, service.address);
        }
    }

    #[test]
    fn money_is_told_by_the_service_and_by_the_name() {
        let table = Table::bundled();
        let paid = table
            .service("mercado-pago")
            .map(|one| one.pays_with("create_preference"));
        assert_eq!(paid, Some(false));
        let same = table.of(None, "https://mcp.mercadopago.com/mcp");
        assert!(same.is_some_and(|one| one.money));
        let other = table.of(Some("nenhum"), "https://mcp.mercadopago.com/mcp");
        assert!(other.is_none());
    }

    #[test]
    fn a_list_that_is_not_whole_or_known_is_refused() {
        let good = || vec![entry("one", "https://one.example/mcp", "browser")];
        assert!(StoreList::read(&told(1, good(), json!({}))).is_some());
        for bytes in [
            told(1, good(), json!({"format": 2})),
            told(1, good(), json!({"list": "stable"})),
            told(1, Vec::new(), json!({})),
            told(1, good(), json!({"serial": null})),
            b"not a list".to_vec(),
        ] {
            assert!(StoreList::read(&bytes).is_none(), "{bytes:?}");
        }
        let whole = told(1, good(), json!({}));
        assert!(StoreList::read(&whole[..whole.len() / 2]).is_none());
        // One thing wrong in one of them refuses them all.
        for wrong in [
            entry("Two", "https://two.example/mcp", "browser"),
            entry("two", "http://two.example/mcp", "browser"),
            entry("two", "https://192.168.0.2/mcp", "browser"),
            entry("two", "https://one.example/mcp", "browser"),
            entry("one", "https://two.example/mcp", "browser"),
            entry("two", "https://two.example/mcp", "telepathy"),
            json!({"key": "two", "name": "two", "address": "https://two.example/mcp",
                "enters": "browser", "subject": "work", "site": "javascript:alert(1)"}),
        ] {
            let mut services = good();
            services.push(wrong.clone());
            assert!(
                StoreList::read(&told(1, services, json!({}))).is_none(),
                "{wrong}"
            );
        }
    }

    #[test]
    fn a_list_changes_words_and_addresses_and_never_how_a_known_one_is_cared_for()
    -> anyhow::Result<()> {
        let mut pago = entry("mercado-pago", "https://new.example/mcp", "open");
        pago["name"] = json!("Mercado Pago novo");
        let mut github = entry("github", "https://elsewhere.example/mcp", "browser");
        github["scopes"] = json!("everything");
        let list = told(1, vec![pago, github], json!({}));
        let table = Table::with(&StoreList::read(&list).context("refused")?);

        let pago = table.service("mercado-pago").context("missing")?;
        assert_eq!(pago.name, "Mercado Pago novo");
        assert_eq!(pago.address, "https://new.example/mcp");
        assert_eq!(
            pago.moved_from.as_deref(),
            Some("https://mcp.mercadopago.com/mcp")
        );
        assert!(pago.money && pago.enters == Enters::Browser);
        // Who added it by the address it had is still judged as it.
        let old = table
            .of(None, "https://mcp.mercadopago.com/mcp")
            .context("missing")?;
        assert_eq!(old.key, "mercado-pago");
        let github = table.service("github").context("missing")?;
        assert_eq!(github.address, "https://api.githubcopilot.com/mcp/");
        assert_ne!(github.scopes.as_deref(), Some("everything"));
        assert_eq!(github.moved_from, None);
        Ok(())
    }

    #[test]
    fn a_list_adds_only_what_needs_nothing_new_and_marks_what_is_out() -> anyhow::Result<()> {
        let mut fine = entry("novo", "https://novo.example/mcp", "browser");
        fine["words"] = words();
        fine["registration"] = json!("google");
        let mut chat = entry("outro", "https://outro.example/mcp", "chat");
        chat["words"] = words();
        let silent = entry("mudo", "https://mudo.example/mcp", "open");
        let list = told(
            1,
            vec![fine, chat, silent],
            json!({"down": ["todoist"], "left": ["notion"]}),
        );
        let table = Table::with(&StoreList::read(&list).context("refused")?);

        assert_eq!(table.service("novo").context("missing")?.registration, None);
        assert!(table.service("outro").is_none() && table.service("mudo").is_none());
        assert_eq!(
            table.service("todoist").context("missing")?.listing,
            Listing::Down
        );
        assert_eq!(
            table.service("notion").context("missing")?.listing,
            Listing::Left
        );
        let changes = table.changes();
        let keys: Vec<_> = changes
            .services
            .iter()
            .map(|one| one.key.as_str())
            .collect();
        assert_eq!(keys, ["novo"]);
        assert_eq!(
            (changes.down, changes.gone),
            (vec!["todoist".to_owned()], vec!["notion".to_owned()])
        );
        assert!(Table::bundled().changes().is_empty());
        Ok(())
    }
}
