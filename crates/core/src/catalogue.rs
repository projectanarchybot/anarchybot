//! The services of the store, from one table. What the screen says of each is with its other
//! words; here is only what the server acts on. Read when first asked for, never at the start.

use std::sync::LazyLock;

use serde::Deserialize;

/// The same file the screen reads.
const TABLE: &str = include_str!("services.json");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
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
}

#[derive(Debug, Deserialize)]
pub(crate) struct Service {
    pub(crate) key: String,
    pub(crate) name: String,
    pub(crate) address: String,
    pub(crate) enters: Enters,
    /// What it is for, by one word.
    pub(crate) subject: String,
    /// Only for who makes programs.
    #[serde(default)]
    pub(crate) dev: bool,
    /// Money moves through it: in doubt, its tools are asked.
    #[serde(default)]
    pub(crate) money: bool,
    /// Its tools that move money and do not say so by their names.
    #[serde(default)]
    pub(crate) pays: Vec<String>,
    /// What has to be registered before anyone uses it.
    #[serde(default)]
    pub(crate) registration: Option<String>,
    /// What is asked of the service, where it is not what the service says it offers.
    #[serde(default)]
    pub(crate) scopes: Option<String>,
}

#[derive(Deserialize)]
struct Table {
    services: Vec<Service>,
}

/// Nothing when the file cannot be read, which a test rules out.
static SERVICES: LazyLock<Vec<Service>> = LazyLock::new(|| {
    serde_json::from_str::<Table>(TABLE)
        .map(|table| table.services)
        .unwrap_or_default()
});

pub(crate) fn services() -> impl Iterator<Item = &'static Service> + Clone {
    SERVICES.iter()
}

pub(crate) fn service(key: &str) -> Option<&'static Service> {
    SERVICES.iter().find(|service| service.key == key)
}

/// The service a connector is of: by where it came from, or else by where it leads, so that one
/// added by its address is judged as the same service.
pub(crate) fn of(key: Option<&str>, address: &str) -> Option<&'static Service> {
    match key {
        Some(key) => service(key),
        None => SERVICES.iter().find(|service| service.address == address),
    }
}

impl Service {
    /// Whether using `tool` of it may move money.
    pub(crate) fn pays_with(&self, tool: &str) -> bool {
        crate::policy::pays(tool, self.money) || self.pays.iter().any(|named| named == tool)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use anarchy_tools::Address;

    use super::*;

    #[test]
    fn every_service_has_its_own_key_and_an_address_of_the_web() {
        let mut keys = HashSet::new();
        let mut addresses = HashSet::new();
        assert!(SERVICES.len() > 100, "{}", SERVICES.len());
        for service in SERVICES.iter() {
            assert!(keys.insert(&service.key), "{}", service.key);
            assert!(addresses.insert(&service.address), "{}", service.address);
            assert!(!service.name.trim().is_empty(), "{}", service.key);
            let address = Address::parse(&service.address);
            let good = address.is_ok_and(|one| one.is_encrypted() && one.is_of_the_web());
            assert!(good, "{}: {}", service.key, service.address);
        }
    }

    #[test]
    fn money_is_told_by_the_service_and_by_the_name() {
        let paid = service("mercado-pago").map(|one| one.pays_with("create_preference"));
        assert_eq!(paid, Some(false));
        assert!(of(None, "https://mcp.mercadopago.com/mcp").is_some_and(|one| one.money));
        assert!(of(Some("nenhum"), "https://mcp.mercadopago.com/mcp").is_none());
    }
}
