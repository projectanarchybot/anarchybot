//! "Entrar com": our one registration at a provider, reached through the service of accounts. This
//! program never holds the secret of it: what needs the secret is asked of the service.

use std::{fmt, future::Future, pin::Pin};

use anarchy_line::{
    entry::{Grant, Offers, Provider, Tokens},
    telegram::{Begun, Made},
};
use anarchy_tools::{Address, Client, Granted, Oauth, OauthError};

use crate::{Core, CoreError, Event, Inner, logins::Login, registrations};

/// The service of accounts as far as signing in goes. The server gives it, and a test a pretended
/// one.
pub trait CentralEntry: fmt::Debug + Send + Sync {
    /// What it signs in to, as last heard. None while this server is of no account.
    fn offers(&self) -> Option<Offers>;
    /// Whether it did not answer the last time it was asked.
    fn down(&self) -> bool;
    /// A state signed by this server, which brings a browser back to `back`.
    fn state(&self, back: &str) -> Option<String>;
    /// Asks what only the secret of our registration does. None answers a revoke.
    fn ask(&self, provider: Provider, grant: Grant) -> Asking<'_>;
    /// Asks for a link that takes a person to make their bot of Telegram.
    fn bot_begin(&self, name: String, language: String) -> Answering<'_, Begun>;
    /// The bot made by the link of `code`, once it is made. [`OauthError::Refused`] when the link
    /// is over.
    fn bot_collect(&self, code: String) -> Answering<'_, Option<Made>>;
}

pub type Answering<'a, T> = Pin<Box<dyn Future<Output = Result<T, OauthError>> + Send + 'a>>;
pub type Asking<'a> = Answering<'a, Option<Tokens>>;

/// What the screens are told of it.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct EntryOffers {
    /// The providers a person enters with nothing registered in this server.
    pub providers: Vec<Provider>,
    pub down: bool,
}

/// Where a sign-in goes: with which client, and whether through our service.
pub(crate) struct Door {
    pub(crate) client: Client,
    pub(crate) server: anarchy_tools::AuthServer,
    pub(crate) central: Option<Provider>,
}

fn granted(tokens: Tokens) -> Granted {
    Granted {
        access: tokens.access,
        refresh: tokens.refresh,
        expires_in: tokens.expires_in,
        id_token: tokens.id_token,
    }
}

/// What the house may have registered itself at this provider.
fn of_the_house(provider: Provider) -> Option<registrations::Provider> {
    match provider {
        Provider::Google => Some(registrations::Provider::Google),
        Provider::Github => Some(registrations::Provider::Github),
        Provider::Slack => Some(registrations::Provider::Slack),
        Provider::Microsoft => None,
    }
}

impl Inner {
    /// The id of our registration at a provider, when it may be entered with now.
    fn central_client(&self, provider: Provider) -> Option<String> {
        let offers = self.central.as_ref()?.offers()?;
        let found = offers.providers.into_iter();
        found
            .filter(|one| one.provider == provider)
            .map(|one| one.client)
            .next()
    }

    /// Whether a person may enter this provider: with a registration of the house or with ours.
    pub(crate) async fn can_enter(
        &self,
        provider: registrations::Provider,
    ) -> Result<bool, CoreError> {
        if self.registered(provider, None).await?.is_some() {
            return Ok(true);
        }
        let ours = provider.entry();
        Ok(ours.is_some_and(|ours| self.central_client(ours).is_some()))
    }

    /// The registration the house made comes first: whoever runs the server chose it.
    pub(crate) async fn door(&self, provider: Provider) -> Result<Door, CoreError> {
        let mut server = self.server_of(provider)?;
        if let Some(own) = of_the_house(provider)
            && self.registered(own, None).await?.is_some()
        {
            let client = self.registered_client(own).await?;
            return Ok(Door {
                client,
                server,
                central: None,
            });
        }
        let id = self.central_client(provider);
        let id = id.ok_or(CoreError::Invalid("the registration is missing"))?;
        // Only our own sign-ins are taken back, each where the provider documents it.
        server.revocation_endpoint = self.revocation_of(provider);
        Ok(Door {
            client: Client { id, secret: None },
            server,
            central: Some(provider),
        })
    }

