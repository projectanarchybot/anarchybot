//! Services of models that speak the protocol of OpenAI, on the person's machine or elsewhere.

use anarchy_store::{Provider, ProviderId};
use anarchy_tools::{Address, ServiceProblem, check_service, text::is_hidden, usable_model};

use crate::{Core, CoreError, Event, LONGEST_NAME, accounts::usable_key, vault::Secret};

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
        let name = name.trim().to_owned();
        if !(1..=LONGEST_NAME).contains(&name.chars().count()) || name.contains(is_hidden) {
            return Err(CoreError::Invalid("this name cannot be used"));
        }
        let address = address.trim().to_owned();
        if !may_be_called(&address).await {
            return Err(CoreError::Invalid("this address cannot be used"));
        }
        models.retain(|model| usable_model(model));
        models.dedup();
        if models.is_empty() {
            return Err(CoreError::Invalid("choose at least one model"));
        }
        let providers = inner.store.providers().await?;
        let moved = providers
            .iter()
            .any(|one| one.id == id && one.address != address);
        let key = match key {
            Some(key) if !key.expose().is_empty() => {
                usable_key(&key)?;
                Some(Some(inner.accounts.vault()?.seal(&key_id(&id), &key)?))
            }
            Some(_) => Some(None),
            None => moved.then_some(None),
        };
        let provider = Provider {
            id: id.clone(),
            name,
            address,
            key: None,
            models,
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
        let inner = &self.inner;
        let address = address.trim();
        if !may_be_called(address).await {
            return Ok(Err(ProviderProblem::Address));
        }
        let Ok(parsed) = Address::parse(address) else {
            return Ok(Err(ProviderProblem::Address));
        };
        let key = match (key.filter(|key| !key.expose().is_empty()), id) {
            (Some(key), _) => Some(key),
            (None, Some(id)) => {
                let providers = inner.store.providers().await?;
                providers
                    .into_iter()
                    .find(|one| one.id == id && one.address == address)
                    .and_then(|one| inner.unsealed(&key_id(&id), one.key.as_ref()))
            }
            (None, None) => None,
        };
        let key = key.as_ref().map(Secret::expose);
        let checked = check_service(&inner.connectors.http, &parsed, key).await;
        Ok(match checked {
            Ok(models) if models.is_empty() => Err(ProviderProblem::NoModels),
            Ok(models) => Ok(models),
            Err(problem) => Err(ProviderProblem::Service(problem)),
        })
    }
}

/// Whether the conversation and a key may be sent there: `https`, or `http` on this machine or a
/// private network, and never the address where a cloud gives out its credentials.
async fn may_be_called(address: &str) -> bool {
    match Address::parse(address) {
        Ok(address) => {
            address.may_carry_a_key()
                && !address.is_metadata()
                && !address.resolves_to_metadata().await
        }
        Err(_) => false,
    }
}

/// What the key of a service is sealed under.
pub(crate) fn key_id(id: &ProviderId) -> String {
    format!("provider:{id}")
}
