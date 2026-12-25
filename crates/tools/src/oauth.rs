//! The part of OAuth a connector asks of who uses it, as the authorization part of the MCP
//! specification of 2026-07-28 says: finding where to sign in, registering, and tokens. Every
//! address of a document is held to the wall of `wall.rs`, nothing is followed, and every answer
//! is bounded.

use std::{collections::HashMap, fmt, time::Duration};

use base64::{
    Engine as _, engine::general_purpose::STANDARD, engine::general_purpose::URL_SAFE_NO_PAD,
};
use http_body_util::Full;
use hyper::{
    HeaderMap, Method, Request, StatusCode,
    body::Bytes,
    header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE, HeaderValue, WWW_AUTHENTICATE},
};
use ring::{
    digest,
    rand::{SecureRandom, SystemRandom},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::json;
use tokio::time::timeout;

use crate::{
    Address, Http,
    http::read_body,
    text::{clean, cut},
};

const PATIENCE: Duration = Duration::from_secs(10);
/// The most a document or an answer may weigh.
const LARGEST: usize = 64 * 1024;
/// The most a token may, which goes in every request that follows.
const LONGEST_TOKEN: usize = 8 * 1024;
const LONGEST_SCOPE: usize = 1_000;
const LONGEST_ID: usize = 2_000;
/// Enough for a verifier or a state to be impossible to guess.
const RANDOM_BYTES: usize = 32;
const WELL_KNOWN: &str = "/.well-known/";
const FORM: &str = "application/x-www-form-urlencoded";

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum OauthError {
    /// Nothing came back, or what came says the server is not well: worth trying again.
    #[error("the authorization server did not answer")]
    Unreachable,
    /// It heard and said no.
    #[error("the authorization server refused")]
    Refused,
    #[error("the authorization server answered something that does not follow the protocol")]
    Unreadable,
    /// A document asks for something no connector of this kind may reach.
    #[error("the authorization server points somewhere it may not")]
    Forbidden,
}

/// What a `401` says of who is calling.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Challenge {
    /// Where the metadata of the protected resource is.
    pub metadata: Option<String>,
    pub scope: Option<String>,
}

impl Challenge {
    pub(crate) fn read(headers: &HeaderMap) -> Self {
        let mut challenge = Self::default();
        for value in headers.get_all(WWW_AUTHENTICATE) {
            let Ok(value) = value.to_str() else {
                continue;
            };
            challenge.metadata = challenge
                .metadata
                .or_else(|| parameter(value, "resource_metadata"));
            challenge.scope = challenge.scope.or_else(|| parameter(value, "scope"));
        }
        challenge
    }
}

/// The value of `name` in a list of `name="value"` or `name=value`.
fn parameter(header: &str, name: &str) -> Option<String> {
    let lower = header.to_ascii_lowercase();
    let mut from = 0;
    while let Some(found) = lower[from..].find(name) {
        let start = from + found;
        from = start + name.len();
        // `error_scope` is another parameter.
        let alone =
            start == 0 || lower[..start].ends_with([' ', ',']) || lower[..start].ends_with('\t');
        let rest = header[from..].trim_start();
        let Some(rest) = rest.strip_prefix('=').filter(|_| alone) else {
            continue;
        };
        let rest = rest.trim_start();
        let value = match rest.strip_prefix('"') {
            Some(quoted) => quoted.split('"').next()?,
            None => rest.split([',', ' ']).next()?,
        };
        return (!value.is_empty()).then(|| value.to_owned());
    }
    None
}

/// What a server says of itself, kept once read. Every address is checked again when used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthServer {
    pub issuer: String,
    pub authorization_endpoint: String,
    pub token_endpoint: String,
    pub registration_endpoint: Option<String>,
    pub revocation_endpoint: Option<String>,
    /// It names itself when it sends the browser back.
    pub says_issuer: bool,
    /// It takes the address of a document about the client as its id.
    pub takes_metadata_documents: bool,
    /// Who has a secret sends it in the form, and not in the header.
    pub secret_in_body: bool,
}

/// What a connector protects and where to sign in to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Protected {
    /// What the tokens are asked for, and the only place they go to.
    pub resource: String,
    pub server: AuthServer,
    pub scope: Option<String>,
}

