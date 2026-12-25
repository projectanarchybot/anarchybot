//! The app of Android of this server's own version, which it hands to whoever entered. What the
//! signed file of that release says of it is all that is ever kept or served, and it is fetched
//! only when an app asks for it.

use std::{fs, path::Path, sync::Arc, sync::atomic::AtomicU64};

use anarchy_tools::{DownloadError, Http, Wanted, download};
use axum::{
    extract::State,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Serialize;
use tokio::{
    fs::File,
    sync::{Mutex, OnceCell},
    time::timeout,
};

use super::{DOWNLOAD_WITHIN, Program, VERSION, channel, notes::WhatChanged};
use crate::{App, attachments::read_out};

/// What an app is told of the app the server has for it.
pub(crate) const APP: &str = "/app/android";
/// The app itself.
pub(crate) const APP_FILE: &str = "/app/android/apk";
/// The package of a release that is the app of the phone.
const PACKAGE: &str = "anarchy-bot.apk";

/// The app of this version and what changed in it.
#[derive(Debug, Clone)]
struct Release {
    bytes: u64,
    sha256: String,
    changes: WhatChanged,
}

/// What is known of it, so that it is asked for once; the file is fetched by one at a time.
#[derive(Debug, Default)]
pub(super) struct Kept {
    told: OnceCell<Release>,
    fetching: Mutex<()>,
}

#[derive(Serialize)]
struct Offered<'a> {
    /// Of the app, which is that of the server.
    version: &'static str,
    bytes: u64,
    sha256: &'a str,
    changes: &'a WhatChanged,
    /// A later version of the program that the server knows of, to be taken by who cares for it.
    #[serde(skip_serializing_if = "Option::is_none")]
    newer: Option<String>,
}

impl Program {
    /// The release of this version, when it has an app. A release keeps the signed file of its
    /// channel: a stable one, or for a version still being tried, the test one.
    async fn app_release(&self) -> Result<Option<&Release>, DownloadError> {
        if let Some(release) = self.app.told.get() {
            return Ok(Some(release));
        }
        if self.keys.is_empty() {
            return Ok(None);
        }
        let release = format!("download/v{VERSION}");
        // The release of a version still being tried has a stable file nobody signed, which does
        // not hide the test one.
        let mut failed = None;
        for of in [channel::STABLE, channel::TEST] {
            let told = match self.signed_file(&release, of).await {
                Ok(Some((told, ..))) => told,
                Ok(None) => continue,
                Err(error) => {
                    failed = Some(error);
                    continue;
                }
            };
            let package = told.package(PACKAGE).map_err(|_| DownloadError::Checksum)?;
            let Some(package) = package.filter(|_| told.takes(VERSION)) else {
                continue;
            };
            let found = Release {
                bytes: package.bytes,
                sha256: package.sha256,
                changes: told.changes().clone(),
            };
            // Two that asked at once found the same.
            let _ = self.app.told.set(found);
            return Ok(self.app.told.get());
        }
        failed.map_or(Ok(None), Err)
    }

    /// The file of the app, fetched and checked the first time it is asked for.
    async fn app_file(&self, app: &App, release: &Release) -> Result<File, DownloadError> {
        let folder = self.folder.join("app");
        let file = folder.join(format!("{VERSION}.apk"));
        let _one = self.app.fetching.lock().await;
        keep_only(&folder, &file)?;
        let address = format!("{}/download/v{VERSION}/{PACKAGE}", self.releases);
        let wanted = Wanted {
            address: &address,
            bytes: Some(release.bytes),
            sha256: Some(&release.sha256),
        };
        let http = Http::new().map_err(|_| DownloadError::Network)?;
        let done = AtomicU64::new(0);
        let arrives = download(&http, wanted, &file, &done, &app.stop);
        timeout(DOWNLOAD_WITHIN, arrives)
            .await
            .map_err(|_| DownloadError::Network)??;
        Ok(File::open(file).await?)
    }
}

/// Makes `folder`, with nothing in it of another version.
fn keep_only(folder: &Path, file: &Path) -> std::io::Result<()> {
    fs::create_dir_all(folder)?;
    for entry in fs::read_dir(folder)?.flatten() {
        if entry.path() != file {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

fn told_of(result: &Result<Option<&Release>, DownloadError>) -> StatusCode {
    match result {
        Ok(_) => StatusCode::NOT_FOUND,
        Err(error) => {
            tracing::warn!(%error, "could not tell of the app of this version");
            StatusCode::BAD_GATEWAY
        }
    }
}

pub(crate) async fn offered(State(app): State<Arc<App>>) -> Response {
    let found = app.program.app_release().await;
    let Ok(Some(release)) = found else {
        return told_of(&found).into_response();
    };
    let offered = Offered {
        version: VERSION,
        bytes: release.bytes,
        sha256: &release.sha256,
        changes: &release.changes,
        newer: app.program.newer_version(),
    };
    let said = serde_json::to_string(&offered).unwrap_or_default();
    ([(header::CONTENT_TYPE, "application/json")], said).into_response()
}

pub(crate) async fn file(State(app): State<Arc<App>>) -> Response {
    let found = app.program.app_release().await;
    let Ok(Some(release)) = found else {
        return told_of(&found).into_response();
    };
    match app.program.app_file(&app, release).await {
        Ok(file) => (
            [
                (
                    header::CONTENT_TYPE,
                    "application/vnd.android.package-archive".to_owned(),
                ),
                (header::CONTENT_LENGTH, release.bytes.to_string()),
            ],
            read_out(file, release.bytes),
        )
            .into_response(),
        Err(error) => {
            tracing::warn!(%error, "could not fetch the app of this version");
            StatusCode::BAD_GATEWAY.into_response()
        }
    }
}
