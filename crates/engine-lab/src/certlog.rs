//! The public records of certificates, imitated on this computer: the search the program asks, one
//! certificate to a page, and a test says what was written there.

use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::{Arc, Mutex},
};

use anyhow::{Context, Result};
use axum::{
    Json, Router,
    extract::{Query, RawQuery, State},
    http::StatusCode,
    routing::get,
};
use serde_json::{Value, json};

use crate::serving::{Serving, locked};

#[derive(Default)]
struct Kept {
    /// The name of each certificate, with the digest of its key.
    certificates: Vec<(String, String)>,
    down: bool,
    /// What was asked, as it came.
    asked: Vec<String>,
    /// How many times a name was read to its end.
    reads: usize,
}

pub struct FakeLog {
    serving: Serving,
    kept: Arc<Mutex<Kept>>,
}

impl FakeLog {
    /// # Errors
    ///
    /// Fails when nothing can listen on this machine.
    pub async fn start() -> Result<Self> {
        let kept = Arc::new(Mutex::default());
        let router = Router::new()
            .route("/v1/issuances", get(issuances))
            .with_state(Arc::clone(&kept));
        Ok(Self {
            serving: Serving::start(router).await?,
            kept,
        })
    }

    /// # Errors
    ///
    /// Fails when its origin is not an address.
    pub fn address(&self) -> Result<SocketAddr> {
        let origin = &self.serving.origin;
        let address = origin.strip_prefix("http://").context("not plain")?;
        Ok(address.parse()?)
    }

    /// Writes down a certificate of `name` for the key of this digest, which lasts for years.
    pub fn add(&self, name: &str, key: &str) {
        let certificate = (name.to_owned(), key.to_owned());
        locked(&self.kept).certificates.push(certificate);
    }

    /// Answers nothing but an error, or well again.
    pub fn set_down(&self, down: bool) {
        locked(&self.kept).down = down;
    }

    /// Every query so far.
    #[must_use]
    pub fn asked(&self) -> Vec<String> {
        locked(&self.kept).asked.clone()
    }

    /// How many times a name was read to its end.
    #[must_use]
    pub fn reads(&self) -> usize {
        locked(&self.kept).reads
    }
}

async fn issuances(
    State(kept): State<Arc<Mutex<Kept>>>,
    RawQuery(raw): RawQuery,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<Value>, StatusCode> {
    let mut kept = locked(&kept);
    kept.asked.push(raw.unwrap_or_default());
    if kept.down {
        return Err(StatusCode::SERVICE_UNAVAILABLE);
    }
    let domain = query.get("domain").ok_or(StatusCode::BAD_REQUEST)?;
    // The number of a certificate is its place, from one on.
    let after = query.get("after").and_then(|after| after.parse().ok());
    let mut of_name = kept
        .certificates
        .iter()
        .enumerate()
        .skip(after.unwrap_or(0))
        .filter(|(_, (name, _))| name == domain);
    let page: Vec<Value> = of_name
        .next()
        .map(|(place, (_, key))| {
            json!({
                "id": (place + 1).to_string(),
                "pubkey_sha256": key,
                "not_after": "2090-01-01T00:00:00Z",
            })
        })
        .into_iter()
        .collect();
    if page.is_empty() {
        kept.reads += 1;
    }
    Ok(Json(Value::Array(page)))
}
