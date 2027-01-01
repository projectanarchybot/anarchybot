//! The accounts of Google and Microsoft that are accounts of our apps: Gmail and Outlook for the
//! e-mail app and Google Agenda for the calendar. Each is the same entry as an account the app
//! already has, never a second one, and stands on a login of the person.

use std::sync::Arc;

use anarchy_line::entry::Provider;
use anarchy_store::{
    AppLogin, BrowserId, CalendarId, CalendarSource, ConnectorId, MailAccount, MailAccountId,
    MailServer, PersonId,
};
use anarchy_tools::{Address, Granted, OauthError, Protected, known_servers};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Serialize;
use tokio::sync::Mutex;

use crate::{
    Core, CoreError, Event, Inner, LinkOutcome,
    catalogue::Service,
    logins::{Login, Tokens},
    mail::signed_with,
    registrations::{self, GOOGLE_ISSUER},
    signin::{Leaving, RETURN_PATH, SignInStep, Target, failed},
    vault::Secret,
};

/// A token this close to its end is renewed before it is used.
const RENEW_BEFORE_MS: i64 = 60_000;

/// The service of the e-mail app for an account of Microsoft.
pub(crate) const MICROSOFT_MAIL: &str = "microsoft-mail";
/// Only what the e-mail app does: reading and filing, sending, and staying in.
const MICROSOFT_SCOPES: &str = "openid email offline_access \
    https://outlook.office.com/IMAP.AccessAsUser.All https://outlook.office.com/SMTP.Send";
const SAME_ACCOUNT: &str = "sign in with the same Google account as before";

/// What one of our apps uses of an account of another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    Gmail,
    Calendar,
    Outlook,
}

impl Part {
    fn provider(self) -> Provider {
        match self {
            Self::Gmail | Self::Calendar => Provider::Google,
            Self::Outlook => Provider::Microsoft,
        }
    }
}

/// Where Google is. Other places only to test with.
#[derive(Debug, Clone)]
pub struct GooglePlaces {
    /// Where a person signs in.
    pub accounts: String,
    /// Where a code is changed for tokens.
    pub tokens: String,
    pub imap: MailServer,
    pub smtp: MailServer,
    /// Where the calendars are, by the CalDAV of Google.
    pub caldav: String,
}

impl Default for GooglePlaces {
    fn default() -> Self {
        let server = |host: &str, port| MailServer {
            host: host.to_owned(),
            port,
        };
        Self {
            accounts: GOOGLE_ISSUER.to_owned(),
            tokens: "https://oauth2.googleapis.com".to_owned(),
            imap: server("imap.gmail.com", 993),
            smtp: server("smtp.gmail.com", 465),
            caldav: "https://apidata.googleusercontent.com/caldav/v2".to_owned(),
        }
    }
}

/// Where Microsoft is. Other places only to test with.
#[derive(Debug, Clone)]
pub struct MicrosoftPlaces {
    /// Where a person signs in and a code is changed for tokens.
    pub accounts: String,
    pub imap: MailServer,
    /// For an address of a company or a school; one of Microsoft's own domains has another.
    pub smtp: MailServer,
}

impl Default for MicrosoftPlaces {
    fn default() -> Self {
        let server = |host: &str, port| MailServer {
            host: host.to_owned(),
            port,
        };
        Self {
            accounts: "https://login.microsoftonline.com/common/oauth2/v2.0".to_owned(),
            imap: server("outlook.office365.com", 993),
            smtp: server("smtp.office365.com", 587),
        }
    }
}

impl MicrosoftPlaces {
    pub(crate) fn servers(&self, address: &str) -> (MailServer, MailServer) {
        let personal = known_servers(address).filter(|(imap, _)| imap.host == self.imap.host);
        let smtp = personal.map_or_else(
            || self.smtp.clone(),
            |(_, smtp)| MailServer {
                host: smtp.host,
                port: smtp.port,
            },
        );
        (self.imap.clone(), smtp)
    }
}

#[derive(Debug)]
pub(crate) struct Google {
    pub(crate) places: GooglePlaces,
    /// One renewal of a login of the apps at a time: two would end each other's tokens.
    turn: Mutex<()>,
}

impl Google {
    pub(crate) fn new(places: GooglePlaces) -> Self {
        Self {
            places,
            turn: Mutex::default(),
        }
    }
}

/// An account of an app that uses a part of Google.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoogleAccount<Id> {
    pub id: Id,
    pub name: String,
    /// It signs in with the Google account, rather than with a password of the app.
    pub signed_in: bool,
}

