//! The models each tool says it has, for the account in use of it, and how hard each may be asked
//! to think. A list is kept while the server runs and asked again when the tool or the account
//! changes.

use std::{
    collections::HashMap,
    env,
    sync::{Arc, PoisonError, RwLock},
    time::Duration,
};

use anarchy_engine::{EngineError, ModelOffer, claude};
use anarchy_store::{AccountId, Engine, Profile, model_of};
use anarchy_tools::CatalogueModel;
use tokio::{sync::Notify, time::timeout};

use crate::{
    Core, Event, Inner,
    effort::{LOWEST, fitted, is_mode},
    engines::Access,
};

/// The names Claude Code accepts for its models, shown until it says which it has.
pub(crate) const CLAUDE_MODELS: [&str; 3] = ["opus", "sonnet", "haiku"];
/// How long a tool has to tell of its models.
const LOOK: Duration = Duration::from_secs(30);
/// The tools that have accounts, each with a list.
const TOOLS: [Engine; 2] = [Engine::Claude, Engine::Codex];

/// What can be chosen for an agent, besides the models of the services.
#[derive(Debug, Clone, PartialEq)]
pub struct Models {
    /// Those of today, by the names bots keep.
    pub claude: Vec<String>,
    pub codex: Vec<String>,
    pub offers: Offers,
    /// What the services known by themselves said of their models, by the id of the service.
    services: HashMap<String, Arc<[CatalogueModel]>>,
}

impl Models {
    /// What is said of the models of a service that a bot may be given: only of these, never the
    /// whole list, which is long.
    #[must_use]
    pub fn service_offers(&self, id: &str, models: &[String]) -> Vec<ModelOffer> {
        let listed = self.services.get(id);
        listed.map_or_else(Vec::new, |listed| {
            models
                .iter()
                .filter_map(|model| listed.iter().find(|one| one.id == *model))
                .map(|one| offer_of(id, one))
                .collect()
        })
    }
}

/// A model of a service as bots keep it, `@service:model`.
fn offer_of(service: &str, model: &CatalogueModel) -> ModelOffer {
    ModelOffer {
        id: format!("@{service}:{}", model.id),
        name: model.name.clone(),
        older: false,
        efforts: model.efforts.clone(),
        default_effort: model.default_effort.clone(),
    }
}

/// All the tools said of their models, the older ones among them.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Offers {
    pub claude: Arc<[ModelOffer]>,
    pub codex: Arc<[ModelOffer]>,
}

impl Models {
    /// The level a bot is at as the screen says it: the one it keeps, or else that of its model.
    /// Nothing where the model is not known to take any.
    #[must_use]
    pub fn level_of(&self, engine: Engine, model: &str, kept: Option<&str>) -> Option<String> {
        let offer = match model_of(model) {
            (Some(service), name) => {
                let listed = self.services.get(service.as_str())?;
                offer_of(service.as_str(), listed.iter().find(|one| one.id == name)?)
            }
            (None, _) => {
                let list = match engine {
                    Engine::Claude => &self.offers.claude,
                    Engine::Codex => &self.offers.codex,
                    Engine::Acp => return None,
                };
                list.iter().find(|one| one.id == model)?.clone()
            }
        };
        if offer.efforts.is_empty() {
            return None;
        }
        kept.and_then(|kept| fitted(kept, &offer.efforts))
            .or_else(|| offer.default_effort.clone())
    }
}

/// What the tools told of their models.
#[derive(Debug, Default)]
pub(crate) struct Catalog {
    /// Of the account in use of each of [`TOOLS`].
    lists: RwLock<[Option<Listed>; 2]>,
    /// Of the services of models known by themselves, by the id of the service.
    services: RwLock<HashMap<String, Arc<[CatalogueModel]>>>,
    /// Told when a list is to be asked again.
    stale: Notify,
}

#[derive(Debug, Clone)]
struct Listed {
    account: AccountId,
    models: Arc<[ModelOffer]>,
}

impl Catalog {
    fn read<R>(&self, engine: Engine, look: impl FnOnce(Option<&Listed>) -> R) -> R {
        // What is kept under this lock is whole at every moment.
        let lists = self.lists.read().unwrap_or_else(PoisonError::into_inner);
        let slot = TOOLS.iter().position(|one| *one == engine);
        look(slot.and_then(|slot| lists[slot].as_ref()))
    }

    fn write(&self, engine: Engine, listed: Option<Listed>) {
        let mut lists = self.lists.write().unwrap_or_else(PoisonError::into_inner);
        if let Some(slot) = TOOLS.iter().position(|one| *one == engine) {
            lists[slot] = listed;
        }
    }

    pub(crate) fn service(&self, id: &str) -> Option<Arc<[CatalogueModel]>> {
        let services = self.services.read().unwrap_or_else(PoisonError::into_inner);
        services.get(id).cloned()
    }

    pub(crate) fn set_service(&self, id: &str, models: Arc<[CatalogueModel]>) {
        let mut services = self
            .services
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        services.insert(id.to_owned(), models);
    }

    /// What a service says of the model a bot keeps as `@service:model`.
    pub(crate) fn of_service(&self, model: &str) -> Option<CatalogueModel> {
        let (Some(service), model) = model_of(model) else {
            return None;
        };
        let listed = self.service(service.as_str())?;
        listed.iter().find(|one| one.id == model).cloned()
    }

