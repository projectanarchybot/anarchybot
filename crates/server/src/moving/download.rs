//! The file of a move as a browser takes it: asked for over the socket, which gives an address
//! that works once, and written while it is read.

use std::sync::Arc;

use anarchy_core::{CoreError, Who};
use anarchy_store::{BrowserId, StoreError};
use axum::{
    Extension,
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use tokio::sync::Semaphore;

use super::{Plan, Source};
use crate::{App, downloads, home::Home};

pub(crate) const EXPORT: &str = "/export";

#[derive(Debug)]
pub(crate) struct Moving {
    source: Arc<Source>,
    ticket: downloads::Once<()>,
    /// One at a time: each reads every project.
    turn: Arc<Semaphore>,
}

impl Moving {
    pub(crate) fn new(source: Source) -> Self {
        Self {
            source: Arc::new(source),
            ticket: downloads::Once::default(),
            turn: Arc::new(Semaphore::new(1)),
        }
    }

    /// What goes to a machine whose projects are in `root`.
    pub(crate) fn source(&self, root: String) -> Source {
        Source {
            root: Some(root),
            ..(*self.source).clone()
        }
    }

    /// What would go, with the home shown as `~`.
    pub(crate) async fn plan(&self, home: &Home) -> Result<Plan, CoreError> {
        let source = Arc::clone(&self.source);
        let planned = tokio::task::spawn_blocking(move || source.plan()).await;
        let mut plan = planned.map_err(|_| StoreError::Stopped)??;
        for folder in &mut plan.folders {
            folder.from = home.shorten(&folder.from);
        }
        Ok(plan)
    }

    /// The address that downloads the file, once, for this browser.
    pub(crate) fn address(&self, browser: BrowserId) -> Result<String, CoreError> {
        self.ticket.address(EXPORT, browser, ())
    }
}

pub(crate) async fn download(
    State(app): State<Arc<App>>,
    Extension(who): Extension<Who>,
    Path(secret): Path<String>,
) -> Response {
    if app.moving.ticket.spend(&secret, &who.browser).is_none() {
        return StatusCode::NOT_FOUND.into_response();
    }
    let Ok(turn) = Arc::clone(&app.moving.turn).try_acquire_owned() else {
        return StatusCode::CONFLICT.into_response();
    };
    let source = Arc::clone(&app.moving.source);
    let ready = tokio::task::spawn_blocking(move || source.ready()).await;
    let ready = match ready
        .map_err(|_| StoreError::Stopped)
        .and_then(|ready| ready)
    {
        Ok(ready) => ready,
        Err(error) => {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                "could not make the file of a move"
            );
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };
    let name = format!("anarchy-{}.tar.gz", ready.stamp);
    downloads::file(&name, "application/gzip", move |into| {
        let written = ready.write(into, None);
        drop(turn);
        written
    })
}
