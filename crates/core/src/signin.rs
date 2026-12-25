//! Signing in to a connector in a browser: from the click of the person to the code the
//! authorization server sends back with them.

use std::{
    collections::HashMap,
    sync::{MutexGuard, PoisonError},
    time::Instant,
};

use anarchy_store::{BrowserId, Connector, ConnectorError, ConnectorId, StoreError};
use anarchy_tools::{
    Address, AuthServer, Client, Oauth, OauthError, Pkce, Reach, authorize_url, decode_query,
    random_token,
};

use crate::{
    Core, CoreError, Event, Inner,
    logins::{Login, Tokens},
    vault::Secret,
};

/// Sign-ins waiting at once, so that asking over and over takes no more memory.
const MOST: usize = 32;
const LONGEST_CLIENT: usize = 2_000;
/// Where the browser comes back, at the address it is using.
pub const RETURN_PATH: &str = "/oauth/return";
/// Where the document about this program is, at a server reachable from the web.
pub const CLIENT_PATH: &str = "/oauth/client.json";

/// What the person does next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignInStep {
    /// Goes to the server, shown by its host. `state` names this try.
    Visit { state: String, host: String },
    /// The server registers nobody by itself: an id of a client has to be typed. `redirect` is
    /// what to register it with.
    NeedsClient { redirect: String },
}

/// A client the person registered by hand.
#[derive(Debug)]
pub struct TypedClient {
    pub id: String,
    pub secret: Option<Secret>,
}

/// What proves that the one coming back is the one who left.
#[derive(Debug, Clone, Copy)]
pub enum Holder<'a> {
    /// The browser asking, already in.
    Browser(&'a BrowserId),
    /// The value only the browser that began has.
    Nonce(&'a str),
}

/// What the authorization server sent the browser back with.
#[derive(Debug)]
pub struct Returned {
    state: String,
    code: Option<String>,
    issuer: Option<String>,
    refused: bool,
}

impl Returned {
    /// Names the sign-in it claims to finish.
    #[must_use]
    pub fn state(&self) -> &str {
        &self.state
    }

    /// Out of the address the browser came back to, or of its query.
    #[must_use]
    pub fn read(address: &str) -> Option<Self> {
        let mut query = decode_query(address);
        Some(Self {
            state: query.remove("state")?,
            code: query.remove("code"),
            issuer: query.remove("iss"),
            refused: query.contains_key("error"),
        })
    }
}

/// A sign-in the person has begun.
pub(crate) struct Flow {
    connector_id: ConnectorId,
    browser: BrowserId,
    nonce: String,
    verifier: String,
    redirect: String,
    url: String,
    login: Login,
    since: Instant,
}

impl std::fmt::Debug for Flow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Flow(..)")
    }
}

pub(crate) type Flows = HashMap<String, Flow>;

const GONE: CoreError = CoreError::Invalid("this sign-in is not waiting anymore");

impl Inner {
    fn flows(&self) -> MutexGuard<'_, Flows> {
        let mut flows = self
            .connectors
            .flows
            .lock()
            // Nothing done under this lock can panic.
            .unwrap_or_else(PoisonError::into_inner);
        let lasts = self.connectors.sign_in_lasts;
        flows.retain(|_, flow| flow.since.elapsed() < lasts);
        flows
    }

    pub(crate) async fn connector(&self, id: &ConnectorId) -> Result<Connector, CoreError> {
        let connectors = self.store.connectors().await?;
        let found = connectors.into_iter().find(|one| one.id == *id);
        found.ok_or(StoreError::NotFound("connector").into())
    }
}

impl Core {
    /// Finds where to sign in to a connector and gets a client ready. `origin` is the address of
    /// the server the browser is using, where it comes back to.
    ///
    /// # Errors
    ///
    /// Fails when the connector takes a key, has nowhere to sign in, or does not answer.
    pub async fn begin_sign_in(
        &self,
        id: ConnectorId,
        browser: BrowserId,
        origin: &str,
        typed: Option<TypedClient>,
    ) -> Result<SignInStep, CoreError> {
        self.inner.of_the_owners(&id).await?;
        let connector = self.inner.connector(&id).await?;
        self.begin(connector, browser, origin, typed).await
    }

