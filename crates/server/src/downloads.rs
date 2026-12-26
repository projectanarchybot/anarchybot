//! A file a browser takes: asked for over the socket, which gives an address that works once, and
//! written while it is read.

use std::{
    io::{self, Write},
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

use anarchy_core::CoreError;
use anarchy_store::BrowserId;
use axum::{
    body::Body,
    http::header,
    response::{IntoResponse, Response},
};
use futures_util::stream;
use tokio::sync::mpsc;

use crate::access;

/// How long the address given stays good.
const GOOD_FOR: Duration = Duration::from_secs(60);
/// Pieces on their way to the browser. More would only be held.
const AHEAD: usize = 8;

/// The one address of a route that is good now, with what was asked of it.
#[derive(Debug)]
pub(crate) struct Once<T>(Mutex<Option<Ticket<T>>>);

#[derive(Debug)]
struct Ticket<T> {
    secret: String,
    browser: BrowserId,
    until: Instant,
    asked: T,
}

impl<T> Default for Once<T> {
    fn default() -> Self {
        Self(Mutex::new(None))
    }
}

impl<T> Once<T> {
    /// An address under `route` that downloads once, for this browser.
    pub(crate) fn address(
        &self,
        route: &str,
        browser: BrowserId,
        asked: T,
    ) -> Result<String, CoreError> {
        let secret = access::random_hex::<16>().map_err(|_| CoreError::Crypto)?;
        let address = format!("{route}/{secret}");
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(Ticket {
            secret,
            browser,
            until: Instant::now() + GOOD_FOR,
            asked,
        });
        Ok(address)
    }

    /// What was asked, when this is the address given to this browser, which then stops working.
    pub(crate) fn spend(&self, secret: &str, browser: &BrowserId) -> Option<T> {
        let mut ticket = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        ticket
            .take_if(|ticket| {
                access::same(secret, &ticket.secret)
                    && ticket.browser == *browser
                    && Instant::now() < ticket.until
            })
            .map(|ticket| ticket.asked)
    }
}

/// The bytes on their way to the browser, which holds back the writer when it is slow.
pub(crate) struct Pieces(mpsc::Sender<io::Result<Vec<u8>>>);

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

/// The file `name`, piece by piece, as `write` makes it. A failure ends it as a broken download,
/// never as a whole one.
pub(crate) fn file(
    name: &str,
    kind: &'static str,
    write: impl FnOnce(Pieces) -> io::Result<()> + Send + 'static,
) -> Response {
    let (send, pieces) = mpsc::channel(AHEAD);
    tokio::task::spawn_blocking(move || {
        if let Err(error) = write(Pieces(send.clone())) {
            // Nobody listens any more when the download was stopped.
            if send.blocking_send(Err(error)).is_ok() {
                tracing::error!("could not write a file being downloaded");
            }
        }
    });
    let pieces = stream::unfold(pieces, |mut pieces| async {
        let piece = pieces.recv().await?;
        Some((piece, pieces))
    });
    let headers = [
        (header::CONTENT_TYPE, kind.to_owned()),
        (
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{name}\""),
        ),
    ];
    (headers, Body::from_stream(pieces)).into_response()
}
