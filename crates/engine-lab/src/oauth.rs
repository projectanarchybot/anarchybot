//! An MCP server that asks who is calling, and the authorization server that answers for it, both
//! on one address of this machine.

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use anyhow::{Context, Result};
use axum::{
    Router,
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, Uri, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::{mcp, serving::Serving};

/// How the server behaves.
#[derive(Debug, Clone)]
pub struct Ways {
    /// It registers clients by itself.
    pub registers: bool,
    /// It only registers a client that comes back to the computer it runs on.
    pub only_this_computer: bool,
    /// It names itself when it sends the browser back.
    pub says_issuer: bool,
    /// What it says its name is when it does, instead of its own.
    pub sends_issuer: Option<String>,
    /// The address it says signed in, in an id token beside the other tokens.
    pub email: Option<String>,
    /// It asks for PKCE.
    pub pkce: bool,
    /// Seconds a token lasts.
    pub lasts: u64,
    /// It gives no new tokens for a refresh token.
    pub refuses_renewal: bool,
    /// How long it takes to give tokens.
    pub slow: Duration,
    /// Documents served in place of the ones it would write, by path.
    pub documents: HashMap<String, Value>,
}

impl Default for Ways {
    fn default() -> Self {
        Self {
            registers: true,
            only_this_computer: false,
            says_issuer: true,
            sends_issuer: None,
            email: None,
            pkce: true,
            lasts: 3600,
            refuses_renewal: false,
            slow: Duration::ZERO,
            documents: HashMap::new(),
        }
    }
}

/// A sign-in under way: what the code stands for.
#[derive(Debug)]
struct Granting {
    client: String,
    challenge: String,
    redirect: String,
    resource: String,
}

/// What the server has been asked and has given.
#[derive(Debug, Default)]
pub struct Deeds {
    /// Clients registered, with what they asked for.
    pub registrations: Vec<Value>,
    /// Requests for tokens, as their forms.
    pub tokens: Vec<HashMap<String, String>>,
    pub revoked: Vec<String>,
    /// The `authorization` of each request to the MCP server.
    pub bearers: Vec<String>,
}

#[derive(Debug, Default)]
struct Kept {
    ways: Ways,
    deeds: Deeds,
    codes: HashMap<String, Granting>,
    access: HashSet<String>,
    refresh: HashSet<String>,
    numbered: u32,
}

#[derive(Debug, Clone, Default)]
struct Shared {
    kept: Arc<Mutex<Kept>>,
}

impl Shared {
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Kept {
    fn next(&mut self, what: &str) -> String {
        self.numbered += 1;
        format!("{what}-{}", self.numbered)
    }

    /// Rotated: each one is good once.
    fn renews(&mut self, refresh: &str) -> bool {
        !self.ways.refuses_renewal && self.refresh.remove(refresh)
    }

    fn take_back(&mut self, token: &str) {
        self.access.remove(token);
        self.refresh.remove(token);
        self.deeds.revoked.push(token.to_owned());
    }

    fn grant(&mut self) -> Value {
        let access = self.next("access");
        let refresh = self.next("refresh");
        self.access.insert(access.clone());
        self.refresh.insert(refresh.clone());
        let mut tokens = json!({
            "access_token": access,
            "refresh_token": refresh,
            "token_type": "Bearer",
            "expires_in": self.ways.lasts,
        });
        if let Some(email) = &self.ways.email {
            let claims = URL_SAFE_NO_PAD.encode(json!({"email": email}).to_string());
            tokens["id_token"] = format!("e30.{claims}.sig").into();
        }
        tokens
    }
}

/// Listening on this machine until dropped.
#[derive(Debug)]
pub struct FakeSignIn {
    serving: Serving,
    shared: Shared,
}

impl FakeSignIn {
    /// # Errors
    ///
    /// Fails when no port can be had.
    pub async fn start() -> Result<Self> {
        let shared = Shared::default();
        let router = Router::new()
            .route("/mcp", post(serve_mcp))
            .route("/other", post(serve_mcp))
            .route("/register", post(register))
            .route("/authorize", get(authorize))
            .route("/token", post(token))
            // Where the services that do not look for it are asked for tokens.
            .route("/github/login/oauth/access_token", post(token))
            .route("/slack/api/oauth.v2.user.access", post(token))
            .route("/revoke", post(revoke))
            .route("/.well-known/{*document}", get(document))
            .with_state(shared.clone());
        let serving = Serving::start(router).await?;
        Ok(Self { serving, shared })
    }

    #[must_use]
    pub fn origin(&self) -> &str {
        &self.serving.origin
    }

    /// The address of the connector.
    #[must_use]
    pub fn address(&self) -> String {
        format!("{}/mcp", self.origin())
    }

    /// The name of the authorization server.
    #[must_use]
    pub fn issuer(&self) -> String {
        format!("{}/auth", self.origin())
    }

    pub fn change(&self, change: impl FnOnce(&mut Ways)) {
        change(&mut self.shared.kept().ways);
    }

    /// Reads what it was asked and gave.
    pub fn deeds<T>(&self, read: impl FnOnce(&Deeds) -> T) -> T {
        read(&self.shared.kept().deeds)
    }

    /// What the one who holds the secret of our registration gets for a code the verifier proves,
    /// once. None when it is refused.
    #[must_use]
    pub fn redeem(&self, code: &str, verifier: &str) -> Option<Value> {
        let mut kept = self.shared.kept();
        let proven = kept
            .codes
            .remove(code)
            .is_some_and(|granting| proves(verifier, &granting));
        proven.then(|| kept.grant())
    }

    /// The same for a refresh token, which is good once.
    #[must_use]
    pub fn renew(&self, refresh: &str) -> Option<Value> {
        let mut kept = self.shared.kept();
        kept.renews(refresh).then(|| kept.grant())
    }

    /// Takes a token back.
    pub fn take_back(&self, token: &str) {
        self.shared.kept().take_back(token);
    }

    /// Makes every access token stop working, as one that ended does.
    pub fn end_access(&self) {
        self.shared.kept().access.clear();
    }

    /// What the person allowing does: the address the browser is sent back to.
    ///
    /// # Errors
    ///
    /// Fails when the address does not ask as it should.
    pub fn approve(&self, address: &str) -> Result<String> {
        let query = address
            .split_once('?')
            .map(|(_, query)| query)
            .context("no query")?;
        approve(&self.shared, &fields(query), &self.issuer())
    }
}

fn approve(shared: &Shared, asked: &HashMap<String, String>, issuer: &str) -> Result<String> {
    let field = |name: &str| asked.get(name).cloned().context(name.to_owned());
    anyhow::ensure!(field("response_type")? == "code", "not a code");
    anyhow::ensure!(field("code_challenge_method")? == "S256", "not S256");
    let redirect = field("redirect_uri")?;
    let state = field("state")?;
    let mut kept = shared.kept();
    let code = kept.next("code");
    let granting = Granting {
        client: field("client_id")?,
        challenge: field("code_challenge")?,
        redirect: redirect.clone(),
        // Only what follows the protocol of the tools names what the token is for.
        resource: asked.get("resource").cloned().unwrap_or_default(),
    };
    kept.codes.insert(code.clone(), granting);
    let mut back = format!("{redirect}?code={code}&state={state}");
    if kept.ways.says_issuer {
        let issuer = kept.ways.sends_issuer.as_deref().unwrap_or(issuer);
        back.push_str(&format!("&iss={issuer}"));
    }
    Ok(back)
}

/// Whether the verifier is the one of the challenge the code was asked with.
fn proves(verifier: &str, granting: &Granting) -> bool {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier)) == granting.challenge
}

