//! What a connector that signed in keeps: its client and its tokens, sealed by the vault, renewed
//! before they end and after the connector refuses them, one renewal at a time.

use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
};

use anarchy_line::entry::Provider;
use anarchy_store::{ConnectorId, StoreError};
use anarchy_tools::{Address, AuthServer, Client, Granted, Oauth, OauthError};
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;

use crate::{CoreError, Inner, connectors::Link, log, now, vault::Secret};

/// A token this close to its end is renewed before it is used.
const RENEW_BEFORE_MS: i64 = 60_000;

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Login {
    /// The connector it was made for: a token goes nowhere else.
    pub(crate) address: String,
    pub(crate) resource: String,
    pub(crate) server: AuthServer,
    pub(crate) client: Client,
    /// Where the client was registered to send the browser back. Absent for one the person typed.
    pub(crate) redirect: Option<String>,
    pub(crate) tokens: Option<Tokens>,
    /// The tokens were refused for good: the person has to sign in again.
    pub(crate) lost: bool,
    /// It was entered by our one registration, whose client has no secret here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) central: Option<Provider>,
}

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Tokens {
    pub(crate) access: String,
    pub(crate) refresh: Option<String>,
    pub(crate) expires_at: Option<i64>,
}

impl Tokens {
    /// A server that rotates sends a new refresh token; one that does not, keeps the old good.
    pub(crate) fn new(granted: Granted, refresh: Option<String>) -> Self {
        let expires_at = granted.expires_in.map(|seconds| {
            let lasts = i64::try_from(seconds).unwrap_or(i64::MAX);
            now().saturating_add(lasts.saturating_mul(1000))
        });
        Self {
            access: granted.access,
            refresh: granted.refresh.or(refresh),
            expires_at,
        }
    }
}

/// The login of one connector at one address, which every link to it shares, so that two never
/// renew the same token.
pub(crate) struct Held {
    pub(crate) address: String,
    pub(crate) login: Mutex<Option<Login>>,
    /// Grows with every change of the tokens, so that a link knows it has an old one.
    renewals: AtomicU64,
    /// The last renewal got no answer: a token refused since is not a sign-in that ended.
    unreached: AtomicBool,
}

impl std::fmt::Debug for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Held(..)")
    }
}

impl Held {
    pub(crate) fn new(address: String, login: Option<Login>) -> Self {
        Self {
            address,
            login: Mutex::new(login),
            renewals: AtomicU64::new(0),
            unreached: AtomicBool::new(false),
        }
    }

    pub(crate) fn renewals(&self) -> u64 {
        self.renewals.load(Ordering::Acquire)
    }

    pub(crate) fn changed(&self) {
        self.renewals.fetch_add(1, Ordering::AcqRel);
    }

    pub(crate) fn unreached(&self) -> bool {
        self.unreached.load(Ordering::Acquire)
    }

    /// Whether there is a token to use.
    pub(crate) async fn has_token(&self) -> bool {
        let login = self.login.lock().await;
        login.as_ref().is_some_and(|login| login.tokens.is_some())
    }
}

/// What a login is sealed under.
fn login_id(id: &ConnectorId) -> String {
    format!("login:{id}")
}

impl Inner {
    /// The one login of a connector that is in use, read from the database the first time.
    pub(crate) async fn held(&self, id: &ConnectorId, address: &str) -> Arc<Held> {
        if let Some(held) = self.connectors.held(id, address) {
            return held;
        }
        let login = match self.kept_login(id, address).await {
            Ok(login) => login,
            Err(error) => {
                log("could not read a sign-in", &error);
                None
            }
        };
        self.connectors
            .hold(id, Arc::new(Held::new(address.to_owned(), login)))
    }

    async fn kept_login(
        &self,
        id: &ConnectorId,
        address: &str,
    ) -> Result<Option<Login>, CoreError> {
        let Some(sealed) = self.store.login(id.clone()).await? else {
            return Ok(None);
        };
        let opened = self.accounts.vault()?.unseal(&login_id(id), &sealed)?;
        let login: Login = serde_json::from_str(opened.expose()).map_err(|_| CoreError::Crypto)?;
        Ok((login.address == address).then_some(login))
    }