/// What of Google the apps of a person already use.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct GoogleApps {
    /// The address of the Google account signed in, when one is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
    pub mail: Vec<GoogleAccount<MailAccountId>>,
    pub calendar: Vec<GoogleAccount<CalendarId>>,
}

/// The hosts a calendar of Google is read from, by any way it was added.
const CALENDAR_HOSTS: [&str; 2] = ["calendar.google.com", "apidata.googleusercontent.com"];
const MAIL_DOMAINS: [&str; 2] = ["@gmail.com", "@googlemail.com"];

/// What the logins of the apps of one person at one provider are sealed under.
fn sealed_as(person: &PersonId, provider: Provider) -> String {
    format!("{}:{person}", provider.as_str())
}

/// Who signed in, out of what the provider says of them. It came from the provider over encrypted
/// lines, or sealed by our service, which is what vouches for it.
fn email_of(id_token: &str) -> Option<String> {
    let payload = id_token.split('.').nth(1)?;
    let payload = URL_SAFE_NO_PAD.decode(payload.trim_end_matches('=')).ok()?;
    let said: serde_json::Value = serde_json::from_slice(&payload).ok()?;
    // Microsoft names an account of a company by its user name.
    let email = said["email"]
        .as_str()
        .or_else(|| said["preferred_username"].as_str())?;
    // It goes into an address of the calendar and into the line that signs in to the mail.
    let fits = email.len() <= 254
        && email.contains('@')
        && email
            .chars()
            .all(|one| one.is_ascii_alphanumeric() || "@.+-_".contains(one));
    fits.then(|| email.to_ascii_lowercase())
}

/// Whether an account of the e-mail app or a calendar stands on the login of this address.
fn used_by(
    provider: Provider,
    email: &str,
    mail: &[MailAccount],
    calendars: &[CalendarSource],
) -> bool {
    let mailed = mail
        .iter()
        .any(|one| signed_with(one) == Some(provider) && one.user == email);
    // One kept without its address is of the only login there was.
    let scheduled = provider == Provider::Google
        && calendars
            .iter()
            .any(|one| one.google && (one.user.is_empty() || one.user == email));
    mailed || scheduled
}

impl Inner {
    /// The login of a person at a provider for this address, or the first one for no address.
    async fn app_login(
        &self,
        person: &PersonId,
        provider: Provider,
        email: &str,
    ) -> Result<Option<(Login, String)>, CoreError> {
        let kept = self.store.app_logins(person.clone()).await?;
        let found = kept.into_iter().find(|one| {
            one.provider == provider.as_str() && (email.is_empty() || one.email == email)
        });
        let Some(kept) = found else {
            return Ok(None);
        };
        let vault = self.accounts.vault()?;
        let text = vault.unseal(&sealed_as(person, provider), &kept.sealed)?;
        let login = serde_json::from_str(text.expose()).map_err(|_| CoreError::Crypto)?;
        Ok(Some((login, kept.email)))
    }

    async fn keep_app_login(
        &self,
        person: &PersonId,
        provider: Provider,
        email: &str,
        login: &Login,
    ) -> Result<(), CoreError> {
        let text = serde_json::to_string(login).map_err(|_| CoreError::Crypto)?;
        let vault = self.accounts.vault()?;
        let sealed = vault.seal(&sealed_as(person, provider), &Secret::new(text))?;
        let kept = AppLogin {
            person: person.clone(),
            provider: provider.as_str().to_owned(),
            email: email.to_owned(),
            sealed,
        };
        Ok(self.store.put_app_login(kept).await?)
    }

    /// A token of a login of a person that will still do for a moment.
    pub(crate) async fn app_token(
        &self,
        person: &PersonId,
        provider: Provider,
        email: &str,
    ) -> Result<Secret, CoreError> {
        let _turn = self.google.turn.lock().await;
        let kept = self.app_login(person, provider, email).await?;
        let (mut login, email) = kept.ok_or(CoreError::NotSignedIn)?;
        let tokens = login.tokens.clone().ok_or(CoreError::NotSignedIn)?;
        let ending = tokens
            .expires_at
            .is_some_and(|at| at.saturating_sub(crate::now()) < RENEW_BEFORE_MS);
        if !ending {
            return Ok(Secret::new(tokens.access));
        }
        let refresh = tokens.refresh.clone().ok_or(CoreError::NotSignedIn)?;
        let address = crate::connectors::address(&login.address)?;
        match self.refreshed(&login, address, &refresh).await {
            Ok(granted) => login.tokens = Some(Tokens::new(granted, tokens.refresh)),
            Err(OauthError::Refused) => {
                login.tokens = None;
                login.lost = true;
            }
            Err(error) => return Err(failed(error)),
        }
        self.keep_app_login(person, provider, &email, &login)
            .await?;
        let tokens = login.tokens.ok_or(CoreError::NotSignedIn)?;
        Ok(Secret::new(tokens.access))
    }