    pub(crate) async fn begin(
        &self,
        connector: Connector,
        browser: BrowserId,
        origin: &str,
        typed: Option<TypedClient>,
    ) -> Result<SignInStep, CoreError> {
        let inner = &self.inner;
        if connector.key.is_some() {
            return Err(CoreError::Invalid("this connector takes a key"));
        }
        let address = crate::connectors::address(&connector.address)?;
        let oauth = Oauth::new(inner.connectors.guarded.clone(), address.clone());
        let link = inner.link_of(&connector).await?;
        // A list was asked for without a token when it was added; one that is off is asked now.
        if link.server.challenge().is_none() {
            let _ = link.server.tools().await;
        }
        let challenge = link.server.challenge();
        let found = oauth.discover(challenge.as_ref()).await.map_err(failed)?;
        let redirect = format!("{origin}{RETURN_PATH}");
        let id = connector.id.clone();
        let kept = inner.held(&id, &connector.address).await;
        let kept = kept.login.lock().await.clone();
        let chosen = match typed {
            Some(typed) => Some((client_of(typed)?, None)),
            None => choose(&oauth, &found.server, kept, origin, &redirect).await?,
        };
        let Some((client, registered_for)) = chosen else {
            return Ok(SignInStep::NeedsClient { redirect });
        };
        let pkce = Pkce::new().map_err(failed)?;
        let state = random_token().map_err(failed)?;
        let nonce = random_token().map_err(failed)?;
        let url = authorize_url(
            &found.server,
            &client.id,
            &redirect,
            &found.resource,
            found.scope.as_deref(),
            &state,
            &pkce,
        );
        let host = Address::parse(&found.server.authorization_endpoint)
            .map(|endpoint| endpoint.host().to_owned())
            .map_err(|_| CoreError::Invalid("this address cannot be used"))?;
        let flow = Flow {
            connector_id: id,
            browser,
            nonce,
            verifier: pkce.verifier,
            redirect,
            url,
            login: Login {
                address: connector.address,
                resource: found.resource,
                server: found.server,
                client,
                redirect: registered_for,
                tokens: None,
                lost: false,
            },
            since: Instant::now(),
        };
        let mut flows = inner.flows();
        if flows.len() >= MOST {
            let oldest = flows.iter().min_by_key(|(_, flow)| flow.since);
            if let Some(oldest) = oldest.map(|(state, _)| state.clone()) {
                flows.remove(&oldest);
            }
        }
        flows.insert(state.clone(), flow);
        Ok(SignInStep::Visit { state, host })
    }

    /// Where to send the browser that began this, and the value it has to bring back.
    #[must_use]
    pub fn sign_in_page(&self, state: &str, browser: &BrowserId) -> Option<(String, String)> {
        let flows = self.inner.flows();
        let flow = flows.get(state).filter(|flow| flow.browser == *browser)?;
        Some((flow.url.clone(), flow.nonce.clone()))
    }

    /// Takes the tokens for what the browser came back with.
    ///
    /// # Errors
    ///
    /// Fails when this is not a sign-in the holder began, it is over or was used, the server said
    /// no or names another, or does not give the tokens.
    pub async fn finish_sign_in(
        &self,
        returned: Returned,
        holder: Holder<'_>,
    ) -> Result<(), CoreError> {
        let inner = &self.inner;
        let flow = {
            let mut flows = inner.flows();
            let theirs = flows.get(&returned.state).is_some_and(|flow| match holder {
                Holder::Browser(browser) => flow.browser == *browser,
                Holder::Nonce(nonce) => flow.nonce == nonce,
            });
            // Removed at once: each state is taken only once.
            theirs
                .then(|| flows.remove(&returned.state))
                .flatten()
                .ok_or(GONE)?
        };
        // One who ended their session no longer signs in.
        let browsers = self.browsers().await?;
        if !browsers.iter().any(|one| one.id == flow.browser) {
            return Err(GONE);
        }
        let mut login = flow.login;
        let server = &login.server;
        // Judged before anything else of the answer is read (RFC 9207).
        let from_another = returned
            .issuer
            .as_ref()
            .map_or(server.says_issuer, |issuer| *issuer != server.issuer);
        if from_another {
            return Err(CoreError::Invalid("another server sent the browser back"));
        }
        let code = returned
            .code
            .filter(|_| !returned.refused)
            .ok_or(CoreError::NotSignedIn)?;
        let connector = inner.connector(&flow.connector_id).await?;
        if connector.address != login.address {
            return Err(GONE);
        }
        let address = crate::connectors::address(&login.address)?;
        let granted = Oauth::new(inner.connectors.guarded.clone(), address)
            .exchange(
                &login.server,
                &login.client,
                &code,
                &flow.verifier,
                &flow.redirect,
                &login.resource,
            )
            .await
            .map_err(failed)?;
        login.tokens = Some(Tokens::new(granted, None));
        let id = connector.id.clone();
        let held = inner.held(&id, &connector.address).await;
        {
            let mut kept = held.login.lock().await;
            inner.keep_login(&id, &login).await?;
            *kept = Some(login);
            held.changed();
        }
        inner.signed_in(&connector).await?;
        inner.tell(Event::Connectors);
        inner.service_linked(&id).await;
        Ok(())
    }

