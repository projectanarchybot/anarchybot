//! Where the tab a person gave never goes, and what is never typed. The extension has the same
//! rules, from the same file, and refuses on its own: neither trusts the other.

use std::sync::LazyLock;

use serde::Deserialize;

#[derive(Debug, Default, Deserialize)]
pub(crate) struct Rules {
    /// Sites, each with its subdomains.
    hosts: Vec<String>,
    /// Parts of a site: a host and the beginning of a path.
    pages: Vec<String>,
    /// What a name of a site holds when it is of a bank.
    labels: Vec<String>,
    /// What the name of a site of a bank ends in.
    endings: Vec<String>,
    /// What the path of a page of passwords holds.
    paths: Vec<String>,
    /// What a field of a password or of a code is described with.
    pub(crate) secret: Vec<String>,
    /// What a field of a card is described with.
    pub(crate) payment: Vec<String>,
    /// Words that only count whole.
    pub(crate) alone: Vec<String>,
    /// What the address or the title of a page about health holds.
    health: Vec<String>,
}

pub(crate) static RULES: LazyLock<Rules> =
    LazyLock::new(|| serde_json::from_str(include_str!("forbidden.json")).unwrap_or_default());

/// Whether a bot is never let into the page at this address. Anything that is not a page of the
/// web is: the settings of the browser, its store, a file.
#[must_use]
pub fn forbidden(url: &str) -> bool {
    let url = url.to_lowercase();
    let Some(rest) = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
    else {
        return true;
    };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, after) = rest.split_at(end);
    let authority = authority.rsplit('@').next().unwrap_or_default();
    let host = match authority.strip_prefix('[') {
        Some(six) => six.split(']').next().unwrap_or_default(),
        None => authority.split(':').next().unwrap_or_default(),
    }
    .trim_end_matches('.');
    if host.is_empty() {
        return true;
    }
    let ends = |end: &str| {
        host.strip_suffix(end)
            .is_some_and(|before| before.is_empty() || before.ends_with('.'))
    };
    // What was looked for says nothing of where one is.
    let fragment = after.split_once('#').map_or("", |(_, fragment)| fragment);
    let path = after.split(['?', '#']).next().unwrap_or_default();
    RULES.hosts.iter().any(|site| ends(site))
        || RULES.endings.iter().any(|end| ends(end))
        || RULES
            .labels
            .iter()
            .any(|word| host.split('.').any(|label| label.contains(word)))
        || RULES
            .pages
            .iter()
            .any(|page| format!("{host}{path}").starts_with(page))
        || RULES
            .paths
            .iter()
            .any(|word| path.contains(word) || fragment.contains(word))
}

/// Whether nothing is learned from a page the person visits: one no bot is let into, or one that
/// seems to be about their health.
#[must_use]
pub fn unlearnable(url: &str, title: &str) -> bool {
    let said = format!("{url}\n{title}").to_lowercase();
    forbidden(url) || RULES.health.iter().any(|word| said.contains(word))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Deserialize)]
    struct Cases {
        forbidden: Vec<String>,
        allowed: Vec<String>,
        /// Open to a tab that is given, and never learned from.
        unlearnable: Vec<String>,
    }

    #[test]
    fn the_same_addresses_are_refused_as_by_the_extension() -> serde_json::Result<()> {
        let cases: Cases = serde_json::from_str(include_str!("forbidden_cases.json"))?;
        for url in cases.forbidden {
            assert!(forbidden(&url), "{url}");
        }
        for url in cases.allowed {
            assert!(!forbidden(&url), "{url}");
            assert!(!unlearnable(&url, ""), "{url}");
        }
        for url in cases.unlearnable {
            assert!(!forbidden(&url) && unlearnable(&url, ""), "{url}");
        }
        assert!(!RULES.secret.is_empty() && !RULES.payment.is_empty() && !RULES.alone.is_empty());
        Ok(())
    }
}
