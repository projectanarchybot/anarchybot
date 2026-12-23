//! A copy of the database every day, and when asked. The key of the vault is not copied with it.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anarchy_core::{Core, CoreError};
use anarchy_store::{Backup, StoreError, backups};
use tokio::{sync::Mutex, time::sleep};
use tokio_util::sync::CancellationToken;

use crate::{
    App,
    home::Home,
    wire::{BackupReport, Copy},
};

const DAY: u128 = 24 * 60 * 60 * 1000;
/// How often it is looked whether a day went by: a machine that slept misses timers.
const LOOK_EVERY: Duration = Duration::from_secs(60 * 60);

#[derive(Debug)]
pub(crate) struct Backups {
    folder: PathBuf,
    /// Held while one is made. Whether the last one failed.
    failed: Mutex<bool>,
}

impl Backups {
    pub(crate) fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            failed: Mutex::new(false),
        }
    }

    pub(crate) fn folder(&self) -> &Path {
        &self.folder
    }

    pub(crate) async fn make(&self, core: &Core) {
        let mut failed = self.failed.lock().await;
        let made = core.back_up(&self.folder).await;
        *failed = made.is_err();
        if let Err(error) = made {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                "could not back up"
            );
        }
    }

    /// The folder is shown with `~` for the home.
    pub(crate) async fn report(&self, core: &Core, home: &Home) -> Result<BackupReport, CoreError> {
        let failed = *self.failed.lock().await;
        let kept = self.kept().await?;
        let latest = kept.last();
        Ok(BackupReport {
            daily: core.daily_backup().await?,
            at: latest.map(|backup| backup.at),
            bytes: latest.map(|backup| backup.bytes),
            days: kept.iter().map(|backup| backup.at).collect(),
            folder: home.shorten(&self.folder.to_string_lossy()),
            copies: kept.iter().rev().map(copy).collect(),
            failed,
        })
    }

    /// The oldest first.
    async fn kept(&self) -> Result<Vec<Backup>, CoreError> {
        let folder = self.folder.clone();
        let kept = tokio::task::spawn_blocking(move || backups(&folder)).await;
        Ok(kept.map_err(|_| StoreError::Stopped)??)
    }
}

/// Makes one whenever the latest is a day old, unless that was turned off, until told to stop.
pub(crate) async fn daily(app: Arc<App>, stop: CancellationToken) {
    loop {
        match due(&app).await {
            Ok(true) => app.backups.make(&app.core).await,
            Ok(false) => {}
            Err(error) => tracing::error!(
                error = &error as &dyn std::error::Error,
                "could not look at the backups"
            ),
        }
        tokio::select! {
            () = stop.cancelled() => break,
            () = sleep(LOOK_EVERY) => {}
        }
    }
}

async fn due(app: &App) -> Result<bool, CoreError> {
    if !app.core.daily_backup().await? {
        return Ok(false);
    }
    Ok(app.backups.kept().await?.last().is_none_or(is_a_day_old))
}

fn copy(backup: &Backup) -> Copy {
    let name = backup.path.file_name().unwrap_or_default();
    Copy {
        name: name.to_string_lossy().into_owned(),
        at: backup.at,
        bytes: backup.bytes,
    }
}

fn is_a_day_old(backup: &Backup) -> bool {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.is_ok_and(|now| {
        now.as_millis()
            .saturating_sub(backup.at.try_into().unwrap_or(0))
            >= DAY
    })
}
