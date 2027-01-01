//! The e-mail of each person: linking accounts, and the one connection kept for each while it is
//! in use. An account is a person's own, and nobody else reaches it.

mod arriving;
mod compose;
mod drafts;
mod folders;
mod machine;
mod outbox;
mod reading;
mod received;
mod replies;
mod rules;
mod sorting;
mod sync;
pub(crate) mod tools;
mod unsubscribing;

use std::{
    collections::HashMap,
    ops::{Deref, DerefMut},
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use anarchy_line::entry::Provider;
use anarchy_store::{MailAccount, MailAccountId, MailServer, PersonId, SourceError, StoreError};
use anarchy_tools::{
    Endpoint, Envelope, Fetcher, Imap, MailError, Password, SignIn, Token, found_servers,
    known_servers, submit,
};
use serde::{Deserialize, Serialize};
use tokio::{sync::OwnedMutexGuard, time::sleep};
use zeroize::Zeroizing;

use crate::{Core, CoreError, Event, Inner, named, vault::Secret};

pub(crate) use arriving::InboxEnd;
pub(crate) use compose::{Letter, Mailbox, mailbox, plain_address};
pub use drafts::DraftInput;
pub use folders::{MailFolder, MailFolders};
pub(crate) use reading::parser;
pub use reading::{Contact, MailHead, MailList, MailMessage};
pub use received::MailFile;
pub use rules::{RuleInput, RuleShown};

/// How long a connection that is not used is kept.
const IDLE: Duration = Duration::from_secs(30);
const LONGEST_PASSWORD: usize = 500;
const LONGEST_SIGNATURE: usize = 1_000;

/// A connection kept for the next use, and since when it was not used.
type Slot = Arc<tokio::sync::Mutex<Option<(Imap, Instant)>>>;

/// What the e-mail needs while the server runs.
#[derive(Debug)]
pub(crate) struct Mail {
    /// How long one that was sent waits, to be stopped.
    hold: Duration,
    public_only: bool,
    fetcher: Fetcher,
    /// When each account was last looked at. After a start every one is looked at again.
    checked: Mutex<HashMap<MailAccountId, i64>>,
    open: Mutex<HashMap<MailAccountId, Slot>>,
}

impl Mail {
    pub(crate) fn new(hold: Duration, public_only: bool, fetcher: Fetcher) -> Self {
        Self {
            hold,
            public_only,
            fetcher,
            checked: Mutex::default(),
            open: Mutex::default(),
        }
    }

    /// One connection, and so one use at a time, for each account.
    fn slot(&self, id: &MailAccountId) -> Slot {
        // Nothing done under this lock can panic.
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(open.entry(id.clone()).or_default())
    }
}

/// A signed in connection in use, which is put back when [`Session::done`]. One dropped before,
/// as when something failed, is closed.
struct Session {
    slot: OwnedMutexGuard<Option<(Imap, Instant)>>,
    imap: Imap,
}

impl Deref for Session {
    type Target = Imap;

    fn deref(&self) -> &Imap {
        &self.imap
    }
}

impl DerefMut for Session {
    fn deref_mut(&mut self) -> &mut Imap {
        &mut self.imap
    }
}

impl Session {
    fn done(self, inner: &Arc<Inner>) {
        let Self { mut slot, imap } = self;
        *slot = Some((imap, Instant::now()));
        let kept = Arc::clone(OwnedMutexGuard::mutex(&slot));
        let stop = inner.stop.clone();
        inner.spawn(async move {
            tokio::select! {
                () = stop.cancelled() => {}
                () = sleep(IDLE) => {}
            }
            let mut kept = kept.lock().await;
            if kept
                .as_ref()
                .is_some_and(|(_, used)| used.elapsed() >= IDLE)
            {
                *kept = None;
            }
        });
    }
}

/// An account as the person sees it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MailAccountSummary {
    pub id: MailAccountId,
    pub name: String,
    pub address: String,
    /// What goes at the end of what is sent from it.
    pub signature: String,
    /// Another address of the person, accepted by the server.
    pub other_address: String,
    /// It is sent from that one.
    pub use_other: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<SourceError>,
}

