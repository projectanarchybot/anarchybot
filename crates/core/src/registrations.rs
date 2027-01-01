//! What a service asks to be registered before anyone uses it, typed once: the client of the house
//! at Google, GitHub or Slack, the bot of a chat service, the access of a person to their password
//! vault. Every part of it is kept sealed, and none of it is given back to a screen or a bot.

use std::collections::BTreeMap;

use anarchy_line::entry::Provider as Entry;
use anarchy_store::{AgentId, Language, NoticeWay, PersonId, Registration};
use anarchy_tools::{AuthServer, ChatError, Client, Discord, Slack, VaultError};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::{Changer, Core, CoreError, Event, Inner, catalogue::Service, vault::Secret};

/// The most one value of a registration may have.
const LONGEST_VALUE: usize = 4_000;

pub(crate) const GOOGLE_ISSUER: &str = "https://accounts.google.com";

/// Google gives a lasting token only when asked so, and asks only for what is not yet given.
const GOOGLE_EXTRA: [(&str, &str); 3] = [
    ("access_type", "offline"),
    ("prompt", "consent"),
    ("include_granted_scopes", "true"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Provider {
    Google,
    Github,
    Slack,
    /// The bot people talk to on Slack, apart from the client that reads the account.
    SlackChat,
    Discord,
    Onepassword,
    Bitwarden,
    Protonpass,
}

impl Provider {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Google => "google",
            Self::Github => "github",
            Self::Slack => "slack",
            Self::SlackChat => "slackChat",
            Self::Discord => "discord",
            Self::Onepassword => "onepassword",
            Self::Bitwarden => "bitwarden",
            Self::Protonpass => "protonpass",
        }
    }

    /// Where our one registration stands in for the one of the house.
    pub(crate) fn entry(self) -> Option<Entry> {
        match self {
            Self::Google => Some(Entry::Google),
            Self::Github => Some(Entry::Github),
            Self::Slack => Some(Entry::Slack),
            _ => None,
        }
    }

    pub(crate) fn parse(text: &str) -> Option<Self> {
        [
            Self::Google,
            Self::Github,
            Self::Slack,
            Self::SlackChat,
            Self::Discord,
            Self::Onepassword,
            Self::Bitwarden,
            Self::Protonpass,
        ]
        .into_iter()
        .find(|one| one.as_str() == text)
    }

    /// The names of what is typed to register it.
    fn fields(self) -> &'static [&'static str] {
        match self {
            Self::Google | Self::Github | Self::Slack => &["clientId", "clientSecret"],
            Self::SlackChat => &["botToken", "appToken"],
            Self::Discord => &["botToken"],
            Self::Onepassword | Self::Protonpass => &["token"],
            Self::Bitwarden => &["clientId", "clientSecret", "password"],
        }
    }

    /// A password vault is a person's own, or the house's; the rest is always the house's.
    pub(crate) fn is_vault(self) -> bool {
        matches!(self, Self::Onepassword | Self::Bitwarden | Self::Protonpass)
    }

    /// The way of the notices that is this chat.
    pub(crate) fn chat_way(self) -> Option<NoticeWay> {
        match self {
            Self::SlackChat => Some(NoticeWay::Slack),
            Self::Discord => Some(NoticeWay::Discord),
            _ => None,
        }
    }
}

/// What was typed, by the names of the fields.
pub type Values = BTreeMap<String, Zeroizing<String>>;

/// One registration as a screen is told of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistrationStatus {
    pub provider: Provider,
    pub house: bool,
    /// The id of the client, the name of the bot or what the vault holds. Empty to who may not
    /// change it.
    pub shown: String,
    /// The bots that may use a password vault.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub agents: Vec<AgentId>,
}

/// What the person typed to register something.
#[derive(Debug)]
pub struct Registering {
    pub provider: Provider,
    pub values: BTreeMap<String, Secret>,
    /// The house's, where it may be one's own.
    pub house: bool,
    pub agents: Vec<AgentId>,
    /// The language of who connects a chat.
    pub language: Language,
}