    pub(crate) fn offers(&self, engine: Engine) -> Arc<[ModelOffer]> {
        self.read(engine, |listed| {
            listed.map(|listed| Arc::clone(&listed.models))
        })
        .unwrap_or_default()
    }

    pub(crate) fn offer(&self, engine: Engine, model: &str) -> Option<ModelOffer> {
        if let (Some(service), _) = model_of(model) {
            let found = self.of_service(model)?;
            return Some(offer_of(service.as_str(), &found));
        }
        self.offers(engine)
            .iter()
            .find(|one| one.id == model)
            .cloned()
    }

    /// The names of every model Codex has, when it is known which.
    pub(crate) fn codex_ids(&self) -> Option<Vec<String>> {
        let offers = self.offers(Engine::Codex);
        (!offers.is_empty()).then(|| offers.iter().map(|one| one.id.clone()).collect())
    }

    /// Drops what an engine said, so that it is asked again.
    pub(crate) fn forget(&self, engine: Engine) {
        self.write(engine, None);
        self.stale.notify_one();
    }

    /// What stays of a level kept by a bot of this model: see [`fitted`]. A model the tool did
    /// not tell of keeps it, and those of services and of other tools take none.
    pub(crate) fn kept_by(
        &self,
        engine: Engine,
        model: &str,
        kept: Option<&str>,
    ) -> Option<String> {
        let kept = kept?;
        match self.offer(engine, model) {
            Some(offer) => fitted(kept, &offer.efforts),
            // A service of the person says nothing of its models, which take none.
            None => (!model.starts_with('@')).then(|| kept.to_owned()),
        }
    }

    /// The level a tool is asked to think at for this bot. One saved for a service of models or
    /// another tool goes as it is, which is what was done before.
    pub(crate) fn level_of(&self, profile: &Profile) -> Option<String> {
        let kept = profile.effort.as_deref()?;
        match self.offer(profile.engine, &profile.model) {
            Some(offer) => fitted(kept, &offer.efforts),
            None => Some(kept.to_owned()),
        }
    }

    /// The least a model takes, for a call.
    pub(crate) fn lowest(&self, profile: &Profile) -> String {
        self.offer(profile.engine, &profile.model)
            .and_then(|offer| offer.efforts.into_iter().find(|level| !is_mode(level)))
            .unwrap_or_else(|| LOWEST.to_owned())
    }
}

impl Inner {
    /// Asks the tool in use of `engine` which models it has, unless it already said so for the
    /// account in use. When it cannot, the list stays as it was.
    pub(crate) async fn learn_models(&self, engine: Engine) {
        let account = match self.store.chosen_account(engine).await {
            Ok(account) => account,
            Err(error) => {
                crate::log("could not read the account in use", &error);
                return;
            }
        };
        let catalog = &self.engines.catalog;
        let known = catalog.read(engine, |listed| {
            listed.is_some_and(|listed| listed.account == account.id)
        });
        let off = self.store.turned_off().await.unwrap_or_default();
        if known || off.contains(account.id.as_str()) {
            return;
        }
        let access = self.account_access(&account);
        match timeout(LOOK, self.ask_models(&access)).await {
            Ok(Ok(models)) => {
                let account = account.id;
                let models = models.into();
                catalog.write(engine, Some(Listed { account, models }));
                self.tell(Event::Workspace);
            }
            Ok(Err(error)) => tracing::debug!(%error, ?engine, "a tool did not tell its models"),
            Err(_) => tracing::debug!(?engine, "a tool took too long to tell its models"),
        }
    }

    async fn ask_models(&self, access: &Access) -> Result<Vec<ModelOffer>, EngineError> {
        match access.engine {
            Engine::Claude => {
                self.engines
                    .prepare(access)
                    .map_err(|error| self.engines.not_started(access.engine, error))?;
                let folder = env::temp_dir();
                let launch = self
                    .engines
                    .claude_launch(access, &folder.to_string_lossy());
                claude::account_models(&launch, LOOK).await
            }
            Engine::Codex => self.engines.codex(access).await?.models().await,
            // No account is of the other tools.
            Engine::Acp => Ok(Vec::new()),
        }
    }
}

impl Core {
    /// Asks every tool with accounts which models it has, where it did not say yet.
    pub async fn learn_models(&self) {
        for engine in TOOLS {
            self.inner.learn_models(engine).await;
        }
        self.inner.learn_ais().await;
    }

    /// Keeps the lists of models as the tools and the accounts change. It does not end.
    pub async fn keep_models_current(&self) {
        loop {
            self.learn_models().await;
            self.inner.engines.catalog.stale.notified().await;
        }
    }

    #[must_use]
    pub fn models(&self) -> Models {
        let catalog = &self.inner.engines.catalog;
        let today = |offers: &[ModelOffer]| {
            let ids = offers.iter().filter(|one| !one.older);
            ids.map(|one| one.id.clone()).collect::<Vec<_>>()
        };
        let services = crate::READY_AIS
            .iter()
            .filter_map(|service| {
                let listed = catalog.service(service.id)?;
                Some((service.id.to_owned(), listed))
            })
            .collect();
        let offers = Offers {
            claude: catalog.offers(Engine::Claude),
            codex: catalog.offers(Engine::Codex),
        };
        let mut claude = today(&offers.claude);
        if claude.is_empty() {
            claude = CLAUDE_MODELS.map(str::to_owned).into();
        }
        Models {
            claude,
            codex: today(&offers.codex),
            offers,
            services,
        }
    }
}
