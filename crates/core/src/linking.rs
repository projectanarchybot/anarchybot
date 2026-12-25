//! Linking a service of the store: whose account it is, and what each bot may do with it.

use anarchy_store::{
    AgentId, BrowserId, Connector, ConnectorError, ConnectorId, PersonId, ServiceLevel, StoreError,
};

use crate::{
    Core, CoreError, Event, Inner,
    catalogue::{self, Enters, Service},
    connectors::Whose,
    registrations::Provider,
    signin::SignInStep,
};

/// What linking came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkOutcome {
    /// It answers: there is nowhere to go.
    Ready { id: ConnectorId },
    /// The person signs in at the service.
    Visit {
        id: ConnectorId,
        state: String,
        host: String,
    },
    /// The service only takes programs it knows, and this is not one of them.
    Unwelcome,
}

/// Which accounts some person may change: their own, and the house's when they run the house.
#[derive(Debug, Clone, Copy)]
pub struct Changer<'a> {
    pub person: &'a PersonId,
    pub runs_house: bool,
}

impl Changer<'_> {
    fn check(self, connector: &Connector) -> Result<(), CoreError> {
        match &connector.owner {
            Some(owner) if owner == self.person => Ok(()),
            // Nobody learns that somebody else linked something.
            Some(_) => Err(StoreError::NotFound("connector").into()),
            None if self.runs_house => Ok(()),
            None => Err(CoreError::Invalid(
                "only who runs the house changes its accounts",
            )),
        }
    }
}

