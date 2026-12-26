//! A page of the web on this machine, whose answer the test changes.

use std::sync::{Arc, Mutex, PoisonError};

use anyhow::Result;
use axum::{
    Router,
    http::{HeaderMap, HeaderName, HeaderValue, StatusCode},
    routing::get,
};

use crate::serving::Serving;

/// Listening on this machine until dropped.
#[derive(Debug)]
pub struct FakePage {
    serving: Serving,
    shown: Arc<Mutex<Shown>>,
}

type Shown = (StatusCode, HeaderMap, Vec<u8>);

impl FakePage {
    /// # Errors
    ///
    /// Fails when no port can be had.
    pub async fn start() -> Result<Self> {
        let shown = Arc::new(Mutex::new((StatusCode::OK, HeaderMap::new(), Vec::new())));
        let read = Arc::clone(&shown);
        let page = get(move || {
            let shown = read.lock().unwrap_or_else(PoisonError::into_inner);
            std::future::ready(shown.clone())
        });
        let serving = Serving::start(Router::new().route("/", page)).await?;
        Ok(Self { serving, shown })
    }

    #[must_use]
    pub fn origin(&self) -> &str {
        &self.serving.origin
    }

    /// What it answers from now on.
    ///
    /// # Errors
    ///
    /// Fails when the status is none of the web.
    pub fn show(&self, status: u16, body: &str) -> Result<()> {
        self.answer(status, &[], body.as_bytes())
    }

    /// The same, with headers and any bytes.
    ///
    /// # Errors
    ///
    /// Fails when the status or a header is none of the web.
    pub fn answer(&self, status: u16, headers: &[(&str, &str)], body: &[u8]) -> Result<()> {
        let mut sent = HeaderMap::new();
        for (name, value) in headers {
            sent.insert(HeaderName::try_from(*name)?, HeaderValue::from_str(value)?);
        }
        let mut shown = self.shown.lock().unwrap_or_else(PoisonError::into_inner);
        *shown = (StatusCode::from_u16(status)?, sent, body.to_vec());
        Ok(())
    }
}
