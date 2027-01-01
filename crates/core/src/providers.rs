//! Services of models that speak the protocol of OpenAI, on the person's machine or elsewhere.

use anarchy_store::{Provider, ProviderId};
use anarchy_tools::{Address, Service, ServiceProblem, check_service, usable_model};

use crate::{Core, CoreError, Event, connectors::LONGEST_KEY, named, vault::Secret};

/// What is wrong with a service that was tried.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderProblem {
    /// The address cannot be used.
    Address,
    /// It lists no model, so they have to be typed.
    NoModels,
    Service(ServiceProblem),
}

impl Core {
    /// Every service, by name.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn providers(&self) -> Result<Vec<Provider>, CoreError> {
        Ok(self.inner.store.providers().await?)
    }

    /// Creates or changes a service. Without a key, keeps the one it has, unless the address
    /// changed: a key never goes to another place. An empty one removes it.
    ///
    /// # Errors
    ///
    /// Fails when the name, address, key or models cannot be used.
    pub async fn put_provider(
        &self,
        id: ProviderId,
        name: &str,
        address: &str,
        key: Option<Secret>,
        mut models: Vec<String>,
    ) -> Result<(), CoreError> {
        let inner = &self.inner;
        // Their address is ours to say: a key of theirs never goes to another one.
        if crate::ready_ai(id.as_str()).is_some() {
            return Err(CoreError::Invalid("this service is linked by itself"));
        }
        let name = named(name)?;
        let address = address.trim().to_owned();
        let Some(parsed) = may_be_called(&address).await else {
            return Err(CoreError::Invalid("this address cannot be used"));
        };
        models.retain(|model| usable_model(model));
        models.dedup();
        if models.is_empty() {
            return Err(CoreError::Invalid("choose at least one model"));
        }
        let providers = inner.store.providers().await?;
        let before = providers.iter().find(|one| one.id == id);
        let moved = before.is_some_and(|one| one.address != address);
        let tried = self
            .try_service(Some(&id), &address, &parsed, key.as_ref())
            .await?;
        // One that does not answer now keeps what was known of it.
        let chat_only = tried.map_or_else(
            |_| before.is_some_and(|one| !moved && one.chat_only),
            |service| service.chat_only,
        );
        let typed = inner
            .accounts
            .seal_typed(&key_id(&id), key.as_ref(), LONGEST_KEY)?;
        let key = typed.or_else(|| moved.then_some(None));
        let provider = Provider {
            id: id.clone(),
            name,
            address,
            key: None,
            models,
            chat_only,
        };
        inner.store.put_provider(provider, key).await?;
        inner.engines.discard_service(id.as_str()).await;
        inner.tell(Event::Workspace);
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_provider(&self, id: ProviderId) -> Result<(), CoreError> {
        let inner = &self.inner;
        inner.store.remove_provider(id.clone()).await?;
        inner.engines.discard_service(id.as_str()).await;
        let folder = inner.engines.folder_of(id.as_str());
        inner.engines.remove_folder(&folder)?;
        inner.tell(Event::Workspace);
        Ok(())
    }

    /// Tries a service, giving the models it lists. Without a key, the one kept for it is used,
    /// only at the address it was given for.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read. What is wrong with the service is in the answer.
    pub async fn test_provider(
        &self,
        id: Option<ProviderId>,
        address: &str,
        key: Option<Secret>,
    ) -> Result<Result<Vec<String>, ProviderProblem>, CoreError> {
        let address = address.trim();
        let Some(parsed) = may_be_called(address).await else {
            return Ok(Err(ProviderProblem::Address));
        };
        let tried = self
            .try_service(id.as_ref(), address, &parsed, key.as_ref())
            .await?;
        Ok(match tried {
            Ok(service) if service.models.is_empty() => Err(ProviderProblem::NoModels),
            Ok(service) => Ok(service.models),
            Err(problem) => Err(ProviderProblem::Service(problem)),
        })
    }

    /// Asks a service what it has, with the key typed or, at the address it was given for only,
    /// the one kept.
    async fn try_service(
        &self,
        id: Option<&ProviderId>,
        address: &str,
        parsed: &Address,
        key: Option<&Secret>,
    ) -> Result<Result<Service, ServiceProblem>, CoreError> {
        let inner = &self.inner;
        let kept = match (key.filter(|key| !key.expose().is_empty()), id) {
            (None, Some(id)) => {
                let providers = inner.store.providers().await?;
                providers
                    .into_iter()
                    .find(|one| one.id == *id && one.address == address)
                    .and_then(|one| inner.unsealed(&key_id(id), one.key.as_ref()))
            }
            _ => None,
        };
        let key = key.filter(|key| !key.expose().is_empty()).or(kept.as_ref());
        let key = key.map(Secret::expose);
        Ok(check_service(&inner.connectors.http, parsed, key).await)
    }
}

/// The address a conversation and a key may be sent to: `https`, or `http` on this machine or a
/// private network, and never the address where a cloud gives out its credentials.
async fn may_be_called(address: &str) -> Option<Address> {
    let address = Address::parse(address).ok()?;
    let may = address.may_carry_a_key()
        && !address.is_metadata()
        && !address.resolves_to_metadata().await;
    may.then_some(address)
}

/// What the key of a service is sealed under.
pub(crate) fn key_id(id: &ProviderId) -> String {
    format!("provider:{id}")
}