    /// Takes a finished sign-in: keeps it and gives the app its account.
    pub(crate) async fn signed_in_to_app(
        self: &Arc<Self>,
        part: Part,
        person: PersonId,
        mut login: Login,
        granted: Granted,
    ) -> Result<(), CoreError> {
        let provider = part.provider();
        let email = granted
            .id_token
            .as_deref()
            .and_then(email_of)
            .ok_or(CoreError::Invalid("the account did not say who signed in"))?;
        if granted.refresh.is_none() {
            return Err(CoreError::Invalid("the account gave nothing that lasts"));
        }
        // There is one calendar of Google for a person, of one of their accounts.
        if part == Part::Calendar {
            let calendars = self.store.calendars(Some(person.clone())).await?;
            if calendars
                .iter()
                .any(|one| one.google && !one.user.is_empty() && one.user != email)
            {
                return Err(CoreError::Invalid(SAME_ACCOUNT));
            }
        }
        login.tokens = Some(Tokens::new(granted, None));
        self.keep_app_login(&person, provider, &email, &login)
            .await?;
        let added = match part {
            Part::Gmail | Part::Outlook => self.add_signed_mail(&person, &email, provider).await,
            Part::Calendar => self.add_google_calendar(&person, &email).await,
        };
        if added.is_err() {
            self.app_logins_left(&person).await?;
        }
        added?;
        self.tell(Event::Connectors);
        Ok(())
    }

    /// Whether a connector other than `except` is entered at Google, for `owner` or, with none,
    /// for anyone.
    async fn google_connectors(
        &self,
        owner: Option<&PersonId>,
        except: Option<&ConnectorId>,
    ) -> Result<bool, CoreError> {
        let connectors = self.store.connectors().await?;
        let table = self.catalogue.now();
        Ok(connectors.iter().any(|one| {
            let of = one.service.as_deref().and_then(|key| table.service(key));
            let google = of.and_then(|service| service.registration.as_deref())
                == Some(registrations::Provider::Google.as_str());
            let theirs = owner.is_none() || one.owner.is_none() || one.owner.as_ref() == owner;
            google && theirs && Some(&one.id) != except
        }))
    }

    /// Google takes back every token of an account at once: while something else of this server
    /// may stand on the same one, a connector that leaves is not told to Google.
    pub(crate) async fn spare_the_grant(
        &self,
        id: &ConnectorId,
        login: &mut Login,
    ) -> Result<(), CoreError> {
        if login.central != Some(Provider::Google) {
            return Ok(());
        }
        let apps = self.store.any_app_login(Provider::Google.as_str()).await?;
        if apps || self.google_connectors(None, Some(id)).await? {
            login.server.revocation_endpoint = None;
        }
        Ok(())
    }

    /// Forgets each login of a person that no app of theirs uses any more.
    pub(crate) async fn app_logins_left(&self, person: &PersonId) -> Result<(), CoreError> {
        let mail = self.store.mail_accounts(Some(person.clone())).await?;
        let calendars = self.store.calendars(Some(person.clone())).await?;
        for kept in self.store.app_logins(person.clone()).await? {
            let found = Provider::ALL
                .into_iter()
                .find(|one| one.as_str() == kept.provider);
            let Some(provider) = found else {
                continue;
            };
            if used_by(provider, &kept.email, &mail, &calendars) {
                continue;
            }
            // The accounts linked as connectors keep their tokens: Google is only told when there
            // are none. Microsoft takes nothing back.
            if provider == Provider::Google
                && !self.google_connectors(Some(person), None).await?
                && let Some((mut login, _)) = self.app_login(person, provider, &kept.email).await?
            {
                login.server.revocation_endpoint = self.revocation_of(provider);
                let address = crate::connectors::address(&login.address)?;
                self.revoke(&address, &mut login).await;
            }
            self.store
                .remove_app_login(person.clone(), kept.provider, kept.email)
                .await?;
        }
        Ok(())
    }
}