/// An account to link. The servers of the common providers are known by the address.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewMailAccount {
    pub name: Option<String>,
    pub address: String,
    /// Who signs in, when it is not the address.
    pub user: Option<String>,
    /// The password of an app, never the one of the account.
    pub password: Secret,
    pub imap: Option<MailServer>,
    pub smtp: Option<MailServer>,
}

pub(crate) fn refused(error: MailError) -> CoreError {
    match error {
        MailError::Forbidden => CoreError::Invalid("this address cannot be used"),
        MailError::Refused => CoreError::Invalid("the server did not accept it"),
        MailError::Insecure => CoreError::Invalid("the server offers no safe connection"),
        MailError::Unreadable => CoreError::Invalid("what is there is not an e-mail server"),
        MailError::Unsupported => CoreError::Invalid("this account cannot move messages"),
        MailError::Unsure => {
            CoreError::Invalid("it may have been sent: look among those sent before trying again")
        }
        MailError::Unreachable => CoreError::Offline,
    }
}

fn endpoint(server: &MailServer) -> Endpoint {
    Endpoint {
        host: server.host.clone(),
        port: server.port,
    }
}

fn password_id(id: &MailAccountId) -> String {
    format!("mail:{id}:password")
}

/// An account and what it proves itself with.
struct MailKey {
    user: String,
    secret: Secret,
    /// `secret` is a token of the login of the provider, not a password.
    token: bool,
}

impl SignIn for MailKey {
    fn answers(&self, offers: &str) -> (&'static str, Vec<Zeroizing<String>>) {
        let user = &self.user;
        match self.token {
            true => Token {
                user,
                token: self.secret.expose(),
            }
            .answers(offers),
            false => Password {
                user,
                password: self.secret.expose(),
            }
            .answers(offers),
        }
    }
}

/// The provider whose login an account signs in with, when it keeps no password.
pub(crate) fn signed_with(account: &MailAccount) -> Option<Provider> {
    if account.google {
        return Some(Provider::Google);
    }
    account.microsoft.then_some(Provider::Microsoft)
}

/// The servers typed, or else the known ones of the provider.
fn servers(new: &NewMailAccount) -> Result<(MailServer, MailServer), CoreError> {
    let known = known_servers(&new.address);
    let of = |typed: &Option<MailServer>, known: Option<&Endpoint>| {
        let server = typed.clone().or_else(|| {
            known.map(|known| MailServer {
                host: known.host.clone(),
                port: known.port,
            })
        });
        server.filter(|server| {
            let host = &server.host;
            !host.is_empty()
                && host.len() <= 253
                && !host.contains(|one: char| one.is_whitespace() || "/@\\".contains(one))
        })
    };
    let imap = of(&new.imap, known.as_ref().map(|(imap, _)| imap));
    let smtp = of(&new.smtp, known.as_ref().map(|(_, smtp)| smtp));
    imap.zip(smtp)
        .ok_or(CoreError::Invalid("say the servers of this provider"))
}

impl Inner {
    async fn found_mail_servers(
        &self,
        address: &str,
    ) -> Result<(MailServer, MailServer), CoreError> {
        let domain = address.rsplit_once('@').map_or("", |(_, domain)| domain);
        let found = if self.found_servers.is_some() {
            let local = |port: String| Endpoint {
                host: "127.0.0.1".to_owned(),
                port: port.parse().unwrap_or_default(),
            };
            let imap = self.said_of_servers("imap").await.map(local);
            imap.zip(self.said_of_servers("smtp").await.map(local))
        } else {
            found_servers(&self.web, domain).await
        };
        let server = |at: Endpoint| MailServer {
            host: at.host,
            port: at.port,
        };
        found
            .map(|(imap, smtp)| (server(imap), server(smtp)))
            .ok_or_else(|| StoreError::NotFound("mail server").into())
    }