    /// Forgets the tokens of a connector here, and takes them back at the server when it can.
    ///
    /// # Errors
    ///
    /// Fails when the connector does not exist or the database cannot be written.
    pub async fn sign_out(&self, id: ConnectorId) -> Result<(), CoreError> {
        let inner = &self.inner;
        inner.of_the_owners(&id).await?;
        let connector = inner.connector(&id).await?;
        let address = crate::connectors::address(&connector.address)?;
        let held = inner.held(&id, &connector.address).await;
        {
            let mut kept = held.login.lock().await;
            if let Some(login) = kept.as_mut() {
                inner.revoke(&address, login).await;
                login.lost = false;
                inner.keep_login(&id, login).await?;
            }
            held.changed();
        }
        inner.signed_out(&id, ConnectorError::SignIn).await?;
        inner.tell(Event::Connectors);
        Ok(())
    }
}

/// The client to sign in with: the one of before, then the document of this program where the
/// server takes it, then one registered now. None when the person has to type one.
async fn choose(
    oauth: &Oauth,
    server: &AuthServer,
    kept: Option<Login>,
    origin: &str,
    redirect: &str,
) -> Result<Option<(Client, Option<String>)>, CoreError> {
    let kept = kept.filter(|kept| {
        let fits = match &kept.redirect {
            // One registered by this program is not trusted after its tokens were refused.
            Some(for_redirect) => for_redirect == redirect && !kept.lost,
            None => true,
        };
        fits && kept.server.issuer == server.issuer
    });
    if let Some(kept) = kept {
        return Ok(Some((kept.client, kept.redirect)));
    }
    let origin_address = Address::parse(origin);
    let reach = origin_address.map(|address| address.reach());
    let reachable = origin.starts_with("https://") && reach == Ok(Reach::World);
    if server.takes_metadata_documents && reachable {
        let client = Client {
            id: format!("{origin}{CLIENT_PATH}"),
            secret: None,
        };
        return Ok(Some((client, Some(redirect.to_owned()))));
    }
    if server.registration_endpoint.is_none() {
        return Ok(None);
    }
    match oauth
        .register(server, redirect, reach == Ok(Reach::Machine))
        .await
    {
        Ok(client) => Ok(Some((client, Some(redirect.to_owned())))),
        Err(OauthError::Unreachable) => Err(CoreError::Offline),
        Err(_) => Ok(None),
    }
}

/// The document a server that takes one reads about this program, at `origin`.
#[must_use]
pub fn client_document(origin: &str) -> serde_json::Value {
    serde_json::json!({
        "client_id": format!("{origin}{CLIENT_PATH}"),
        "client_name": "anarchy-bot",
        "redirect_uris": [format!("{origin}{RETURN_PATH}")],
        "grant_types": ["authorization_code", "refresh_token"],
        "response_types": ["code"],
        "token_endpoint_auth_method": "none",
    })
}

fn client_of(typed: TypedClient) -> Result<Client, CoreError> {
    let fits = |text: &str| {
        (1..=LONGEST_CLIENT).contains(&text.len())
            && text.bytes().all(|byte| byte.is_ascii_graphic())
    };
    let secret = typed
        .secret
        .map(|secret| secret.expose().to_owned())
        .filter(|secret| !secret.is_empty());
    if !fits(&typed.id) || secret.as_deref().is_some_and(|secret| !fits(secret)) {
        return Err(CoreError::Invalid("this client cannot be used"));
    }
    Ok(Client {
        id: typed.id,
        secret,
    })
}

fn failed(error: OauthError) -> CoreError {
    match error {
        OauthError::Unreachable => CoreError::Offline,
        OauthError::Refused => CoreError::NotSignedIn,
        OauthError::Unreadable | OauthError::Forbidden => {
            CoreError::Invalid("the connector cannot be signed in to")
        }
    }
}
