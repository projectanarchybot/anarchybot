//! A copy of the database every day, and when asked. The key of the vault is not copied with it.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anarchy_core::{Core, CoreError};
use anarchy_store::{Backup, StoreError, backups, moments_folder};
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
        match made {
            // The changes kept from here on go with this copy.
            Ok(()) => self.begin_moment(core).await,
            Err(error) => tracing::error!(
                error = &error as &dyn std::error::Error,
                "could not back up"
            ),
        }
    }

    async fn begin_moment(&self, core: &Core) {
        if let Err(error) = core.keep_moments(&moments_folder(&self.folder)).await {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                "could not keep the changes of the database"
            );
        }
    }

    /// Whether the last copy could not be made.
    pub(crate) async fn failed(&self) -> bool {
        *self.failed.lock().await
    }

    /// The folder is shown with `~` for the home.
    pub(crate) async fn report(&self, home: &Home) -> Result<BackupReport, CoreError> {
        let failed = *self.failed.lock().await;
        let kept = self.kept().await?;
        let latest = kept.last();
        Ok(BackupReport {
            at: latest.map(|backup| backup.at),
            bytes: latest.map(|backup| backup.bytes),
            days: kept.iter().map(|backup| backup.at).collect(),
            folder: home.shorten(&self.folder.to_string_lossy()),
            copies: kept.iter().rev().map(copy).collect(),
            failed,
        })
    }

    /// The oldest first.
    pub(crate) async fn kept(&self) -> Result<Vec<Backup>, CoreError> {
        let folder = self.folder.clone();
        let kept = tokio::task::spawn_blocking(move || backups(&folder)).await;
        Ok(kept.map_err(|_| StoreError::Stopped)??)
    }
}

/// Makes one whenever the latest is a day old, until told to stop.
pub(crate) async fn daily(app: Arc<App>, stop: CancellationToken) {
    // Each run keeps the changes from a copy of its own, made here or with the copy of the day.
    let mut first = true;
    loop {
        match app.backups.kept().await {
            Ok(kept) if kept.last().is_none_or(is_a_day_old) => {
                app.backups.make(&app.core).await;
            }
            Ok(_) if first => app.backups.begin_moment(&app.core).await,
            Ok(_) => {}
            Err(error) => tracing::error!(
                error = &error as &dyn std::error::Error,
                "could not look at the backups"
            ),
        }
        first = false;
        tokio::select! {
            () = stop.cancelled() => break,
            () = sleep(LOOK_EVERY) => {}
        }
    }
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