    /// What the file of a test says of `what`, one line of a name and where it is.
    pub(crate) async fn said_of_servers(&self, what: &str) -> Option<String> {
        let file = self.found_servers.as_ref()?;
        let said = tokio::fs::read_to_string(file).await.ok()?;
        said.lines().find_map(|line| {
            let (name, at) = line.split_once(' ')?;
            (name == what).then(|| at.to_owned())
        })
    }

    /// What an account signs in with: its password, or a token of the login of its provider.
    async fn mail_key(&self, account: &MailAccount) -> Result<MailKey, CoreError> {
        let signed = signed_with(account);
        let secret = match signed {
            Some(provider) => {
                self.app_token(&account.person_id, provider, &account.user)
                    .await?
            }
            None => {
                let vault = self.accounts.vault()?;
                vault.unseal(&password_id(&account.id), &account.password)?
            }
        };
        Ok(MailKey {
            user: account.user.clone(),
            secret,
            token: signed.is_some(),
        })
    }

    async fn connect_mail(&self, account: &MailAccount) -> Result<Imap, CoreError> {
        // One moved from another machine has nothing sealed that opens here.
        let key = self.mail_key(account).await.map_err(|error| match error {
            CoreError::Offline => error,
            _ => refused(MailError::Refused),
        })?;
        Imap::connect(&endpoint(&account.imap), self.mail.public_only, &key)
            .await
            .map_err(refused)
    }

    /// Both servers of an account take what it signs in with.
    async fn try_mail(&self, account: &MailAccount) -> Result<(), CoreError> {
        self.connect_mail(account).await?;
        let key = self.mail_key(account).await?;
        let smtp = endpoint(&account.smtp);
        submit(&smtp, self.mail.public_only, &key, None)
            .await
            .map_err(refused)
    }

    async fn keep_mail_account(self: &Arc<Self>, account: MailAccount) -> Result<(), CoreError> {
        self.try_mail(&account).await?;
        self.store.add_mail_account(account.clone()).await?;
        // A look that fails is kept with the account, and tried again.
        self.look_at_mail(account).await?;
        self.tell(Event::Mail);
        self.rescheduled.notify_one();
        Ok(())
    }

    /// The account of the login a person just made: the one of its address becomes it, and there
    /// is never a second one.
    pub(crate) async fn add_signed_mail(
        self: &Arc<Self>,
        person: &PersonId,
        email: &str,
        provider: Provider,
    ) -> Result<(), CoreError> {
        let accounts = self.store.mail_accounts(Some(person.clone())).await?;
        let known = accounts
            .iter()
            .find(|one| one.address.eq_ignore_ascii_case(email));
        let id = known.map_or_else(MailAccountId::random, |one| one.id.clone());
        // Nothing of a password is kept: the token comes from the login.
        let nothing = Secret::new(String::new());
        let nothing = self.accounts.vault()?.seal(&password_id(&id), &nothing)?;
        let (name, (imap, smtp)) = match provider {
            Provider::Microsoft => ("Outlook", self.microsoft.servers(email)),
            _ => {
                let places = &self.google.places;
                ("Gmail", (places.imap.clone(), places.smtp.clone()))
            }
        };
        // A second account of the provider takes its address for a name.
        let name = match accounts.iter().any(|one| one.name == name) {
            true => email,
            false => name,
        };
        let new = MailAccount {
            id,
            person_id: person.clone(),
            name: name.to_owned(),
            address: email.to_owned(),
            user: email.to_owned(),
            imap,
            smtp,
            password: nothing,
            google: provider == Provider::Google,
            microsoft: provider == Provider::Microsoft,
            uid_validity: None,
            last_uid: None,
            error: None,
            signature: String::new(),
            other_address: String::new(),
            use_other: false,
        };
        let Some(known) = known else {
            return self.keep_mail_account(new).await;
        };
        let moved = MailAccount {
            user: new.user,
            imap: new.imap,
            smtp: new.smtp,
            password: new.password,
            google: new.google,
            microsoft: new.microsoft,
            ..known.clone()
        };
        self.try_mail(&moved).await?;
        self.store.mail_signs_in_by_login(moved).await?;
        self.tell(Event::Mail);
        Ok(())
    }

