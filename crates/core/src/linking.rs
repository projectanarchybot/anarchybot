//! Linking a service of the store: whose account it is, and what each bot may do with it.

use anarchy_store::{
    AgentId, BrowserId, Connector, ConnectorError, ConnectorId, PersonId, ServiceLevel, StoreError,
};

use crate::{
    Core, CoreError, Event, Inner,
    catalogue::{Enters, Listing, Service},
    connectors::Whose,
    google::MICROSOFT_MAIL,
    registrations::Provider,
    signin::SignInStep,
};

const OF_A_PERSON: &str = "an account of an app is a person's own";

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
    /// It is linked at the computer of the server, and this browser is on another device.
    AtTheComputer,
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
        // Not a service of the store: it is only the e-mail of an account of Microsoft.
        if key == MICROSOFT_MAIL {
            if house {
                return Err(CoreError::Invalid(OF_A_PERSON));
            }
            return self.link_microsoft_mail(by.person, browser, origin).await;
        }
        let table = self.inner.catalogue.now();
        let service = table.service(key).ok_or(StoreError::NotFound("service"))?;
        match service.enters {
            Enters::Browser | Enters::Open => {}
            Enters::App if house => return Err(CoreError::Invalid(OF_A_PERSON)),
            Enters::App => {
                return self
                    .link_google_app(service, by.person, browser, origin)
                    .await;
            }
            Enters::Key => return Err(CoreError::Invalid("this service takes a key")),
            Enters::Parts | Enters::Chat | Enters::Vault | Enters::Local => {
                return Err(CoreError::Invalid("this service is not linked so"));
            }
        }
        // Nothing is made before what the service asks to be registered is there.
        if let Some(provider) = service.registration.as_deref().and_then(Provider::parse)
            && let Some(provider) = provider.entry()
        {
            self.inner.door(provider).await?;
        }
        let owner = (!house).then(|| by.person.clone());
        let connectors = self.inner.store.connectors().await?;
        let found = connectors.iter().find(|one| {
            let of = table.of(one.service.as_deref(), &one.address);
            one.owner == owner && of.is_some_and(|of| of.key == service.key)
        });
        let address = self.inner.address_of(service);
        let id = match found {
            Some(one) => {
                by.check(one)?;
                // The person asked to enter: only now does an account leave its old address.
                let moves = one.service.is_some() && one.address != address;
                if moves || !one.on {
                    let whose = Whose::default();
                    let address = if moves { address } else { &one.address };
                    self.keep_connector(one.id.clone(), &one.name, address, None, whose)
                        .await?;
                }
                one.id.clone()
            }
            None => {
                if service.listing != Listing::Checked {
                    return Err(CoreError::Invalid("this service is not offered now"));
                }
                let id = ConnectorId::random();
                let name = free_name(&connectors, owner.as_ref(), service);
                let whose = Whose {
                    owner,
                    service: Some(service.key.clone()),
                };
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
            Ok(LinkOutcome::Unwelcome | LinkOutcome::AtTheComputer) | Err(_) if made => {
                self.drop_connector(id).await?
            }
            _ => {}
        }
        if let Ok(LinkOutcome::Ready { id }) = &linked {
            self.inner.service_linked(id).await;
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
                    SignInStep::AtTheComputer => LinkOutcome::AtTheComputer,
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
        let bots: Vec<AgentId> = levels.iter().map(|(bot, _)| bot.clone()).collect();
        self.inner.check_bots(by.person, &bots).await?;
        self.inner.store.set_levels(id, levels).await?;
        self.inner.tell(Event::Connectors);
        self.inner.tell(Event::Workspace);
        Ok(())
    }
}

impl Inner {
    /// Where an account of a service is to lead. A test takes every service for one of this
    /// machine, but not one that a list moved.
    pub(crate) fn address_of<'a>(&'a self, service: &'a Service) -> &'a str {
        match &self.store_address {
            Some(tested) if service.moved_from.is_none() => tested,
            _ => &service.address,
        }
    }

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