impl Core {
    /// What of Google the apps of a person already use.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn google_apps(&self, person: &PersonId) -> Result<GoogleApps, CoreError> {
        let store = &self.inner.store;
        let (logins, mail, calendars) = tokio::try_join!(
            store.app_logins(person.clone()),
            store.mail_accounts(Some(person.clone())),
            store.calendars(Some(person.clone())),
        )?;
        let mail = mail.into_iter().filter(|one| {
            let address = one.address.to_ascii_lowercase();
            one.google || MAIL_DOMAINS.iter().any(|end| address.ends_with(end))
        });
        let calendars = calendars
            .into_iter()
            .filter(|one| one.google || CALENDAR_HOSTS.contains(&one.host.as_str()));
        Ok(GoogleApps {
            account: logins
                .into_iter()
                .find(|one| one.provider == Provider::Google.as_str())
                .map(|one| one.email),
            mail: mail
                .map(|one| GoogleAccount {
                    id: one.id,
                    name: one.address,
                    signed_in: one.google,
                })
                .collect(),
            calendar: calendars
                .map(|one| GoogleAccount {
                    id: one.id,
                    name: one.name,
                    signed_in: one.google,
                })
                .collect(),
        })
    }

    /// Sends a person to sign in to Google for one of the apps, asking only what it uses.
    pub(crate) async fn link_google_app(
        &self,
        service: &Service,
        person: &PersonId,
        browser: BrowserId,
        origin: &str,
    ) -> Result<LinkOutcome, CoreError> {
        let part = match service.key.as_str() {
            "google-gmail" => Part::Gmail,
            "google-calendar" => Part::Calendar,
            _ => return Err(CoreError::Invalid("no app uses this")),
        };
        let inner = &self.inner;
        let caldav = &inner.google.places.caldav;
        Address::parse(caldav).map_err(|_| CoreError::Invalid("no calendar there"))?;
        let scopes = service.scopes.as_deref().unwrap_or_default();
        let mut extra = inner.extra_asked(Some(service)).to_vec();
        // A calendar goes to the account already in; an e-mail may be of another, which Google
        // only offers when asked to.
        let known = match part {
            Part::Calendar => inner.store.app_logins(person.clone()).await?,
            _ => Vec::new(),
        };
        let known = known
            .into_iter()
            .find(|one| one.provider == Provider::Google.as_str())
            .map(|one| one.email);
        match &known {
            Some(email) => extra.push(("login_hint", email)),
            None => {
                extra.retain(|(name, _)| *name != "prompt");
                extra.push(("prompt", "consent select_account"));
            }
        }
        let scope = format!("openid email {scopes}");
        self.link_app(part, scope, &extra, person, browser, origin)
            .await
    }

    /// Sends a person to sign in to Microsoft for their e-mail.
    pub(crate) async fn link_microsoft_mail(
        &self,
        person: &PersonId,
        browser: BrowserId,
        origin: &str,
    ) -> Result<LinkOutcome, CoreError> {
        let scope = MICROSOFT_SCOPES.to_owned();
        let extra = [("prompt", "select_account")];
        self.link_app(Part::Outlook, scope, &extra, person, browser, origin)
            .await
    }

    async fn link_app(
        &self,
        part: Part,
        scope: String,
        extra: &[(&str, &str)],
        person: &PersonId,
        browser: BrowserId,
        origin: &str,
    ) -> Result<LinkOutcome, CoreError> {
        let inner = &self.inner;
        let door = inner.door(part.provider()).await?;
        let address = door.server.token_endpoint.clone();
        let found = Protected {
            resource: String::new(),
            server: door.server,
            scope: Some(scope),
        };
        let step = inner.await_browser(Leaving {
            target: Target::App {
                part,
                person: person.clone(),
            },
            browser,
            redirect: format!("{origin}{RETURN_PATH}"),
            address,
            found,
            client: door.client,
            registered_for: None,
            extra,
            central: door.central,
        })?;
        // Nothing is kept of the sign-in but the account the app gets: the id only names it.
        match step {
            SignInStep::Visit { state, host } => Ok(LinkOutcome::Visit {
                id: ConnectorId::random(),
                state,
                host,
            }),
            SignInStep::NeedsClient { .. } => Ok(LinkOutcome::Unwelcome),
            SignInStep::AtTheComputer => Ok(LinkOutcome::AtTheComputer),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_signed_in_is_read_from_what_google_says() {
        let token = |claims: &str| format!("e30.{}.sig", URL_SAFE_NO_PAD.encode(claims));
        let said = token(r#"{"email":"Ana@Example.com"}"#);
        assert_eq!(email_of(&said).as_deref(), Some("ana@example.com"));
        for wrong in [
            r#"{"email":"a b@example.com"}"#,
            r#"{"sub":"1"}"#,
            "not json",
        ] {
            assert_eq!(email_of(&token(wrong)), None, "{wrong}");
        }
        assert_eq!(email_of("only"), None);
    }
}
