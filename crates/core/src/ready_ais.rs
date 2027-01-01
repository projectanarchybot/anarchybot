//! The services of models the program knows by itself, OpenRouter and DeepSeek: nobody types an
//! address. Each is kept as a service like the others, under a fixed id, and its models run on
//! Codex, which both serve in the Responses API
//! (<https://openrouter.ai/docs/api-reference/responses/overview>,
//! <https://api-docs.deepseek.com/guides/responses_api>), with the same permissions, memory,
//! stop and limits as any bot.

use std::{
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use anarchy_store::{Provider, ProviderId};
use anarchy_tools::{
    Address, Balance, CatalogueModel, Pkce, ServiceProblem, deepseek_balance, deepseek_models,
    openrouter_balance, openrouter_key, openrouter_models, openrouter_page, random_token,
};

use crate::{
    Core, CoreError, Event, Inner, connectors::LONGEST_KEY, providers::key_id, vault::Secret,
};

/// How long the page of a yes has to send the person back: as long as its code is good for.
const ENTRY_TIME: Duration = Duration::from_secs(10 * 60);
/// Pages of a yes waiting at once: the oldest is forgotten.
const MOST_ENTRIES: usize = 8;

/// One of the two.
#[derive(Debug, Clone, Copy)]
pub struct ReadyAi {
    pub id: &'static str,
    pub name: &'static str,
    api: &'static str,
    /// What stands among the models of a bot until the person chooses.
    favourites: &'static [&'static str],
}

pub const READY_AIS: [ReadyAi; 2] = [
    ReadyAi {
        id: "openrouter",
        name: "OpenRouter",
        api: "https://openrouter.ai/api/v1",
        favourites: &["openrouter/auto", "openrouter/free"],
    },
    ReadyAi {
        id: "deepseek",
        name: "DeepSeek",
        api: "https://api.deepseek.com",
        favourites: &["deepseek-flash", "deepseek-v4-pro"],
    },
];

const OPENROUTER_PAGE: &str = "https://openrouter.ai/auth";

/// The one of ours with this id.
#[must_use]
pub fn ready_ai(id: &str) -> Option<&'static ReadyAi> {
    READY_AIS.iter().find(|one| one.id == id)
}

/// A yes being waited for.
struct Entry {
    state: String,
    verifier: String,
    at: Instant,
}

/// The pages of a yes that were opened and have not come back.
#[derive(Default)]
pub(crate) struct AiEntries(Mutex<Vec<Entry>>);

impl AiEntries {
    fn keep(&self, state: String, verifier: String) {
        let mut entries = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        entries.retain(|one| one.at.elapsed() < ENTRY_TIME);
        if entries.len() >= MOST_ENTRIES {
            entries.remove(0);
        }
        entries.push(Entry {
            state,
            verifier,
            at: Instant::now(),
        });
    }

    /// Gives the verifier of a page, once.
    fn take(&self, state: &str) -> Option<String> {
        let mut entries = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let at = entries
            .iter()
            .position(|one| one.state == state && one.at.elapsed() < ENTRY_TIME)?;
        Some(entries.remove(at).verifier)
    }
}

impl Core {
    /// The page of OpenRouter where the person says yes, which sends the browser back to
    /// `origin`. None where OpenRouter would not send it back there, and a key is pasted instead.
    ///
    /// # Errors
    ///
    /// Fails for another service, or when the system has no random numbers.
    pub fn enter_ai(&self, id: &ProviderId, origin: &str) -> Result<Option<String>, CoreError> {
        if id.as_str() != "openrouter" {
            return Err(CoreError::Invalid("this service has no page for a yes"));
        }
        if !comes_back(origin) {
            return Ok(None);
        }
        let pkce = Pkce::new().map_err(|_| CoreError::Crypto)?;
        let state = random_token().map_err(|_| CoreError::Crypto)?;
        let back = format!("{origin}/oauth/openrouter/{state}");
        let page = self.inner.ai_site.as_deref().map_or_else(
            || OPENROUTER_PAGE.to_owned(),
            |site| format!("{site}/openrouter/auth"),
        );
        let page = openrouter_page(&page, &back, &pkce.challenge);
        self.inner.ai_entries.keep(state, pkce.verifier);
        Ok(Some(page))
    }

    /// Takes the code the page of a yes sent back, and links the account with the key it is
    /// worth.
    ///
    /// # Errors
    ///
    /// Fails when no page is waiting for it. What is wrong with the service is in the answer.
    pub async fn finish_ai_entry(
        &self,
        state: &str,
        code: &str,
    ) -> Result<Result<(), ServiceProblem>, CoreError> {
        let waiting = self.inner.ai_entries.take(state);
        let verifier = waiting.ok_or(CoreError::Invalid("no sign-in waits for this"))?;
        let Some(service) = ready_ai("openrouter") else {
            return Err(CoreError::Invalid("no such service"));
        };
        let api = self.inner.api_of(service)?;
        let key = openrouter_key(&self.inner.connectors.http, &api, code, &verifier).await;
        match key {
            Ok(key) => self.link_ai(service, Some(Secret::new(key)), None).await,
            Err(problem) => Ok(Err(problem)),
        }
    }