/// Who asks, as the authorization server knows it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Client {
    pub id: String,
    pub secret: Option<String>,
}

impl fmt::Debug for Client {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Client(..)")
    }
}

/// The tokens an authorization server gave.
#[derive(Clone, PartialEq, Eq)]
pub struct Granted {
    pub access: String,
    pub refresh: Option<String>,
    /// Seconds from now.
    pub expires_in: Option<u64>,
    /// Says who signed in, where that was asked for.
    pub id_token: Option<String>,
}

impl fmt::Debug for Granted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Granted(..)")
    }
}

/// The verifier kept back and the challenge sent ahead.
#[derive(Debug, Clone)]
pub struct Pkce {
    pub verifier: String,
    pub challenge: String,
}

impl Pkce {
    /// # Errors
    ///
    /// Fails when the system has no random numbers.
    pub fn new() -> Result<Self, OauthError> {
        let verifier = random_token()?;
        let hashed = digest::digest(&digest::SHA256, verifier.as_bytes());
        Ok(Self {
            challenge: URL_SAFE_NO_PAD.encode(hashed),
            verifier,
        })
    }
}

/// Letters no one can guess.
///
/// # Errors
///
/// Fails when the system has no random numbers.
pub fn random_token() -> Result<String, OauthError> {
    let mut bytes = [0; RANDOM_BYTES];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| OauthError::Unreadable)?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

/// What the address to sign in asks for, besides who asks and where the browser comes back.
#[derive(Debug, Clone, Copy, Default)]
pub struct Asked<'a> {
    /// What the tokens are for; empty where a service takes no such word.
    pub resource: &'a str,
    pub scope: Option<&'a str>,
    /// What a service takes besides the standard.
    pub extra: &'a [(&'a str, &'a str)],
}

/// The address the browser is sent to, to sign in.
#[must_use]
pub fn authorize_url(
    server: &AuthServer,
    client_id: &str,
    redirect: &str,
    asked: Asked<'_>,
    state: &str,
    pkce: &Pkce,
) -> String {
    let mut pairs = vec![
        ("response_type", "code"),
        ("client_id", client_id),
        ("redirect_uri", redirect),
        ("state", state),
        ("code_challenge", &pkce.challenge),
        ("code_challenge_method", "S256"),
    ];
    pairs.extend(named(asked.resource).map(|resource| ("resource", resource)));
    pairs.extend(asked.scope.map(|scope| ("scope", scope)));
    pairs.extend_from_slice(asked.extra);
    let endpoint = &server.authorization_endpoint;
    let join = if endpoint.contains('?') { '&' } else { '?' };
    format!("{endpoint}{join}{}", form(&pairs))
}

/// The parameters of an address, whole or just its query.
#[must_use]
pub fn decode_query(address: &str) -> HashMap<String, String> {
    let query = address.split_once('?').map_or(address, |(_, query)| query);
    let query = query.split('#').next().unwrap_or_default();
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .filter_map(|(name, value)| Some((decode(name)?, decode(value)?)))
        .collect()
}

fn decode(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.bytes();
    while let Some(byte) = rest.next() {
        match byte {
            b'+' => bytes.push(b' '),
            b'%' => {
                let digit = |byte: u8| char::from(byte).to_digit(16);
                let (high, low) = (digit(rest.next()?)?, digit(rest.next()?)?);
                bytes.push(u8::try_from(high * 16 + low).ok()?);
            }
            other => bytes.push(other),
        }
    }
    String::from_utf8(bytes).ok()
}

pub(crate) fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

pub(crate) fn form(pairs: &[(&str, &str)]) -> String {
    let pairs: Vec<_> = pairs
        .iter()
        .map(|(name, value)| format!("{}={}", encode(name), encode(value)))
        .collect();
    pairs.join("&")
}

/// Speaks to the authorization server of one connector.
#[derive(Debug, Clone)]
pub struct Oauth {
    /// Made with [`Http::guarded`].
    http: Http,
    connector: Address,
}

#[derive(Deserialize)]
struct ResourceMetadata {
    resource: String,
    #[serde(default)]
    authorization_servers: Vec<String>,
    #[serde(default)]
    scopes_supported: Vec<String>,
}

