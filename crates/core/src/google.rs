//! The parts of Google that are apps of this program: Gmail for the e-mail app and Google Agenda
//! for the calendar. Each is the same entry as an account the app already has, never a second one,
//! and both stand on one Google account of the person.

use std::sync::Arc;

use anarchy_store::{BrowserId, CalendarId, GoogleLogin, MailAccountId, MailServer, PersonId};
use anarchy_tools::{Address, Granted, Oauth, OauthError, Protected};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Serialize;
use tokio::sync::Mutex;

use crate::{
    Core, CoreError, Event, Inner, LinkOutcome,
    catalogue::Service,
    logins::{Login, Tokens},
    registrations::{GOOGLE_ISSUER, Provider},
    signin::{Leaving, RETURN_PATH, SignInStep, Target, failed},
    vault::Secret,
};

/// A token this close to its end is renewed before it is used.
const RENEW_BEFORE_MS: i64 = 60_000;

/// A part of Google that one of our apps uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    Mail,
    Calendar,
}

impl Part {
    fn of(key: &str) -> Option<Self> {
        match key {
            "google-gmail" => Some(Self::Mail),
            "google-calendar" => Some(Self::Calendar),
            _ => None,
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

#[derive(Debug)]
pub(crate) struct Google {
    pub(crate) places: GooglePlaces,
    /// One renewal at a time: two would end each other's tokens.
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

fn sealed_as(person: &PersonId) -> String {
    format!("google:{person}")
}

/// Who signed in, out of what Google says of them. It came straight from Google over an
/// encrypted line, which is what vouches for it.
fn email_of(id_token: &str) -> Option<String> {
    let payload = id_token.split('.').nth(1)?;
    let payload = URL_SAFE_NO_PAD.decode(payload.trim_end_matches('=')).ok()?;
    let said: serde_json::Value = serde_json::from_slice(&payload).ok()?;
    let email = said["email"].as_str()?;
    // It goes into an address of the calendar and into the line that signs in to the mail.
    let fits = email.len() <= 254
        && email.contains('@')
        && email
            .chars()
            .all(|one| one.is_ascii_alphanumeric() || "@.+-_".contains(one));
    fits.then(|| email.to_ascii_lowercase())
}

impl Inner {
    async fn google_login(&self, person: &PersonId) -> Result<Option<(Login, String)>, CoreError> {
        let Some(kept) = self.store.google_login(person.clone()).await? else {
            return Ok(None);
        };
        let vault = self.accounts.vault()?;
        let text = vault.unseal(&sealed_as(person), &kept.sealed)?;
        let login = serde_json::from_str(text.expose()).map_err(|_| CoreError::Crypto)?;
        Ok(Some((login, kept.email)))
    }

    async fn keep_google_login(
        &self,
        person: &PersonId,
        email: &str,
        login: &Login,
    ) -> Result<(), CoreError> {
        let text = serde_json::to_string(login).map_err(|_| CoreError::Crypto)?;
        let vault = self.accounts.vault()?;
        let sealed = vault.seal(&sealed_as(person), &Secret::new(text))?;
        let kept = GoogleLogin {
            person: person.clone(),
            email: email.to_owned(),
            sealed,
        };
        Ok(self.store.put_google_login(kept).await?)
    }

    fn google_oauth(&self, login: &Login) -> Result<Oauth, CoreError> {
        let address = crate::connectors::address(&login.address)?;
        Ok(Oauth::new(self.connectors.guarded.clone(), address))
    }

    /// A token of the Google account of a person that will still do for a moment.
    pub(crate) async fn google_token(&self, person: &PersonId) -> Result<Secret, CoreError> {
        let _turn = self.google.turn.lock().await;
        let kept = self.google_login(person).await?;
        let (mut login, email) = kept.ok_or(CoreError::NotSignedIn)?;
        let tokens = login.tokens.clone().ok_or(CoreError::NotSignedIn)?;
        let ending = tokens
            .expires_at
            .is_some_and(|at| at.saturating_sub(crate::now()) < RENEW_BEFORE_MS);
        if !ending {
            return Ok(Secret::new(tokens.access));
        }
        let refresh = tokens.refresh.clone().ok_or(CoreError::NotSignedIn)?;
        let oauth = self.google_oauth(&login)?;
        let asked = oauth.refresh(&login.server, &login.client, &refresh, "");
        match asked.await {
            Ok(granted) => login.tokens = Some(Tokens::new(granted, tokens.refresh)),
            Err(OauthError::Refused) => {
                login.tokens = None;
                login.lost = true;
            }
            Err(error) => return Err(failed(error)),
        }
        self.keep_google_login(person, &email, &login).await?;
        let tokens = login.tokens.ok_or(CoreError::NotSignedIn)?;
        Ok(Secret::new(tokens.access))
    }

    /// Takes a finished sign-in: keeps it and gives the app its account.
    pub(crate) async fn signed_in_to_google(
        self: &Arc<Self>,
        part: Part,
        person: PersonId,
        mut login: Login,
        granted: Granted,
    ) -> Result<(), CoreError> {
        let email = granted
            .id_token
            .as_deref()
            .and_then(email_of)
            .ok_or(CoreError::Invalid("Google did not say who signed in"))?;
        if granted.refresh.is_none() {
            return Err(CoreError::Invalid("Google gave nothing that lasts"));
        }
        if let Some((_, known)) = self.google_login(&person).await?
            && known != email
        {
            return Err(CoreError::Invalid(
                "sign in with the same Google account as before",
            ));
        }
        login.tokens = Some(Tokens::new(granted, None));
        self.keep_google_login(&person, &email, &login).await?;
        let added = match part {
            Part::Mail => self.add_google_mail(&person, &email).await,
            Part::Calendar => self.add_google_calendar(&person, &email).await,
        };
        if added.is_err() {
            self.google_left(&person).await?;
        }
        added?;
        self.tell(Event::Connectors);
        Ok(())
    }

    /// Forgets the Google account of a person once no app of theirs uses it.
    pub(crate) async fn google_left(&self, person: &PersonId) -> Result<(), CoreError> {
        let mail = self.store.mail_accounts(Some(person.clone())).await?;
        let calendars = self.store.calendars(Some(person.clone())).await?;
        if mail.iter().any(|one| one.google) || calendars.iter().any(|one| one.google) {
            return Ok(());
        }
        let Some((mut login, _)) = self.google_login(person).await? else {
            return Ok(());
        };
        // Google ends every token of an account at once: the accounts linked as connectors keep
        // theirs, so it is only told when there are none.
        let connectors = self.store.connectors().await?;
        let table = self.catalogue.now();
        let others = connectors.iter().any(|one| {
            let of = one.service.as_deref().and_then(|key| table.service(key));
            let google = of.and_then(|service| service.registration.as_deref())
                == Some(Provider::Google.as_str());
            google && one.owner.as_ref().is_none_or(|owner| owner == person)
        });
        if !others {
            login.server.revocation_endpoint =
                Some(format!("{}/revoke", self.google.places.tokens));
            let address = crate::connectors::address(&login.address)?;
            self.revoke(&address, &mut login).await;
        }
        Ok(self.store.remove_google_login(person.clone()).await?)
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
        let (account, mail, calendars) = tokio::try_join!(
            store.google_login(person.clone()),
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
            account: account.map(|kept| kept.email),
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
        let inner = &self.inner;
        let part = Part::of(&service.key).ok_or(CoreError::Invalid("no app uses this"))?;
        let client = inner.registered_client(Provider::Google).await?;
        let server = inner.sign_in_server(Provider::Google)?;
        let places = &inner.google.places;
        let address = server.token_endpoint.clone();
        Address::parse(&places.caldav).map_err(|_| CoreError::Invalid("no calendar there"))?;
        let found = Protected {
            resource: String::new(),
            server,
            scope: Some(format!(
                "openid email {}",
                service.scopes.as_deref().unwrap_or_default()
            )),
        };
        let mut extra = inner.extra_asked(Some(service)).to_vec();
        let known = inner.store.google_login(person.clone()).await?;
        let known = known.map(|kept| kept.email);
        extra.extend(known.as_deref().map(|email| ("login_hint", email)));
        let step = inner.await_browser(Leaving {
            target: Target::App {
                part,
                person: person.clone(),
            },
            browser,
            redirect: format!("{origin}{RETURN_PATH}"),
            address,
            found,
            client,
            registered_for: None,
            extra: &extra,
        })?;
        // Nothing is kept of the sign-in but the account the app gets: the id only names it.
        match step {
            SignInStep::Visit { state, host } => Ok(LinkOutcome::Visit {
                id: anarchy_store::ConnectorId::random(),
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