/// Whose a registration is: the person's, for a vault of their own, or else the house's, which only
/// who runs the house changes.
fn owner_of(by: Changer<'_>, of_the_person: bool) -> Result<Option<PersonId>, CoreError> {
    let owner = of_the_person.then(|| by.person.clone());
    if owner.is_none() && !by.runs_house {
        return Err(CoreError::Invalid("only who runs the house registers it"));
    }
    Ok(owner)
}

/// What a registration is sealed under: one can never open as another.
fn sealed_as(provider: Provider, owner: Option<&PersonId>) -> String {
    let owner = owner.map(ToString::to_string).unwrap_or_default();
    format!("registration:{}:{owner}", provider.as_str())
}

fn chat_refused(error: ChatError) -> CoreError {
    match error {
        ChatError::Unreachable => CoreError::Offline,
        _ => CoreError::Invalid("the service did not take this token"),
    }
}

pub(crate) fn vault_refused(error: VaultError) -> CoreError {
    match error {
        VaultError::Missing => {
            CoreError::Invalid("the program of this vault could not be put on this computer")
        }
        VaultError::NoVault => CoreError::Invalid("there is no vault with this name"),
        VaultError::Unreachable => CoreError::Offline,
        VaultError::Refused => CoreError::Invalid("the vault did not take this access"),
        VaultError::Unreadable => {
            CoreError::Invalid("the program of the vault said nothing usable")
        }
    }
}

fn typed(provider: Provider, mut given: BTreeMap<String, Secret>) -> Result<Values, CoreError> {
    let mut values = Values::new();
    for name in provider.fields() {
        let value = given
            .remove(*name)
            .map(|one| one.expose().trim().to_owned());
        let value = Zeroizing::new(value.unwrap_or_default());
        // The password of an account is typed as a person writes it, spaces and accents included.
        let odd = |one: char| match *name {
            "password" => one.is_control(),
            _ => !one.is_ascii_graphic(),
        };
        if value.is_empty() || value.len() > LONGEST_VALUE || value.chars().any(odd) {
            return Err(CoreError::Invalid("this registration cannot be used"));
        }
        values.insert((*name).to_owned(), value);
    }
    Ok(values)
}

/// What a service says of where it signs in, where it documents it instead of saying it when
/// asked.
fn server(issuer: &str, authorize: String, token: String, secret_in_body: bool) -> AuthServer {
    AuthServer {
        issuer: issuer.to_owned(),
        authorization_endpoint: authorize,
        token_endpoint: token,
        registration_endpoint: None,
        revocation_endpoint: None,
        says_issuer: false,
        takes_metadata_documents: false,
        secret_in_body,
    }
}

impl Inner {
    /// Lets go of what stood on a registration that was put in or taken away.
    async fn registration_changed(&self, provider: Provider) -> Result<(), CoreError> {
        self.vaults.forget();
        if let Some(way) = provider.chat_way() {
            self.chat_replaced(way).await?;
        }
        self.tell(Event::Connectors);
        Ok(())
    }

    /// Where a person signs in at a provider, as it documents it.
    pub(crate) fn server_of(&self, provider: Entry) -> Result<AuthServer, CoreError> {
        Ok(match provider {
            Entry::Google => server(
                GOOGLE_ISSUER,
                format!("{}/o/oauth2/v2/auth", self.google.places.accounts),
                format!("{}/token", self.google.places.tokens),
                true,
            ),
            Entry::Microsoft => server(
                "https://login.microsoftonline.com/common/v2.0",
                format!("{}/authorize", self.microsoft.accounts),
                format!("{}/token", self.microsoft.accounts),
                true,
            ),
            Entry::Github => server(
                "https://github.com/login/oauth",
                self.at(provider, "https://github.com", "/login/oauth/authorize"),
                self.at(provider, "https://github.com", "/login/oauth/access_token"),
                true,
            ),
            Entry::Slack => server(
                "https://slack.com",
                self.at(provider, "https://slack.com", "/oauth/v2_user/authorize"),
                self.at(provider, "https://slack.com", "/api/oauth.v2.user.access"),
                false,
            ),
        })
    }