#[derive(Deserialize)]
struct ServerMetadata {
    issuer: String,
    authorization_endpoint: String,
    token_endpoint: String,
    registration_endpoint: Option<String>,
    revocation_endpoint: Option<String>,
    #[serde(default)]
    code_challenge_methods_supported: Vec<String>,
    token_endpoint_auth_methods_supported: Option<Vec<String>>,
    #[serde(default)]
    authorization_response_iss_parameter_supported: bool,
    #[serde(default)]
    client_id_metadata_document_supported: bool,
}

#[derive(Deserialize)]
struct Registered {
    client_id: String,
    client_secret: Option<String>,
}

#[derive(Deserialize)]
struct TokenAnswer {
    access_token: String,
    #[serde(default)]
    token_type: String,
    refresh_token: Option<String>,
    expires_in: Option<u64>,
    id_token: Option<String>,
}

impl Oauth {
    #[must_use]
    pub fn new(guarded: Http, connector: Address) -> Self {
        Self {
            http: guarded,
            connector,
        }
    }

    /// An address of a document, refused when it reaches nearer than the connector, or goes in the
    /// open anywhere but to this machine. All are when the connector itself is spoken to in the
    /// open: whoever stands in the way could name a server it trusts and take the token.
    fn permitted(&self, text: &str) -> Result<Address, OauthError> {
        let address = Address::parse(text).map_err(|_| OauthError::Forbidden)?;
        let encrypted = text.starts_with("https://");
        let reach = address.reach();
        let inward = reach < self.connector.reach();
        let open = !encrypted
            && !(reach == crate::Reach::Machine && self.connector.reach() == crate::Reach::Machine);
        // IP literals skip the resolver, so they are judged here.
        let host = address.host();
        let bare = host.trim_start_matches('[').trim_end_matches(']');
        let hidden = bare
            .parse()
            .is_ok_and(|ip| !crate::wall::may_resolve_to(host, ip));
        if inward || open || hidden || !self.connector.may_carry_a_key() {
            return Err(OauthError::Forbidden);
        }
        Ok(address)
    }

    /// Where to sign in to the connector, and what for.
    ///
    /// # Errors
    ///
    /// Fails when it has no metadata of the kind, or what it says cannot be used.
    pub async fn discover(&self, challenge: Option<&Challenge>) -> Result<Protected, OauthError> {
        let (metadata, resource_path) = self.resource_metadata(challenge).await?;
        if !self.covers(&resource_path) {
            return Err(OauthError::Forbidden);
        }
        let issuer = metadata
            .authorization_servers
            .into_iter()
            .next()
            .ok_or(OauthError::Unreadable)?;
        let server = self.server_metadata(&issuer).await?;
        let scope = challenge
            .and_then(|challenge| challenge.scope.clone())
            .or_else(|| {
                let supported = metadata.scopes_supported.join(" ");
                (!supported.is_empty()).then_some(supported)
            })
            .map(|scope| cut(clean(&scope).into_owned(), LONGEST_SCOPE));
        Ok(Protected {
            resource: metadata.resource,
            server,
            scope,
        })
    }

    /// The metadata of the connector, from where its `401` said, or from the well-known places.
    async fn resource_metadata(
        &self,
        challenge: Option<&Challenge>,
    ) -> Result<(ResourceMetadata, String), OauthError> {
        let named = challenge.and_then(|challenge| challenge.metadata.clone());
        let addresses = match named {
            Some(named) => vec![named],
            None => {
                let (origin, path) = origin_and_path(&self.connector);
                let well = format!("{origin}{WELL_KNOWN}oauth-protected-resource");
                let mut addresses = vec![well.clone()];
                if !path.is_empty() {
                    addresses.insert(0, format!("{well}{path}"));
                }
                addresses
            }
        };
        let metadata: ResourceMetadata = self.first_of(&addresses).await?;
        let resource = metadata.resource.clone();
        Ok((metadata, resource))
    }

