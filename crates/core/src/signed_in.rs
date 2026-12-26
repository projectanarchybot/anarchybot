//! What the browsers of the bots keep, as each person sees theirs: the sites they are signed in
//! to, by name and since when, never what a cookie holds, and the addresses the person opened.

use std::collections::HashMap;

use anarchy_store::{AgentId, ConversationId, PersonId};
use serde::Serialize;

use crate::{Core, CoreError, Inner, log};

/// Longer than this is not kept to be offered again.
const LONGEST_ADDRESS: usize = 200;

/// What is kept of an address a person wrote: what was asked of the site is left out, as is one
/// that carries a name and password.
fn kept_of(address: &str) -> Option<&str> {
    let address = address.trim();
    let plain = address.split(['?', '#']).next()?;
    let after = plain.split_once("://").map_or(plain, |(_, rest)| rest);
    let authority = after.split('/').next()?;
    let fits = (1..=LONGEST_ADDRESS).contains(&plain.len()) && !authority.contains('@');
    fits.then_some(plain)
}

/// One site one or more bots of a person are signed in to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignedSite {
    pub site: String,
    pub agent_ids: Vec<AgentId>,
    pub since: i64,
    pub used_at: i64,
}

impl Inner {
    /// Keeps what the browsers are signed in to now, or were when they closed.
    pub(crate) async fn keep_signed(&self) {
        for seen in self.browsers.take_signed().await {
            let store = &self.store;
            let at = crate::now();
            let kept = store.keep_browser_logins(seen.profile, seen.sites, seen.open, at);
            if let Err(error) = kept.await {
                log("could not keep what the browser is signed in to", &error);
            }
        }
    }

    /// The folders that hold what this person signed in to, each with the bots that use it.
    async fn folders_of(
        &self,
        person: &PersonId,
    ) -> Result<HashMap<String, Vec<AgentId>>, CoreError> {
        let mut folders: HashMap<_, Vec<_>> = HashMap::new();
        for agent in self.store.agents().await? {
            let (name, profile) = self.browsing_as(&agent.id, Some(person)).await?;
            let folder = profile.shared.unwrap_or(name);
            folders.entry(folder).or_default().push(agent.id);
        }
        Ok(folders)
    }
}

impl Core {
    /// Where this person's bots are signed in, the latest used first.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn signed_in_sites(&self, person: PersonId) -> Result<Vec<SignedSite>, CoreError> {
        self.inner.keep_signed().await;
        let folders = self.inner.folders_of(&person).await?;
        let asked = folders.keys().cloned().collect();
        let mut sites: Vec<SignedSite> = Vec::new();
        for login in self.inner.store.browser_logins(asked).await? {
            let bots = folders.get(&login.profile).cloned().unwrap_or_default();
            match sites.iter_mut().find(|one| one.site == login.site) {
                Some(one) => {
                    one.agent_ids.extend(bots);
                    one.since = one.since.min(login.since);
                    one.used_at = one.used_at.max(login.used_at);
                }
                None => sites.push(SignedSite {
                    site: login.site,
                    agent_ids: bots,
                    since: login.since,
                    used_at: login.used_at,
                }),
            }
        }
        Ok(sites)
    }

    /// Notes an address a person opened from a conversation, to be offered when they write one.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn note_visit(
        &self,
        person: PersonId,
        conversation_id: &ConversationId,
        address: &str,
    ) -> Result<(), CoreError> {
        let inner = &self.inner;
        match kept_of(address) {
            // Of a conversation that keeps nothing, nothing is kept.
            Some(address) if !inner.unkept.has(conversation_id) => {
                let at = crate::now();
                let noted = inner.store.note_visit(person, address.to_owned(), at);
                Ok(noted.await?)
            }
            _ => Ok(()),
        }
    }

    /// The addresses this person opens most.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn visited_addresses(&self, person: PersonId) -> Result<Vec<String>, CoreError> {
        Ok(self.inner.store.visits(person).await?)
    }

    /// Leaves a site, or every site, in the folders of this person, closed browsers included.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read or a browser does not do it.
    pub async fn leave_sites(
        &self,
        person: PersonId,
        site: Option<String>,
    ) -> Result<(), CoreError> {
        let inner = &self.inner;
        inner.keep_signed().await;
        let folders = inner.folders_of(&person).await?;
        let asked = folders.keys().cloned().collect();
        let mut left: Vec<String> = inner
            .store
            .browser_logins(asked)
            .await?
            .into_iter()
            .filter(|login| site.as_ref().is_none_or(|site| *site == login.site))
            .map(|login| login.profile)
            .collect();
        left.sort_unstable();
        left.dedup();
        for folder in left {
            let done = inner.browsers.leave(&folder, site.as_deref()).await;
            if let Err(error) = done {
                log("could not leave a site", &error);
                return Err(CoreError::Invalid("the browser could not do this"));
            }
        }
        // What the browsers say now is what stays listed.
        inner.keep_signed().await;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::kept_of;

    /// Catches what was asked of a site, or a password written in an address, being kept.
    #[test]
    fn an_address_is_kept_without_what_it_asks_or_carries() {
        for (written, kept) in [
            (
                " loja.example/conta?chave=abc#fim ",
                Some("loja.example/conta"),
            ),
            ("https://loja.example", Some("https://loja.example")),
            ("https://ana:segredo@loja.example/", None),
            ("ana@loja.example", None),
            ("?q=1", None),
        ] {
            assert_eq!(kept_of(written), kept, "{written}");
        }
    }
}