    /// The connection of an account: the one kept, while it still answers, or a new one.
    async fn session(&self, account: &MailAccount) -> Result<Session, CoreError> {
        let mut slot = self.mail.slot(&account.id).lock_owned().await;
        if let Some((mut imap, used)) = slot.take()
            && used.elapsed() < IDLE
            && imap.noop().await.is_ok()
        {
            return Ok(Session { slot, imap });
        }
        let imap = self.connect_mail(account).await?;
        Ok(Session { slot, imap })
    }

    /// The accounts of a person, or the one they name by its id or name.
    pub(crate) async fn mail_accounts_of(
        &self,
        person: PersonId,
        named: Option<&str>,
    ) -> Result<Vec<MailAccount>, CoreError> {
        let mut accounts = self.store.mail_accounts(Some(person)).await?;
        if let Some(named) = named.map(str::trim) {
            accounts.retain(|account| {
                account.id.to_string() == named || account.name.eq_ignore_ascii_case(named)
            });
        }
        if accounts.is_empty() {
            return Err(StoreError::NotFound("account").into());
        }
        Ok(accounts)
    }

    async fn mail_account(
        &self,
        person: PersonId,
        id: &MailAccountId,
    ) -> Result<MailAccount, CoreError> {
        let accounts = self.store.mail_accounts(Some(person)).await?;
        let found = accounts.into_iter().find(|account| account.id == *id);
        Ok(found.ok_or(StoreError::NotFound("account"))?)
    }
}