    /// Whether what the metadata says it protects is the connector: the same server, and a path
    /// the connector's is under. Anything else would have a token asked for one place and sent to
    /// another.
    fn covers(&self, resource: &str) -> bool {
        let Ok(resource) = Address::parse(resource) else {
            return false;
        };
        let (origin, path) = origin_and_path(&resource);
        let (own_origin, own_path) = origin_and_path(&self.connector);
        let under = own_path == path
            || own_path
                .strip_prefix(&path)
                .is_some_and(|rest| rest.starts_with('/'));
        origin.eq_ignore_ascii_case(&own_origin) && under
    }

    async fn server_metadata(&self, issuer: &str) -> Result<AuthServer, OauthError> {
        let address = self.permitted(issuer)?;
        if issuer.contains(['?', '#']) {
            return Err(OauthError::Forbidden);
        }
        let (origin, path) = origin_and_path(&address);
        let inserted = |kind: &str| format!("{origin}{WELL_KNOWN}{kind}{path}");
        let mut addresses = vec![
            inserted("oauth-authorization-server"),
            inserted("openid-configuration"),
        ];
        if !path.is_empty() {
            addresses.push(format!("{origin}{path}{WELL_KNOWN}openid-configuration"));
        }
        let metadata: ServerMetadata = self.first_of(&addresses).await?;
        // The one that says it must be the one that was asked for, or another could speak for it.
        if metadata.issuer != issuer {
            return Err(OauthError::Forbidden);
        }
        // Without it there is no proof that the code came back to who asked.
        if !metadata
            .code_challenge_methods_supported
            .iter()
            .any(|method| method == "S256")
        {
            return Err(OauthError::Unreadable);
        }
        let endpoints = [
            Some(&metadata.authorization_endpoint),
            Some(&metadata.token_endpoint),
            metadata.registration_endpoint.as_ref(),
            metadata.revocation_endpoint.as_ref(),
        ];
        for endpoint in endpoints.into_iter().flatten() {
            self.permitted(endpoint)?;
        }
        let secret_in_body =
            metadata
                .token_endpoint_auth_methods_supported
                .is_some_and(|methods| {
                    let has = |name: &str| methods.iter().any(|method| method == name);
                    !has("client_secret_basic") && has("client_secret_post")
                });
        Ok(AuthServer {
            issuer: metadata.issuer,
            authorization_endpoint: metadata.authorization_endpoint,
            token_endpoint: metadata.token_endpoint,
            registration_endpoint: metadata.registration_endpoint,
            revocation_endpoint: metadata.revocation_endpoint,
            says_issuer: metadata.authorization_response_iss_parameter_supported,
            takes_metadata_documents: metadata.client_id_metadata_document_supported,
            secret_in_body,
        })
    }

    /// Registers this program at the server (RFC 7591). `native` says the browser comes back to
    /// this machine.
    ///
    /// # Errors
    ///
    /// Fails when there is nowhere to register, or it is not accepted.
    pub async fn register(
        &self,
        server: &AuthServer,
        redirect: &str,
        native: bool,
    ) -> Result<Client, OauthError> {
        let endpoint = server.registration_endpoint.as_deref();
        let endpoint = self.permitted(endpoint.ok_or(OauthError::Unreadable)?)?;
        let body = json!({
            "client_name": "anarchy-bot",
            "redirect_uris": [redirect],
            "grant_types": ["authorization_code", "refresh_token"],
            "response_types": ["code"],
            "token_endpoint_auth_method": "none",
            "application_type": if native { "native" } else { "web" },
        });
        let body = serde_json::to_vec(&body).map_err(|_| OauthError::Unreadable)?;
        let request = request(Method::POST, &endpoint).header(CONTENT_TYPE, "application/json");
        let registered: Registered = self.answer(request, body).await?;
        let client = Client {
            id: registered.client_id,
            secret: registered.client_secret,
        };
        let fits = |text: &str| text.len() <= LONGEST_ID && is_visible(text);
        if !fits(&client.id) || client.secret.as_deref().is_some_and(|secret| !fits(secret)) {
            return Err(OauthError::Unreadable);
        }
        Ok(client)
    }