    /// The address of our service and the state of a sign-in that goes out through it, instead of
    /// the ones of this server.
    pub(crate) fn through_the_service(&self, back: &str) -> Result<(String, String), CoreError> {
        let central = self.central.as_ref().ok_or(CoreError::Offline)?;
        let offers = central.offers().ok_or(CoreError::Offline)?;
        let state = central.state(back).ok_or(CoreError::Offline)?;
        Ok((offers.redirect, state))
    }

    async fn asked(&self, provider: Provider, grant: Grant) -> Result<Option<Tokens>, OauthError> {
        // Out of any account for now: what is linked waits, and is not ended by it.
        let central = self.central.as_ref().ok_or(OauthError::Unreachable)?;
        central.ask(provider, grant).await
    }

    /// Changes the code a browser came back with for tokens.
    pub(crate) async fn code_exchanged(
        &self,
        login: &Login,
        code: &str,
        verifier: &str,
        redirect: &str,
    ) -> Result<Granted, CoreError> {
        let through = login.central.filter(|provider| !provider.is_direct());
        let answer = match through {
            Some(provider) => {
                let grant = Grant::Code {
                    code: code.to_owned(),
                    verifier: verifier.to_owned(),
                };
                let tokens = self.asked(provider, grant).await;
                tokens.and_then(|tokens| tokens.map(granted).ok_or(OauthError::Unreadable))
            }
            None => {
                let address = crate::connectors::address(&login.address)?;
                let oauth = Oauth::new(self.connectors.guarded.clone(), address);
                let exchange = oauth.exchange(
                    &login.server,
                    &login.client,
                    code,
                    verifier,
                    redirect,
                    &login.resource,
                );
                exchange.await
            }
        };
        answer.map_err(crate::signin::failed)
    }

    /// New tokens for a refresh token.
    pub(crate) async fn refreshed(
        &self,
        login: &Login,
        address: Address,
        refresh: &str,
    ) -> Result<Granted, OauthError> {
        match login.central.filter(|provider| !provider.is_direct()) {
            Some(provider) => {
                let grant = Grant::Refresh {
                    token: refresh.to_owned(),
                };
                let tokens = self.asked(provider, grant).await?;
                tokens.map(granted).ok_or(OauthError::Unreadable)
            }
            None => {
                let oauth = Oauth::new(self.connectors.guarded.clone(), address);
                oauth
                    .refresh(&login.server, &login.client, refresh, &login.resource)
                    .await
            }
        }
    }

    /// Takes back a token that only the secret of our registration takes back: one of GitHub.
    /// False when this login is taken back where every other is.
    pub(crate) async fn revoked_by_the_service(
        &self,
        login: &Login,
        access: &str,
    ) -> Result<bool, OauthError> {
        if login.central != Some(Provider::Github) {
            return Ok(false);
        }
        let grant = Grant::Revoke {
            token: access.to_owned(),
        };
        self.asked(Provider::Github, grant).await?;
        Ok(true)
    }
}

impl Core {
    /// Has the screens told again of what may be entered.
    pub fn entry_changed(&self) {
        self.inner.tell(Event::Connectors);
    }

    /// What a person enters with no registration of this server.
    #[must_use]
    pub fn entry_offers(&self) -> EntryOffers {
        let Some(central) = &self.inner.central else {
            return EntryOffers::default();
        };
        let offered = central.offers().map(|offers| offers.providers);
        EntryOffers {
            providers: offered
                .into_iter()
                .flatten()
                .map(|one| one.provider)
                .collect(),
            down: central.down(),
        }
    }
}