/// The address the server was asked at.
fn origin(headers: &HeaderMap) -> String {
    let host = headers.get(header::HOST);
    let host = host.and_then(|host| host.to_str().ok()).unwrap_or_default();
    format!("http://{host}")
}

/// A form or a query, decoded.
fn fields(text: &str) -> HashMap<String, String> {
    let decode = |text: &str| {
        let mut bytes = Vec::new();
        let mut rest = text.bytes();
        while let Some(byte) = rest.next() {
            let pair = |high: Option<u8>, low: Option<u8>| {
                let digit = |byte: Option<u8>| char::from(byte?).to_digit(16);
                u8::try_from(digit(high)? * 16 + digit(low)?).ok()
            };
            match byte {
                b'+' => bytes.push(b' '),
                b'%' => bytes.extend(pair(rest.next(), rest.next())),
                other => bytes.push(other),
            }
        }
        String::from_utf8_lossy(&bytes).into_owned()
    };
    text.split('&')
        .filter_map(|pair| pair.split_once('='))
        .map(|(name, value)| (decode(name), decode(value)))
        .collect()
}

async fn serve_mcp(
    State(shared): State<Shared>,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let bearer = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    let known = {
        let mut kept = shared.kept();
        kept.deeds.bearers.push(bearer.clone());
        bearer
            .strip_prefix("Bearer ")
            .is_some_and(|token| kept.access.contains(token))
    };
    if !known {
        let origin = origin(&headers);
        let pointer = format!(
            "Bearer resource_metadata=\"{origin}/.well-known/oauth-protected-resource{}\", \
             scope=\"files:read\"",
            uri.path()
        );
        let header = [(header::WWW_AUTHENTICATE, pointer)];
        return (StatusCode::UNAUTHORIZED, header).into_response();
    }
    let answer = match mcp::request(&body) {
        Ok(message) => mcp::reply("json", &message),
        Err(status) => return status.into_response(),
    };
    let kind = [(header::CONTENT_TYPE, "application/json")];
    (kind, answer).into_response()
}