    /// Changes the code the browser came back with for tokens.
    ///
    /// # Errors
    ///
    /// Fails when the server does not give them.
    pub async fn exchange(
        &self,
        server: &AuthServer,
        client: &Client,
        code: &str,
        verifier: &str,
        redirect: &str,
        resource: &str,
    ) -> Result<Granted, OauthError> {
        let mut pairs = vec![
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect),
            ("code_verifier", verifier),
        ];
        pairs.extend(named(resource).map(|resource| ("resource", resource)));
        self.tokens(server, client, pairs).await
    }

    /// New tokens for a refresh token.
    ///
    /// # Errors
    ///
    /// Fails with [`OauthError::Refused`] when it will never give any for this one.
    pub async fn refresh(
        &self,
        server: &AuthServer,
        client: &Client,
        refresh: &str,
        resource: &str,
    ) -> Result<Granted, OauthError> {
        let mut pairs = vec![("grant_type", "refresh_token"), ("refresh_token", refresh)];
        pairs.extend(named(resource).map(|resource| ("resource", resource)));
        self.tokens(server, client, pairs).await
    }

    /// Asks the server to forget a token (RFC 7009), when it has where.
    ///
    /// # Errors
    ///
    /// Fails when the server does not answer that it did.
    pub async fn revoke(
        &self,
        server: &AuthServer,
        client: &Client,
        token: &str,
    ) -> Result<(), OauthError> {
        let Some(endpoint) = &server.revocation_endpoint else {
            return Ok(());
        };
        let endpoint = self.permitted(endpoint)?;
        let (request, body) = authenticated(server, client, &endpoint, vec![("token", token)])?;
        self.send(request, body).await.map(|_| ())
    }

    async fn tokens(
        &self,
        server: &AuthServer,
        client: &Client,
        pairs: Vec<(&str, &str)>,
    ) -> Result<Granted, OauthError> {
        let endpoint = self.permitted(&server.token_endpoint)?;
        let (request, body) = authenticated(server, client, &endpoint, pairs)?;
        let read = self.send(request, body).await?;
        let answer: TokenAnswer = serde_json::from_slice(&read).map_err(|_| no_tokens(&read))?;
        let fits = |token: &str| token.len() <= LONGEST_TOKEN && is_visible(token);
        let bearer = answer.token_type.eq_ignore_ascii_case("bearer");
        let refresh_fits = answer.refresh_token.as_deref().is_none_or(fits);
        if !bearer || !fits(&answer.access_token) || !refresh_fits {
            return Err(OauthError::Unreadable);
        }
        Ok(Granted {
            access: answer.access_token,
            refresh: answer.refresh_token,
            expires_in: answer.expires_in,
            id_token: answer.id_token.filter(|token| fits(token)),
        })
    }

    /// The first of the documents that is there.
    async fn first_of<T: DeserializeOwned>(&self, addresses: &[String]) -> Result<T, OauthError> {
        let mut failed = OauthError::Unreadable;
        for address in addresses {
            let address = self.permitted(address)?;
            match self
                .answer(request(Method::GET, &address), Vec::new())
                .await
            {
                Ok(document) => return Ok(document),
                // One that is not here may be at the next place; one that does not answer is not.
                Err(OauthError::Unreachable) => return Err(OauthError::Unreachable),
                Err(error) => failed = error,
            }
        }
        Err(failed)
    }

    async fn answer<T: DeserializeOwned>(
        &self,
        request: hyper::http::request::Builder,
        body: Vec<u8>,
    ) -> Result<T, OauthError> {
        let read = self.send(request, body).await?;
        serde_json::from_slice(&read).map_err(|_| OauthError::Unreadable)
    }

    async fn send(
        &self,
        request: hyper::http::request::Builder,
        body: Vec<u8>,
    ) -> Result<Vec<u8>, OauthError> {
        let request = request
            .header(ACCEPT, "application/json")
            .body(Full::new(Bytes::from(body)))
            .map_err(|_| OauthError::Unreadable)?;
        let asked = async {
            let response = self
                .http
                .send(request)
                .await
                .map_err(|_| OauthError::Unreachable)?;
            let status = response.status();
            if status.is_server_error() {
                return Err(OauthError::Unreachable);
            }
            if matches!(
                status,
                StatusCode::BAD_REQUEST | StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN
            ) {
                return Err(OauthError::Refused);
            }
            // Redirects too: nothing goes anywhere it was not sent to.
            if !status.is_success() {
                return Err(OauthError::Unreadable);
            }
            let (read, more) = read_body(response.into_body(), LARGEST)
                .await
                .map_err(|_| OauthError::Unreachable)?;
            if more {
                return Err(OauthError::Unreadable);
            }
            Ok(read)
        };
        timeout(PATIENCE, asked)
            .await
            .map_err(|_| OauthError::Unreachable)?
    }
}