    /// Links a service with a key, or changes which of its models stand among those of a bot.
    ///
    /// # Errors
    ///
    /// Fails when the key or the models cannot be used, or the database cannot be written. What
    /// is wrong with the service is in the answer.
    pub async fn link_ai(
        &self,
        service: &'static ReadyAi,
        key: Option<Secret>,
        chosen: Option<Vec<String>>,
    ) -> Result<Result<(), ServiceProblem>, CoreError> {
        let inner = &self.inner;
        let id: ProviderId = service
            .id
            .parse()
            .map_err(|_| CoreError::Invalid("no such service"))?;
        let kept = inner.ai_provider(&id).await?;
        let typed = key.filter(|key| !key.expose().trim().is_empty());
        let typed = typed.map(|key| Secret::new(key.expose().trim().to_owned()));
        let sealed = inner
            .accounts
            .seal_typed(&key_id(&id), typed.as_ref(), LONGEST_KEY)?;
        let listed = match &typed {
            Some(key) => {
                // The balance is what tries the key: the list of OpenRouter asks for none.
                if let Err(problem) = inner.balance_of(service, key).await? {
                    return Ok(Err(problem));
                }
                match inner.list_of(service, key).await? {
                    Ok(listed) => Some(listed),
                    Err(problem) => return Ok(Err(problem)),
                }
            }
            None if kept.is_some() => inner.engines.catalog.service(service.id),
            None => return Err(CoreError::Invalid("a key is needed")),
        };
        let wanted = chosen
            .or_else(|| kept.map(|kept| kept.models))
            .unwrap_or_default();
        let models = favourites(service, wanted, listed.as_deref());
        if models.is_empty() {
            return Err(CoreError::Invalid("choose at least one model"));
        }
        let provider = Provider {
            id: id.clone(),
            name: service.name.to_owned(),
            address: inner.address_of(service),
            key: None,
            models,
            chat_only: false,
        };
        inner.store.put_provider(provider, sealed).await?;
        if let Some(listed) = listed {
            inner.engines.catalog.set_service(service.id, listed);
        }
        inner.engines.discard_service(service.id).await;
        inner.tell(Event::Workspace);
        Ok(Ok(()))
    }

    /// Every model of a linked service, as it says now. Those the person chose that it no longer
    /// has leave their list.
    ///
    /// # Errors
    ///
    /// Fails when the service is not linked. What is wrong with it is in the answer.
    pub async fn ai_models(
        &self,
        service: &'static ReadyAi,
    ) -> Result<Result<Arc<[CatalogueModel]>, ServiceProblem>, CoreError> {
        let inner = &self.inner;
        let (provider, key) = inner.linked(service).await?;
        let listed = match inner.list_of(service, &key).await? {
            Ok(listed) => listed,
            Err(problem) => return Ok(Err(problem)),
        };
        inner
            .engines
            .catalog
            .set_service(service.id, Arc::clone(&listed));
        let models = favourites(service, provider.models.clone(), Some(&listed));
        if models != provider.models && !models.is_empty() {
            let changed = Provider {
                models,
                key: None,
                ..provider
            };
            inner.store.put_provider(changed, None).await?;
        }
        inner.tell(Event::Workspace);
        Ok(Ok(listed))
    }

    /// What is left in the account of a linked service, when it says.
    ///
    /// # Errors
    ///
    /// Fails when the service is not linked. What is wrong with it is in the answer.
    pub async fn ai_balance(
        &self,
        service: &'static ReadyAi,
    ) -> Result<Result<Option<Balance>, ServiceProblem>, CoreError> {
        let (_, key) = self.inner.linked(service).await?;
        self.inner.balance_of(service, &key).await
    }

    /// What the models of a service were said to be, when they were asked.
    #[must_use]
    pub fn listed_ai(&self, id: &str) -> Option<Arc<[CatalogueModel]>> {
        self.inner.engines.catalog.service(id)
    }
}

impl Inner {
    fn address_of(&self, service: &ReadyAi) -> String {
        // The stand-in of a test serves each one under its name.
        match (&self.ai_site, service.id) {
            (Some(site), "openrouter") => format!("{site}/openrouter/api/v1"),
            (Some(site), id) => format!("{site}/{id}"),
            (None, _) => service.api.to_owned(),
        }
    }

    fn api_of(&self, service: &ReadyAi) -> Result<Address, CoreError> {
        Address::parse(&self.address_of(service))
            .map_err(|_| CoreError::Invalid("this address cannot be used"))
    }