async fn document(
    State(shared): State<Shared>,
    Path(name): Path<String>,
    headers: HeaderMap,
) -> Response {
    let origin = origin(&headers);
    let ways = shared.kept().ways.clone();
    let path = format!("/.well-known/{name}");
    let written = ways.documents.get(&path).cloned().or_else(|| {
        if let Some(resource) = name.strip_prefix("oauth-protected-resource") {
            Some(json!({
                "resource": format!("{origin}{resource}"),
                "authorization_servers": [format!("{origin}/auth")],
                "scopes_supported": ["all"],
            }))
        } else if name == "oauth-authorization-server/auth" {
            let mut metadata = json!({
                "issuer": format!("{origin}/auth"),
                "authorization_endpoint": format!("{origin}/authorize"),
                "token_endpoint": format!("{origin}/token"),
                "revocation_endpoint": format!("{origin}/revoke"),
                "authorization_response_iss_parameter_supported": ways.says_issuer,
            });
            if ways.pkce {
                metadata["code_challenge_methods_supported"] = json!(["S256"]);
            }
            if ways.registers {
                metadata["registration_endpoint"] = json!(format!("{origin}/register"));
            }
            Some(metadata)
        } else {
            None
        }
    });
    match written {
        Some(written) => json_answer(StatusCode::OK, &written),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

fn json_answer(status: StatusCode, body: &Value) -> Response {
    let kind = [(header::CONTENT_TYPE, "application/json")];
    (status, kind, body.to_string()).into_response()
}

async fn register(State(shared): State<Shared>, body: Bytes) -> Response {
    let Ok(asked) = serde_json::from_slice::<Value>(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let mut kept = shared.kept();
    let back = asked["redirect_uris"][0].as_str().unwrap_or_default();
    if kept.ways.only_this_computer
        && !back.starts_with("http://localhost")
        && !back.starts_with("http://127.0.0.1")
    {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let client = kept.next("client");
    kept.deeds.registrations.push(asked);
    json_answer(StatusCode::CREATED, &json!({"client_id": client}))
}

async fn authorize(
    State(shared): State<Shared>,
    headers: HeaderMap,
    Query(asked): Query<HashMap<String, String>>,
) -> Response {
    let issuer = format!("{}/auth", origin(&headers));
    match approve(&shared, &asked, &issuer) {
        Ok(back) => (StatusCode::FOUND, [(header::LOCATION, back)]).into_response(),
        Err(_) => StatusCode::BAD_REQUEST.into_response(),
    }
}

/// The client that says who it is in the header, as the fields a form would have.
fn client_of(headers: &HeaderMap) -> Option<HashMap<String, String>> {
    let sent = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let both = STANDARD.decode(sent.strip_prefix("Basic ")?).ok()?;
    let both = String::from_utf8(both).ok()?;
    let (id, secret) = both.split_once(':')?;
    Some(fields(&format!("client_id={id}&client_secret={secret}")))
}

async fn token(State(shared): State<Shared>, headers: HeaderMap, body: Bytes) -> Response {
    let mut form = fields(&String::from_utf8_lossy(&body));
    form.extend(client_of(&headers).unwrap_or_default());
    let slow = shared.kept().ways.slow;
    tokio::time::sleep(slow).await;
    let mut kept = shared.kept();
    kept.deeds.tokens.push(form.clone());
    let field = |name: &str| form.get(name).map(String::as_str).unwrap_or_default();
    let granted = match field("grant_type") {
        "authorization_code" => kept.codes.remove(field("code")).is_some_and(|granting| {
            proves(field("code_verifier"), &granting)
                && field("client_id") == granting.client
                && field("redirect_uri") == granting.redirect
                && field("resource") == granting.resource
        }),
        "refresh_token" => kept.renews(field("refresh_token")),
        _ => false,
    };
    if granted {
        let tokens = kept.grant();
        json_answer(StatusCode::OK, &tokens)
    } else {
        json_answer(StatusCode::BAD_REQUEST, &json!({"error": "invalid_grant"}))
    }
}

async fn revoke(State(shared): State<Shared>, body: Bytes) -> StatusCode {
    let form = fields(&String::from_utf8_lossy(&body));
    let token = form.get("token").map(String::as_str).unwrap_or_default();
    shared.kept().take_back(token);
    StatusCode::OK
}