/// Why an answer with no tokens came. Slack refuses with a success, and says so in it.
fn no_tokens(read: &[u8]) -> OauthError {
    #[derive(Deserialize)]
    struct Said {
        ok: bool,
        error: String,
    }
    let Ok(Said { ok: false, error }) = serde_json::from_slice(read) else {
        return OauthError::Unreadable;
    };
    match error.as_str() {
        // These may pass, and end nothing.
        "internal_error"
        | "fatal_error"
        | "service_unavailable"
        | "request_timeout"
        | "ratelimited" => OauthError::Unreachable,
        _ => OauthError::Refused,
    }
}

fn named(resource: &str) -> Option<&str> {
    Some(resource).filter(|resource| !resource.is_empty())
}

fn request(method: Method, address: &Address) -> hyper::http::request::Builder {
    Request::builder().method(method).uri(address.uri())
}

/// A form sent to the server, with who asks as the server takes it.
fn authenticated<'a>(
    server: &AuthServer,
    client: &'a Client,
    endpoint: &Address,
    mut pairs: Vec<(&'a str, &'a str)>,
) -> Result<(hyper::http::request::Builder, Vec<u8>), OauthError> {
    let mut request = request(Method::POST, endpoint).header(CONTENT_TYPE, FORM);
    match &client.secret {
        Some(secret) if !server.secret_in_body => {
            let both = format!("{}:{}", encode(&client.id), encode(secret));
            let mut value = HeaderValue::from_str(&format!("Basic {}", STANDARD.encode(both)))
                .map_err(|_| OauthError::Unreadable)?;
            value.set_sensitive(true);
            request = request.header(AUTHORIZATION, value);
        }
        secret => {
            pairs.push(("client_id", &client.id));
            pairs.extend(secret.as_deref().map(|secret| ("client_secret", secret)));
        }
    }
    Ok((request, form(&pairs).into_bytes()))
}

fn is_visible(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_graphic())
}