impl Core {
    /// Who has an e-mail account linked.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn mail_people(&self) -> Result<Vec<PersonId>, CoreError> {
        Ok(self.inner.store.mail_people().await?)
    }

    /// The e-mail accounts of a person.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn mail_accounts(
        &self,
        person: PersonId,
    ) -> Result<Vec<MailAccountSummary>, CoreError> {
        let accounts = self.inner.store.mail_accounts(Some(person)).await?;
        let mask = self.inner.store.mask();
        Ok(accounts
            .into_iter()
            .map(|mut account| {
                mask.hide_written(&mut account.signature);
                mask.hide_written(&mut account.other_address);
                MailAccountSummary {
                    id: account.id,
                    name: account.name,
                    address: account.address,
                    signature: account.signature,
                    other_address: account.other_address,
                    use_other: account.use_other,
                    error: account.error,
                }
            })
            .collect())
    }

    /// Who has new e-mail they did not see.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn mail_new_people(&self) -> Result<Vec<PersonId>, CoreError> {
        Ok(self.inner.store.mail_new_people().await?)
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn mail_seen(&self, person: PersonId) -> Result<(), CoreError> {
        if self.inner.store.mail_seen(person).await? {
            self.inner.tell(Event::Workspace);
        }
        Ok(())
    }

    /// Keeps the signature of an account and the other address it sends from, which the server
    /// of the account has to accept first. What was taken out of the signature as it was shown
    /// is put back where its mask stayed.
    ///
    /// # Errors
    ///
    /// Fails when the person has no such account, or the address cannot be used or is refused.
    pub async fn set_mail_identity(
        &self,
        person: PersonId,
        id: MailAccountId,
        signature: String,
        other: String,
        use_other: bool,
    ) -> Result<(), CoreError> {
        let inner = &self.inner;
        let account = inner.mail_account(person.clone(), &id).await?;
        let mask = inner.store.mask();
        let kept = |typed: String, stored: &str| {
            if mask.marks(&typed) {
                mask.unmask(&[stored], typed)
            } else {
                Ok(typed)
            }
        };
        let signature = kept(signature.trim().replace("\r\n", "\n"), &account.signature)?;
        if signature.chars().count() > LONGEST_SIGNATURE {
            return Err(CoreError::Invalid("the text is too long"));
        }
        let mut other = kept(other.trim().to_owned(), &account.other_address)?;
        if !other.is_empty() {
            other = plain_address(&other)?;
        }
        let use_other = use_other && !other.is_empty();
        if use_other && !(account.use_other && other == account.other_address) {
            let key = inner.mail_key(&account).await?;
            // Asked and then given up: nothing is sent.
            let envelope = Envelope {
                from: &other,
                to: std::slice::from_ref(&account.address),
                message: None,
            };
            let smtp = endpoint(&account.smtp);
            submit(&smtp, inner.mail.public_only, &key, Some(envelope))
                .await
                .map_err(refused)?;
        }
        inner
            .store
            .set_mail_identity(person, id, signature, other, use_other)
            .await?;
        inner.tell(Event::Mail);
        Ok(())
    }

    /// Links an account of a person, once both its servers took the sign-in. What is in it then
    /// is not news.
    ///
    /// # Errors
    ///
    /// Fails when an address may not be used, a server does not answer or refuses the sign-in,
    /// the person has an account of this name, or there is no vault to keep the password.
    pub async fn add_mail_account(
        &self,
        person: PersonId,
        new: NewMailAccount,
    ) -> Result<(), CoreError> {
        let inner = &self.inner;
        let address = plain_address(&new.address)?;
        let (imap, smtp) = match servers(&new) {
            Ok(servers) => servers,
            // Nobody is asked for them: they are looked for.
            Err(_) if new.imap.is_none() && new.smtp.is_none() => {
                inner.found_mail_servers(&address).await?
            }
            Err(error) => return Err(error),
        };
        let user = new.user.as_deref().map(str::trim).unwrap_or_default();
        let user = if user.is_empty() { &address } else { user };
        if !(1..=LONGEST_PASSWORD).contains(&new.password.expose().len()) {
            return Err(CoreError::Invalid("a name and a password are needed"));
        }
        let name = new.name.as_deref().map(str::trim).unwrap_or_default();
        let name = if name.is_empty() {
            address.rsplit_once('@').map_or("", |(_, domain)| domain)
        } else {
            name
        };
        let id = MailAccountId::random();
        let account = MailAccount {
            name: named(name)?,
            user: user.to_owned(),
            password: inner
                .accounts
                .vault()?
                .seal(&password_id(&id), &new.password)?,
            id: id.clone(),
            person_id: person,
            address,
            imap,
            smtp,
            uid_validity: None,
            last_uid: None,
            error: None,
            google: false,
            microsoft: false,
            signature: String::new(),
            other_address: String::new(),
            use_other: false,
        };
        inner.keep_mail_account(account).await
    }

    /// # Errors
    ///
    /// Fails when the person has no such account.
    pub async fn remove_mail_account(
        &self,
        person: PersonId,
        id: MailAccountId,
    ) -> Result<(), CoreError> {
        self.inner
            .store
            .remove_mail_account(person.clone(), id.clone())
            .await?;
        let mail = &self.inner.mail;
        // Nothing done under this lock can panic. It ends with the line: what is awaited next must
        // not hold it.
        mail.open
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&id);
        self.inner.app_logins_left(&person).await?;
        self.inner.tell(Event::Mail);
        Ok(())
    }

    /// Looks at the inbox of every account of a person now.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read or written. An account that does not answer is told
    /// of with it, not here.
    pub async fn refresh_mail(&self, person: PersonId) -> Result<(), CoreError> {
        for account in self.inner.store.mail_accounts(Some(person)).await? {
            self.inner.look_at_mail(account).await?;
        }
        Ok(())
    }
}