    /// Where a token of a sign-in by our registration is taken back by whoever holds it.
    pub(crate) fn revocation_of(&self, provider: Entry) -> Option<String> {
        match provider {
            Entry::Google => Some(format!("{}/revoke", self.google.places.tokens)),
            Entry::Slack => Some(self.at(provider, "https://slack.com", "/api/auth.revoke")),
            // Microsoft takes none back, and GitHub only with the secret.
            Entry::Microsoft | Entry::Github => None,
        }
    }

    /// A pretended service answers for every one, at the address of its connectors.
    fn at(&self, provider: Entry, real: &str, path: &str) -> String {
        match self.store_address.as_deref() {
            Some(address) => {
                let origin: Vec<_> = address.split('/').take(3).collect();
                format!("{}/{}{path}", origin.join("/"), provider.as_str())
            }
            None => format!("{real}{path}"),
        }
    }

    /// What a service takes besides the standard when it is asked to sign someone in.
    pub(crate) fn extra_asked(
        &self,
        service: Option<&Service>,
    ) -> &'static [(&'static str, &'static str)] {
        let google = service
            .and_then(|service| service.registration.as_deref())
            .is_some_and(|name| name == Provider::Google.as_str());
        if google { &GOOGLE_EXTRA } else { &[] }
    }

    /// The client the house registered at a service.
    pub(crate) async fn registered_client(&self, provider: Provider) -> Result<Client, CoreError> {
        let values = self.registered(provider, None).await?;
        let values = values.ok_or(CoreError::Invalid("the registration is missing"))?;
        let of = |name: &str| values.get(name).map(|value| value.to_string());
        Ok(Client {
            id: of("clientId").ok_or(CoreError::Crypto)?,
            secret: of("clientSecret"),
        })
    }

    /// What was registered for a provider, opened.
    pub(crate) async fn registered(
        &self,
        provider: Provider,
        owner: Option<&PersonId>,
    ) -> Result<Option<Values>, CoreError> {
        let kept = self
            .store
            .registration(provider.as_str(), owner.cloned())
            .await?;
        kept.map(|kept| self.registration_values(provider, &kept))
            .transpose()
    }

    pub(crate) fn registration_values(
        &self,
        provider: Provider,
        kept: &Registration,
    ) -> Result<Values, CoreError> {
        let id = sealed_as(provider, kept.owner.as_ref());
        let text = self.accounts.vault()?.unseal(&id, &kept.sealed)?;
        let values: BTreeMap<String, String> =
            serde_json::from_str(text.expose()).map_err(|_| CoreError::Crypto)?;
        Ok(values
            .into_iter()
            .map(|(name, value)| (name, Zeroizing::new(value)))
            .collect())
    }

    /// Tries what was typed where it can be tried, and returns what may be shown of it, adding what
    /// the service says of itself.
    async fn tried(
        &self,
        provider: Provider,
        owner: Option<&PersonId>,
        values: &mut Values,
    ) -> Result<String, CoreError> {
        let notices = &self.notices;
        match provider {
            Provider::Google | Provider::Github | Provider::Slack => {
                Ok(values["clientId"].to_string())
            }
            Provider::SlackChat => {
                let bot = Slack::new(
                    notices.http.clone(),
                    &notices.apis.slack,
                    &values["botToken"],
                );
                let (user, name) = bot
                    .map_err(chat_refused)?
                    .me()
                    .await
                    .map_err(chat_refused)?;
                let app = Slack::new(
                    notices.http.clone(),
                    &notices.apis.slack,
                    &values["appToken"],
                );
                app.map_err(chat_refused)?
                    .socket()
                    .await
                    .map_err(chat_refused)?;
                values.insert("botUser".to_owned(), Zeroizing::new(user));
                Ok(name)
            }
            Provider::Discord => {
                let bot = Discord::new(
                    notices.http.clone(),
                    &notices.apis.discord,
                    &values["botToken"],
                );
                let (user, name) = bot
                    .map_err(chat_refused)?
                    .me()
                    .await
                    .map_err(chat_refused)?;
                values.insert("botUser".to_owned(), Zeroizing::new(user));
                Ok(name)
            }
            Provider::Onepassword | Provider::Bitwarden | Provider::Protonpass => {
                let count = self.vault_count(provider, owner, values).await?;
                Ok(count.to_string())
            }
        }
    }
}