/// `scheme://host:port` and the path without its last `/`.
fn origin_and_path(address: &Address) -> (String, String) {
    let uri = address.uri();
    let scheme = uri.scheme_str().unwrap_or_default();
    let authority = uri.authority().map_or("", |authority| authority.as_str());
    (
        format!("{scheme}://{authority}"),
        uri.path().trim_end_matches('/').to_owned(),
    )
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;

    fn oauth(connector: &str) -> Result<Oauth> {
        let connector = Address::parse(connector).context("an address")?;
        Ok(Oauth::new(Http::guarded()?, connector))
    }

    #[test]
    fn a_refusal_inside_a_success_ends_the_sign_in_unless_it_may_pass() {
        let said = |text: &str| no_tokens(text.as_bytes());
        for (answer, meant) in [
            (
                r#"{"ok":false,"error":"invalid_refresh_token"}"#,
                OauthError::Refused,
            ),
            (
                r#"{"ok":false,"error":"internal_error"}"#,
                OauthError::Unreachable,
            ),
            (r#"{"ok":true}"#, OauthError::Unreadable),
            ("<html>", OauthError::Unreadable),
        ] {
            assert_eq!(said(answer), meant, "{answer}");
        }
    }

    #[test]
    fn the_challenge_is_read_as_it_is_written() {
        let mut headers = HeaderMap::new();
        let value = r#"Bearer error="insufficient_scope", resource_metadata="https://a.example/m", scope="files:read files:write""#;
        headers.insert(WWW_AUTHENTICATE, HeaderValue::from_static(value));

        assert_eq!(
            Challenge::read(&headers),
            Challenge {
                metadata: Some("https://a.example/m".to_owned()),
                scope: Some("files:read files:write".to_owned()),
            }
        );
        headers.insert(WWW_AUTHENTICATE, HeaderValue::from_static("Bearer realm=x"));
        assert_eq!(Challenge::read(&headers), Challenge::default());
        headers.insert(
            WWW_AUTHENTICATE,
            HeaderValue::from_static("Bearer old_scope=all, scope=read"),
        );
        assert_eq!(Challenge::read(&headers).scope.as_deref(), Some("read"));
    }

    #[test]
    fn a_document_never_reaches_nearer_than_the_connector() -> Result<()> {
        let public = "https://mcp.example.com/mcp";
        let inside = "https://192.168.1.4/mcp";
        let here = "http://127.0.0.1:4000/mcp";
        let in_the_open = "http://mcp.example.com/mcp";
        for (connector, address, may) in [
            (public, "https://auth.example.com", true),
            (public, "http://auth.example.com", false),
            (public, "https://127.0.0.1", false),
            (public, "https://localhost", false),
            (public, "https://192.168.1.4", false),
            (public, "https://printer.local", false),
            (public, "https://metadata", false),
            (public, "https://100.64.0.1", false),
            (public, "https://[64:ff9b::a00:1]", false),
            (public, "https://203.0.113.9", true),
            (public, "https://169.254.169.254", false),
            (public, "file:///etc/passwd", false),
            (public, "https://user@auth.example.com", false),
            (inside, "https://192.168.1.5", true),
            (inside, "https://auth.example.com", true),
            (inside, "http://192.168.1.5", false),
            (inside, "https://127.0.0.1", false),
            (inside, "https://169.254.169.254", false),
            (inside, "https://[fd00:ec2::254]", false),
            (here, "http://127.0.0.1:9", true),
            (here, "http://localhost:9", true),
            (here, "http://192.168.1.5", false),
            (here, "http://169.254.169.254", false),
            (here, "https://auth.example.com", true),
            (in_the_open, "https://auth.example.com", false),
        ] {
            let permitted = oauth(connector)?.permitted(address).is_ok();
            assert_eq!(permitted, may, "{connector} -> {address}");
        }
        Ok(())
    }

    #[test]
    fn a_token_is_asked_only_for_what_the_connector_is() -> Result<()> {
        let oauth = oauth("https://mcp.example.com/team/mcp")?;
        for (resource, covers) in [
            ("https://mcp.example.com/team/mcp", true),
            ("https://MCP.example.com/team", true),
            ("https://mcp.example.com/", true),
            ("https://mcp.example.com/tea", false),
            ("https://mcp.example.com/other", false),
            ("https://other.example.com/team/mcp", false),
            ("http://mcp.example.com/team/mcp", false),
            ("not an address", false),
        ] {
            assert_eq!(oauth.covers(resource), covers, "{resource}");
        }
        Ok(())
    }

    #[test]
    fn the_address_to_sign_in_carries_everything_and_the_query_is_read_back() -> Result<()> {
        let server = AuthServer {
            issuer: "https://a.example".to_owned(),
            authorization_endpoint: "https://a.example/authorize?tenant=1".to_owned(),
            token_endpoint: "https://a.example/token".to_owned(),
            registration_endpoint: None,
            revocation_endpoint: None,
            says_issuer: false,
            takes_metadata_documents: false,
            secret_in_body: false,
        };
        let pkce = Pkce::new()?;
        let url = authorize_url(
            &server,
            "id &1",
            "http://127.0.0.1:1/oauth/return",
            Asked {
                resource: "https://mcp.example.com/mcp",
                scope: Some("a b"),
                extra: &[("prompt", "consent")],
            },
            "state-1",
            &pkce,
        );

        let query = decode_query(&url);

        assert_eq!(query["tenant"], "1");
        assert_eq!(query["client_id"], "id &1");
        assert_eq!(query["redirect_uri"], "http://127.0.0.1:1/oauth/return");
        assert_eq!(query["scope"], "a b");
        assert_eq!(query["prompt"], "consent");
        assert_eq!(query["resource"], "https://mcp.example.com/mcp");
        assert_eq!(query["code_challenge_method"], "S256");
        assert_eq!(query["code_challenge"].len(), 43);
        assert_ne!(Pkce::new()?.verifier, pkce.verifier);
        Ok(())
    }
}
