//! A copy taken out by hand, as a download, and one brought back to go to.

use std::sync::Arc;

use anarchy_core::{CoreError, Secret, Who};
use anarchy_platform::files::private_options;
use anarchy_store::{BrowserId, StoreError, readable};
use axum::{
    Extension,
    body::Body,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use futures_util::StreamExt as _;
use tokio::{io::AsyncWriteExt as _, sync::Mutex};

use crate::{
    App, attachments, downloads,
    elsewhere::carried::{self, Shut},
    going_back::{self, BROUGHT, OPENED},
};

pub(crate) const CARRIED: &str = "/own-copy";

#[derive(Debug, Default)]
pub(crate) struct Carrying {
    /// With the password that locks the file, when there is one.
    ticket: downloads::Once<Option<Secret>>,
    /// One file is brought or opened at a time.
    turn: Mutex<()>,
}

impl Carrying {
    /// The address that downloads a copy of now, once, for this browser.
    pub(crate) fn address(
        &self,
        browser: BrowserId,
        password: Option<Secret>,
    ) -> Result<String, CoreError> {
        self.ticket.address(CARRIED, browser, password)
    }
}

pub(crate) async fn download(
    State(app): State<Arc<App>>,
    Extension(who): Extension<Who>,
    Path(secret): Path<String>,
) -> Response {
    let Some(password) = app.carrying.ticket.spend(&secret, &who.browser) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    app.backups.make(&app.core, &app.history).await;
    let latest = app.backups.kept().await.map(|mut kept| kept.pop());
    let latest = latest.ok().flatten();
    let failed = app.backups.failed().await;
    let Some(copy) = latest.filter(|_| !failed) else {
        app.removal.downloaded(false);
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let extension = if password.is_some() {
        "anbcopy"
    } else {
        "tar.gz"
    };
    let stem = copy.path.file_stem().unwrap_or_default();
    let name = format!("{}.{extension}", stem.to_string_lossy());
    downloads::file(&name, "application/octet-stream", move |into| {
        let password = password.as_ref().map(Secret::expose);
        let written = carried::write(&copy.path, password, into);
        // A removal that waits for this copy goes on only with all of it gone out.
        app.removal.downloaded(written.is_ok());
        written
    })
}

/// Takes the file the person brings, to be opened after.
pub(crate) async fn bring(State(app): State<Arc<App>>, headers: HeaderMap, body: Body) -> Response {
    let _turn = app.carrying.turn.lock().await;
    if attachments::crowds_the_disk(&app, attachments::declared(&headers)).await {
        return StatusCode::INSUFFICIENT_STORAGE.into_response();
    }
    match keep(&app, body).await {
        Ok(()) => StatusCode::CREATED.into_response(),
        Err(error) => {
            tracing::warn!(%error, "could not take the copy sent");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

async fn keep(app: &App, body: Body) -> anyhow::Result<()> {
    let unfinished = app.data.join(format!("{BROUGHT}.unfinished"));
    let file = private_options()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&unfinished)?;
    let mut file = tokio::fs::File::from_std(file);
    let mut pieces = body.into_data_stream();
    while let Some(piece) = pieces.next().await {
        file.write_all(&piece?).await?;
    }
    file.flush().await?;
    Ok(tokio::fs::rename(unfinished, app.data.join(BROUGHT)).await?)
}

/// Opens the file brought, and says when the copy was made, or why it stays shut.
pub(crate) async fn open(
    app: &App,
    password: Option<Secret>,
) -> Result<Result<i64, Shut>, CoreError> {
    let _turn = app.carrying.turn.lock().await;
    let data = app.data.clone();
    let opened = tokio::task::spawn_blocking(move || {
        let brought = data.join(BROUGHT);
        let folder = data.join(OPENED);
        match std::fs::remove_dir_all(&folder) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        let password = password.as_ref().map(Secret::expose);
        let database = match carried::open(&brought, password, &folder)? {
            Ok(database) => database,
            Err(shut) => return Ok(Err(shut)),
        };
        let shut = match readable(&database) {
            Ok(()) => None,
            Err(StoreError::Newer { .. }) => Some(Shut::Newer),
            Err(_) => Some(Shut::Damaged),
        };
        if let Some(shut) = shut {
            return Ok(Err(shut));
        }
        std::fs::remove_file(brought)?;
        Ok(going_back::made_at(&database).ok_or(Shut::Damaged))
    });
    let opened = opened.await.map_err(|_| StoreError::Stopped)?;
    Ok(opened.map_err(StoreError::from)?)
}