    async fn ai_provider(&self, id: &ProviderId) -> Result<Option<Provider>, CoreError> {
        let providers = self.store.providers().await?;
        Ok(providers.into_iter().find(|one| one.id == *id))
    }

    /// A linked service and its key.
    async fn linked(&self, service: &ReadyAi) -> Result<(Provider, Secret), CoreError> {
        let id = service
            .id
            .parse()
            .map_err(|_| CoreError::Invalid("no such service"))?;
        let provider = self.ai_provider(&id).await?;
        let provider = provider.ok_or(CoreError::Invalid("this service is not linked"))?;
        let key = self.unsealed(&key_id(&id), provider.key.as_ref());
        let key = key.ok_or(CoreError::Invalid("this service is not linked"))?;
        Ok((provider, key))
    }

    async fn list_of(
        &self,
        service: &ReadyAi,
        key: &Secret,
    ) -> Result<Result<Arc<[CatalogueModel]>, ServiceProblem>, CoreError> {
        let api = self.api_of(service)?;
        let http = &self.connectors.http;
        let listed = match service.id {
            "openrouter" => openrouter_models(http, &api, key.expose()).await,
            _ => deepseek_models(http, &api, key.expose()).await,
        };
        Ok(listed.map(Arc::from))
    }

    async fn balance_of(
        &self,
        service: &ReadyAi,
        key: &Secret,
    ) -> Result<Result<Option<Balance>, ServiceProblem>, CoreError> {
        let api = self.api_of(service)?;
        let http = &self.connectors.http;
        Ok(match service.id {
            "openrouter" => openrouter_balance(http, &api, key.expose()).await,
            _ => deepseek_balance(http, &api, key.expose()).await,
        })
    }

    /// Asks the linked services for their models, where they were not asked yet.
    pub(crate) async fn learn_ais(&self) {
        for service in &READY_AIS {
            if self.engines.catalog.service(service.id).is_some() {
                continue;
            }
            // One that is not linked has nothing to ask.
            let Ok((_, key)) = self.linked(service).await else {
                continue;
            };
            match self.list_of(service, &key).await {
                Ok(Ok(listed)) => {
                    self.engines.catalog.set_service(service.id, listed);
                    self.tell(Event::Workspace);
                }
                Ok(Err(problem)) => {
                    tracing::debug!(?problem, service = service.id, "no list of models");
                }
                Err(error) => crate::log("could not ask a service for its models", &error),
            }
        }
    }
}

/// OpenRouter sends the browser back to an encrypted address, or to the machine it is on.
fn comes_back(origin: &str) -> bool {
    if origin.starts_with("https://") {
        return true;
    }
    let host = origin.strip_prefix("http://").map(|rest| {
        let rest = rest.split('/').next().unwrap_or_default();
        rest.rsplit_once(':').map_or(rest, |(host, _)| host)
    });
    matches!(host, Some("localhost" | "127.0.0.1"))
}

/// Which of the wanted the service has; when it has none of them, ours, and failing that the
/// first it says. What it was not asked about stays as wanted.
fn favourites(
    service: &ReadyAi,
    wanted: Vec<String>,
    listed: Option<&[CatalogueModel]>,
) -> Vec<String> {
    let Some(listed) = listed.filter(|listed| !listed.is_empty()) else {
        return if wanted.is_empty() {
            service
                .favourites
                .iter()
                .map(|&one| one.to_owned())
                .collect()
        } else {
            wanted
        };
    };
    let has = |id: &str| listed.iter().any(|one| one.id == id);
    let mut models: Vec<String> = wanted.into_iter().filter(|id| has(id)).collect();
    if models.is_empty() {
        let ours = service.favourites.iter().filter(|id| has(id));
        models = ours.map(|&one| one.to_owned()).collect();
    }
    if models.is_empty() {
        models.extend(listed.first().map(|one| one.id.clone()));
    }
    models.dedup();
    models
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A code sent to an address of the network in plain text would be read on the way.
    #[test]
    fn a_yes_comes_back_only_where_openrouter_sends_it() {
        for origin in [
            "https://casa.exemplo.com",
            "http://localhost:8787",
            "http://127.0.0.1:8787",
        ] {
            assert!(comes_back(origin), "{origin}");
        }
        for origin in [
            "http://192.168.0.9:8787",
            "http://localhost.exemplo.com",
            "ftp://localhost",
        ] {
            assert!(!comes_back(origin), "{origin}");
        }
    }

    #[test]
    fn a_page_of_a_yes_is_used_once() {
        let entries = AiEntries::default();
        entries.keep("a".to_owned(), "verifier".to_owned());
        assert_eq!(entries.take("b"), None);
        assert_eq!(entries.take("a").as_deref(), Some("verifier"));
        assert_eq!(entries.take("a"), None);
    }
}