impl Core {
    /// Which bots use each connector, and at what level.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn connector_bots(
        &self,
    ) -> Result<Vec<(ConnectorId, AgentId, Option<ServiceLevel>)>, CoreError> {
        Ok(self.inner.store.connector_bots().await?)
    }

    /// Links the account of a service of the store, the house's or `by`'s own, or signs in again
    /// to one already linked. Nothing is left of one that could not be linked.
    ///
    /// # Errors
    ///
    /// Fails when there is no such service, it takes a key, `by` may not make a house account,
    /// or it does not answer.
    pub async fn link_service(
        &self,
        key: &str,
        by: Changer<'_>,
        house: bool,
        browser: BrowserId,
        origin: &str,
    ) -> Result<LinkOutcome, CoreError> {
        if house && !by.runs_house {
            return Err(CoreError::Invalid(
                "only who runs the house makes a house account",
            ));
        }
        let service = catalogue::service(key).ok_or(StoreError::NotFound("service"))?;
        match service.enters {
            Enters::Browser | Enters::Open => {}
            Enters::App if house => {
                return Err(CoreError::Invalid("an account of an app is a person's own"));
            }
            Enters::App => {
                return self
                    .link_google_app(service, by.person, browser, origin)
                    .await;
            }
            Enters::Key => return Err(CoreError::Invalid("this service takes a key")),
            Enters::Parts | Enters::Chat | Enters::Vault => {
                return Err(CoreError::Invalid("this service is not linked so"));
            }
        }
        // Nothing is made before what the service asks to be registered is there.
        if let Some(provider) = service.registration.as_deref().and_then(Provider::parse) {
            self.inner.registered_client(provider).await?;
        }
        let owner = (!house).then(|| by.person.clone());
        let connectors = self.inner.store.connectors().await?;
        let found = connectors.iter().find(|one| {
            let of = catalogue::of(one.service.as_deref(), &one.address);
            one.owner == owner && of.is_some_and(|of| of.key == service.key)
        });
        let id = match found {
            Some(one) => {
                by.check(one)?;
                if !one.on {
                    let whose = Whose::default();
                    self.keep_connector(one.id.clone(), &one.name, &one.address, None, whose)
                        .await?;
                }
                one.id.clone()
            }
            None => {
                let id = ConnectorId::random();
                let name = free_name(&connectors, owner.as_ref(), service);
                let whose = Whose {
                    owner,
                    service: Some(service.key.clone()),
                };
                let tested = self.inner.store_address.as_deref();
                let address = tested.unwrap_or(&service.address);
                self.keep_connector(id.clone(), &name, address, None, whose)
                    .await?;
                id
            }
        };
        let made = found.is_none();
        let linked = self.enter(id.clone(), browser, origin).await;
        match &linked {
            Ok(LinkOutcome::Ready { .. } | LinkOutcome::Visit { .. }) if made => {
                self.give_to_assistant(id, by.person).await?;
            }
            Ok(LinkOutcome::Unwelcome) | Err(_) if made => self.drop_connector(id).await?,
            _ => {}
        }
        linked
    }

    /// Signs in to one that asks for it.
    async fn enter(
        &self,
        id: ConnectorId,
        browser: BrowserId,
        origin: &str,
    ) -> Result<LinkOutcome, CoreError> {
        let connector = self.inner.connector(&id).await?;
        match connector.error {
            None => Ok(LinkOutcome::Ready { id }),
            Some(ConnectorError::SignIn | ConnectorError::SignInAgain) => {
                Ok(match self.begin(connector, browser, origin, None).await? {
                    SignInStep::Visit { state, host } => LinkOutcome::Visit { id, state, host },
                    SignInStep::NeedsClient { .. } => LinkOutcome::Unwelcome,
                })
            }
            Some(ConnectorError::Refused) => Ok(LinkOutcome::Unwelcome),
            Some(ConnectorError::Offline) => Err(CoreError::Offline),
        }
    }

    /// A service just linked is of use at once: the assistant of who linked it asks before it
    /// changes anything there. The others are chosen on the page of the service.
    async fn give_to_assistant(&self, id: ConnectorId, person: &PersonId) -> Result<(), CoreError> {
        if let Some(bot) = self.inner.own_bot(person).await? {
            let levels = vec![(bot, Some(ServiceLevel::Asks))];
            self.inner.store.set_levels(id, levels).await?;
            self.inner.tell(Event::Workspace);
        }
        Ok(())
    }

    /// Unlinks: what was kept of the entry is erased, and taken back at the service when it can.
    ///
    /// # Errors
    ///
    /// Fails when there is no such account that `by` may change.
    pub async fn unlink_service(&self, id: ConnectorId, by: Changer<'_>) -> Result<(), CoreError> {
        by.check(&self.inner.connector(&id).await?)?;
        self.drop_connector(id).await?;
        self.inner.tell(Event::Workspace);
        Ok(())
    }

    /// What some bots may do with a linked app; none takes it from that bot.
    ///
    /// # Errors
    ///
    /// Fails when there is no such account that `by` may change, or a bot that `by` does not use.
    pub async fn set_service_levels(
        &self,
        id: ConnectorId,
        by: Changer<'_>,
        levels: Vec<(AgentId, Option<ServiceLevel>)>,
    ) -> Result<(), CoreError> {
        by.check(&self.inner.connector(&id).await?)?;
        let team = self.inner.team_of(Some(by.person.clone())).await?;
        let theirs = |bot: &AgentId| team.iter().any(|one| one.id == *bot && !one.removed);
        if !levels.iter().all(|(bot, _)| theirs(bot)) {
            return Err(StoreError::NotFound("agent").into());
        }
        self.inner.store.set_levels(id, levels).await?;
        self.inner.tell(Event::Connectors);
        self.inner.tell(Event::Workspace);
        Ok(())
    }
}

impl Inner {
    /// Takes the accounts of a person from here and, when it can, back at each service.
    pub(crate) async fn drop_accounts_of(&self, person: &PersonId) -> Result<(), CoreError> {
        let connectors = self.store.connectors().await?;
        let theirs = connectors
            .into_iter()
            .filter(|one| one.owner.as_ref() == Some(person));
        for connector in theirs {
            self.forget_login(&connector.id).await?;
            self.store.remove_connector(connector.id.clone()).await?;
            self.connectors.forget(&connector.id);
        }
        Ok(())
    }
}

/// The name of the service, or with a number when another of the same owner has it.
fn free_name(connectors: &[Connector], owner: Option<&PersonId>, service: &Service) -> String {
    let taken = |name: &str| {
        connectors
            .iter()
            .any(|one| one.owner.as_ref() == owner && one.name.eq_ignore_ascii_case(name))
    };
    let mut name = service.name.clone();
    let mut number = 1;
    while taken(&name) {
        number += 1;
        name = format!("{} {number}", service.name);
    }
    name
}
