//! An imitated service that is read by its key: it repeats the key it was sent, as a careless one
//! would, and behaves badly at some paths.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use anyhow::Result;
use axum::{
    Router,
    extract::State,
    http::{HeaderMap, Method, StatusCode, Uri, header},
    response::{IntoResponse, Response},
    routing::any,
};
use serde_json::json;

use crate::serving::Serving;

/// What a request brought.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Looked {
    pub method: String,
    /// The path with its query.
    pub path: String,
    /// What came in `authorization` or in `access_token`.
    pub key: String,
}

#[derive(Debug, Clone, Default)]
struct Shared {
    seen: Arc<Mutex<Vec<Looked>>>,
    balance: Arc<Mutex<u32>>,
    elsewhere: Arc<Mutex<String>>,
}

/// Listening on this machine until dropped.
#[derive(Debug)]
pub struct FakeKeyed {
    serving: Serving,
    shared: Shared,
}

impl FakeKeyed {
    /// # Errors
    ///
    /// Fails when no port can be had.
    pub async fn start() -> Result<Self> {
        let shared = Shared::default();
        let router = Router::new()
            .fallback(any(answer))
            .with_state(shared.clone());
        let serving = Serving::start(router).await?;
        Ok(Self { serving, shared })
    }

    #[must_use]
    pub fn origin(&self) -> &str {
        &self.serving.origin
    }

    /// What `/balance` answers.
    pub fn set_balance(&self, balance: u32) {
        *held(&self.shared.balance) = balance;
    }

    /// Where `/away` sends who asks.
    pub fn send_away_to(&self, address: &str) {
        address.clone_into(&mut held(&self.shared.elsewhere));
    }

    #[must_use]
    pub fn seen(&self) -> Vec<Looked> {
        held(&self.shared.seen).clone()
    }
}

fn held<T>(one: &Mutex<T>) -> MutexGuard<'_, T> {
    one.lock().unwrap_or_else(PoisonError::into_inner)
}

async fn answer(
    State(shared): State<Shared>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
) -> Response {
    let key = headers
        .get(header::AUTHORIZATION)
        .or_else(|| headers.get("access_token"))
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    held(&shared.seen).push(Looked {
        method: method.to_string(),
        path: uri.to_string(),
        key: key.clone(),
    });
    match uri.path() {
        "/locked" => StatusCode::UNAUTHORIZED.into_response(),
        "/busy" => StatusCode::TOO_MANY_REQUESTS.into_response(),
        "/page" => "<html>Sign in</html>".into_response(),
        "/away" => {
            let to = held(&shared.elsewhere).clone();
            (StatusCode::TEMPORARY_REDIRECT, [(header::LOCATION, to)]).into_response()
        }
        path => {
            let balance = *held(&shared.balance);
            let body = json!({"balance": balance, "path": path, "echo": key});
            body.to_string().into_response()
        }
    }
}