impl Core {
    /// Keeps what a service asks to be registered, once it was tried.
    ///
    /// # Errors
    ///
    /// Fails when `by` may not register it, something is missing or odd, or the service does not
    /// take it.
    pub async fn register(&self, by: Changer<'_>, new: Registering) -> Result<(), CoreError> {
        let inner = &self.inner;
        let Registering {
            provider,
            values,
            house,
            agents,
            language,
        } = new;
        let owner = owner_of(by, provider.is_vault() && !house)?;
        inner.check_bots(by.person, &agents).await?;
        // A token given whole is kept; without one, the program makes it once the person enters.
        let mut values = if provider == Provider::Protonpass && !values.contains_key("token") {
            inner.proton_values(by.person, values).await?
        } else {
            typed(provider, values)?
        };
        let shown = inner.tried(provider, owner.as_ref(), &mut values).await?;
        // What a chat says of ours is said in the language of who connected it.
        if provider.chat_way().is_some() {
            let language = match language {
                Language::En => "en",
                Language::Pt => "pt",
                Language::Es => "es",
            };
            values.insert("language".to_owned(), Zeroizing::new(language.to_owned()));
        }
        let plain: BTreeMap<&str, &str> = values
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        let text = serde_json::to_string(&plain).map_err(|_| CoreError::Crypto)?;
        let id = sealed_as(provider, owner.as_ref());
        let sealed = inner.accounts.vault()?.seal(&id, &Secret::new(text))?;
        inner
            .store
            .put_registration(Registration {
                provider: provider.as_str().to_owned(),
                owner,
                shown,
                agents: if provider.is_vault() {
                    agents
                } else {
                    Vec::new()
                },
                sealed,
            })
            .await?;
        inner.registration_changed(provider).await
    }

    /// Forgets a registration, and what only stood on it.
    ///
    /// # Errors
    ///
    /// Fails when `by` may not change it or the database cannot be written.
    pub async fn unregister(
        &self,
        by: Changer<'_>,
        provider: Provider,
        house: bool,
    ) -> Result<(), CoreError> {
        let owner = owner_of(by, provider.is_vault() && !house)?;
        let inner = &self.inner;
        inner
            .store
            .remove_registration(provider.as_str(), owner)
            .await?;
        inner.registration_changed(provider).await
    }

    /// Which bots use a password vault.
    ///
    /// # Errors
    ///
    /// Fails when `by` has no such vault, or names a bot they do not use.
    pub async fn set_vault_bots(
        &self,
        by: Changer<'_>,
        provider: Provider,
        house: bool,
        agents: Vec<AgentId>,
    ) -> Result<(), CoreError> {
        let owner = owner_of(by, !house)?;
        if !provider.is_vault() {
            return Err(anarchy_store::StoreError::NotFound("registration").into());
        }
        let inner = &self.inner;
        inner.check_bots(by.person, &agents).await?;
        let kept = inner.store.registration(provider.as_str(), owner).await?;
        let mut kept = kept.ok_or(anarchy_store::StoreError::NotFound("registration"))?;
        kept.agents = agents;
        inner.store.put_registration(kept).await?;
        // A login read for a bot that is out of it now is not filled.
        inner.vaults.forget();
        inner.tell(Event::Connectors);
        Ok(())
    }

    /// What is registered, as `person` may see it: what is the house's, and their own vault.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn registration_statuses(
        &self,
        person: &PersonId,
        runs_house: bool,
    ) -> Result<Vec<RegistrationStatus>, CoreError> {
        let kept = self.inner.store.registrations().await?;
        let visible = kept.into_iter().filter_map(|one| {
            let provider = Provider::parse(&one.provider)?;
            let theirs = one.owner.as_ref().is_none_or(|owner| owner == person);
            let changes = one.owner.is_some() || runs_house;
            theirs.then(|| RegistrationStatus {
                provider,
                house: one.owner.is_none(),
                shown: if changes { one.shown } else { String::new() },
                agents: if changes { one.agents } else { Vec::new() },
            })
        });
        Ok(visible.collect())
    }
}
