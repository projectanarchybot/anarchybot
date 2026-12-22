//! The file of a move as a browser takes it: asked for over the socket, which gives an address
//! that works once, and written while it is read.

use std::{
    io::{self, Write},
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use anarchy_core::{CoreError, Who};
use anarchy_store::{BrowserId, StoreError};
use axum::{
    Extension,
    body::Body,
    extract::{Path, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use futures_util::stream;
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc};

use super::{Plan, Source};
use crate::{App, access, home::Home};

pub(crate) const EXPORT: &str = "/export";
/// How long the address given stays good.
const GOOD_FOR: Duration = Duration::from_secs(60);
/// Pieces on their way to the browser. More would only be held.
const AHEAD: usize = 8;

#[derive(Debug)]
pub(crate) struct Moving {
    source: Arc<Source>,
    ticket: Mutex<Option<Ticket>>,
    /// One at a time: each reads every project.
    turn: Arc<Semaphore>,
}

#[derive(Debug)]
struct Ticket {
    secret: String,
    browser: BrowserId,
    until: Instant,
}

impl Moving {
    pub(crate) fn new(source: Source) -> Self {
        Self {
            source: Arc::new(source),
            ticket: Mutex::default(),
            turn: Arc::new(Semaphore::new(1)),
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
        let secret = access::random_hex::<16>().map_err(|_| CoreError::Crypto)?;
        let address = format!("{EXPORT}/{secret}");
        *self.ticket.lock().unwrap_or_else(PoisonError::into_inner) = Some(Ticket {
            secret,
            browser,
            until: Instant::now() + GOOD_FOR,
        });
        Ok(address)
    }

    fn spend(&self, secret: &str, browser: &BrowserId) -> bool {
        let mut ticket = self.ticket.lock().unwrap_or_else(PoisonError::into_inner);
        let good = ticket.as_ref().is_some_and(|ticket| {
            access::same(secret, &ticket.secret)
                && ticket.browser == *browser
                && Instant::now() < ticket.until
        });
        if good {
            *ticket = None;
        }
        good
    }
}

/// The bytes on their way to the browser, which holds back the writer when it is slow.
struct Pieces(mpsc::Sender<io::Result<Vec<u8>>>);

impl Write for Pieces {
    fn write(&mut self, piece: &[u8]) -> io::Result<usize> {
        self.0
            .blocking_send(Ok(piece.to_vec()))
            .map_err(|_| io::ErrorKind::BrokenPipe)?;
        Ok(piece.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub(crate) async fn download(
    State(app): State<Arc<App>>,
    Extension(who): Extension<Who>,
    Path(secret): Path<String>,
) -> Response {
    if !app.moving.spend(&secret, &who.browser) {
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
    let disposition = format!("attachment; filename=\"anarchy-{}.tar.gz\"", ready.stamp);
    let headers = [
        (header::CONTENT_TYPE, "application/gzip".to_owned()),
        (header::CONTENT_DISPOSITION, disposition),
    ];
    (headers, Body::from_stream(written(ready, turn))).into_response()
}

/// The archive, piece by piece. A failure ends it as a broken download, never as a whole one.
fn written(
    ready: super::Ready,
    turn: OwnedSemaphorePermit,
) -> impl futures_util::Stream<Item = io::Result<Vec<u8>>> {
    let (send, pieces) = mpsc::channel(AHEAD);
    tokio::task::spawn_blocking(move || {
        if let Err(error) = ready.write(Pieces(send.clone()), None) {
            // Nobody listens any more when the download was stopped.
            if send.blocking_send(Err(error)).is_ok() {
                tracing::error!("could not write the file of a move");
            }
        }
        drop(turn);
    });
    stream::unfold(pieces, |mut pieces| async {
        let piece = pieces.recv().await?;
        Some((piece, pieces))
    })
}