    pub(crate) async fn keep_login(
        &self,
        id: &ConnectorId,
        login: &Login,
    ) -> Result<(), CoreError> {
        let text = serde_json::to_string(login).map_err(|_| CoreError::Crypto)?;
        let sealed = self
            .accounts
            .vault()?
            .seal(&login_id(id), &Secret::new(text))?;
        let signed_in = login.tokens.is_some();
        self.store
            .set_login(id.clone(), Some((sealed, signed_in)))
            .await?;
        Ok(())
    }

    /// Forgets the tokens here and asks the server to forget them too.
    pub(crate) async fn revoke(&self, address: &Address, login: &mut Login) {
        let Some(tokens) = login.tokens.take() else {
            return;
        };
        match self.revoked_by_the_service(login, &tokens.access).await {
            Ok(true) => return,
            Ok(false) => {}
            Err(error) => return log("could not take back a token", &error),
        }
        let oauth = Oauth::new(self.connectors.guarded.clone(), address.clone());
        // The refresh token first: without it the access token ends on its own.
        for token in tokens.refresh.iter().chain([&tokens.access]) {
            if let Err(error) = oauth.revoke(&login.server, &login.client, token).await {
                log("could not take back a token", &error);
            }
        }
    }

    /// Drops the login of a connector that is gone, or no longer the one it was made for.
    pub(crate) async fn forget_login(&self, id: &ConnectorId) -> Result<(), CoreError> {
        let held = self.connectors.let_go(id);
        if let Some(held) = held {
            let mut login = held.login.lock().await;
            if let Some(mut login) = login.take()
                && let Ok(address) = Address::parse(&login.address)
            {
                self.spare_the_grant(id, &mut login).await?;
                self.revoke(&address, &mut login).await;
            }
            held.changed();
        }
        match self.store.set_login(id.clone(), None).await {
            Ok(()) | Err(StoreError::NotFound(_)) => Ok(()),
            Err(error) => Err(error.into()),
        }
    }

    /// Leaves the server of a link with a token that will still do for a moment. `refused` is what
    /// was returned when the server refused the one in use. Returns which token is in use now.
    pub(crate) async fn authorize(self: &Arc<Self>, link: &Arc<Link>, refused: Option<u64>) -> u64 {
        if link.typed_key {
            return 0;
        }
        let inner = Arc::clone(self);
        let renewing = Arc::clone(link);
        let before = link.held.renewals();
        // Not given up with the turn: a new refresh token that is not kept is a connection lost.
        let renewed = self
            .tasks
            .spawn(async move { inner.renew(&renewing, refused, before).await });
        if let Err(error) = renewed.await {
            log("could not renew a sign-in", &error);
        }
        link.install().await
    }

    async fn renew(&self, link: &Link, refused: Option<u64>, before: u64) {
        let held = &link.held;
        let mut kept = held.login.lock().await;
        // Another renewed while this one waited its turn: that answers for both.
        if held.renewals() != before {
            return;
        }
        let Some(login) = kept.as_mut() else {
            return;
        };
        let Some(tokens) = login.tokens.clone() else {
            return;
        };
        // A token refused before the last renewal says nothing of the one in use.
        let refused = refused.is_some_and(|seen| seen == before);
        let ending = tokens
            .expires_at
            .is_some_and(|at| at.saturating_sub(now()) < RENEW_BEFORE_MS);
        if !(refused || ending) {
            return;
        }
        match &tokens.refresh {
            Some(refresh) => {
                // Only one that leads somewhere has a sign-in.
                let Some(address) = link.address.clone() else {
                    return;
                };
                let renewed = self.refreshed(login, address, refresh).await;
                let unreached = matches!(renewed, Err(OauthError::Unreachable));
                held.unreached.store(unreached, Ordering::Release);
                match renewed {
                    Ok(granted) => {
                        login.tokens = Some(Tokens::new(granted, tokens.refresh.clone()))
                    }
                    Err(OauthError::Refused) => {
                        login.tokens = None;
                        login.lost = true;
                    }
                    // Anything else may pass: the tokens stay, and the next use tries again.
                    Err(error) => return log("could not renew a sign-in", &error),
                }
            }
            None if refused => {
                login.tokens = None;
                login.lost = true;
            }
            None => return,
        }
        held.changed();
        if let Err(error) = self.keep_login(&link.id, login).await {
            log("could not keep a sign-in", &error);
        }
    }
}
