//! "Consertar": looks at what the server needs, one thing after the other, puts right by itself
//! what loses nothing, and says of the rest what is missing. What can be looked at from outside a
//! running server is here too, for `anarchy-bot status`.

use std::{
    path::Path,
    sync::{Arc, PoisonError},
    time::Duration,
};

use anarchy_core::{AccountStatus, CoreError, VoiceState, now};
use anarchy_store::{Engine, ProviderId, StoreError, backups, readable};
use serde::Serialize;
use tokio::time::{Instant, sleep, timeout};

use crate::{App, BACKUPS, DATABASE, care, happened::What, setup, space};

/// Without a copy for longer than this, something is wrong: one is made every day.
pub(crate) const LATE_AFTER: i64 = 2 * 24 * 60 * 60 * 1000;
/// For the line to the service to come back once asked to try.
const LINE_WITHIN: Duration = Duration::from_secs(15);
/// A certificate takes the authority a while.
const CERTIFICATE_WITHIN: Duration = Duration::from_secs(60);
/// The longest one download is waited for.
const DOWNLOAD_WITHIN: Duration = Duration::from_secs(10 * 60);
const LOOK_AGAIN: Duration = Duration::from_millis(500);

/// What is looked at, in the order it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Part {
    Disk,
    Database,
    Internet,
    Clock,
    Certificate,
    Claude,
    Codex,
    Browser,
    Voice,
    Copy,
}

const PARTS: [Part; 10] = [
    Part::Disk,
    Part::Database,
    Part::Internet,
    Part::Clock,
    Part::Certificate,
    Part::Claude,
    Part::Codex,
    Part::Browser,
    Part::Voice,
    Part::Copy,
];

/// What is missing that only a person gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Why {
    Full,
    Damaged,
    Offline,
    Unreached,
    WrongTime,
    NoCertificate,
    NotThere,
    SignedOut,
    NotCopied,
    /// It could not be looked at.
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "state", content = "why", rename_all = "camelCase")]
pub(crate) enum Outcome {
    Fine,
    /// It was not right, and was put right.
    Fixed,
    Needs(Why),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct Found {
    part: Part,
    #[serde(flatten)]
    outcome: Outcome,
}

/// The looking that goes on, or how the last one ended.
#[derive(Debug, Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Run {
    running: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    now: Option<Part>,
    found: Vec<Found>,
    /// How long the whole of it took.
    #[serde(skip_serializing_if = "Option::is_none")]
    took_ms: Option<u64>,
}

/// Starts to look at everything, unless that is going on, and says where it is.
pub(crate) fn begin(app: &Arc<App>) -> Run {
    let mut run = state(app);
    if !run.running {
        *run = Run {
            running: true,
            ..Run::default()
        };
        let app = Arc::clone(app);
        app.clone().spawn(async move { all(&app).await });
    }
    run.clone()
}

pub(crate) fn state(app: &App) -> std::sync::MutexGuard<'_, Run> {
    // Nothing done under this lock can panic.
    app.fixing.lock().unwrap_or_else(PoisonError::into_inner)
}

async fn all(app: &Arc<App>) {
    let began = Instant::now();
    for part in PARTS {
        state(app).now = Some(part);
        let outcome = match look(app, part).await {
            Ok(Some(outcome)) => outcome,
            // Nothing of it here.
            Ok(None) => continue,
            Err(error) => {
                tracing::warn!(%error, ?part, "could not look at it");
                Outcome::Needs(Why::Unknown)
            }
        };
        if outcome == Outcome::Fixed {
            app.history.note(What::Repaired { part });
        }
        state(app).found.push(Found { part, outcome });
    }
    let mut run = state(app);
    run.running = false;
    run.now = None;
    run.took_ms = u64::try_from(began.elapsed().as_millis()).ok();
}

/// Looks at one thing and does what loses nothing. Nothing when there is none of it here.
async fn look(app: &Arc<App>, part: Part) -> Result<Option<Outcome>, CoreError> {
    let core = &app.core;
    let fine_or = |fine, why| {
        Some(match fine {
            true => Outcome::Fine,
            false => Outcome::Needs(why),
        })
    };
    let fixed_or = |fixed, why| {
        Some(match fixed {
            true => Outcome::Fixed,
            false => Outcome::Needs(why),
        })
    };
    Ok(match part {
        Part::Disk => match disk_full(&app.folders.data) {
            Some(true) => {
                let (folders, old) = (app.folders.clone(), care::left_over(app).await?);
                let cleaned = tokio::task::spawn_blocking(move || folders.clean(&old)).await;
                cleaned
                    .map_err(|_| StoreError::Stopped)?
                    .map_err(StoreError::from)?;
                fixed_or(disk_full(&app.folders.data) == Some(false), Why::Full)
            }
            full => full.map(|_| Outcome::Fine),
        },
        Part::Database => fine_or(core.database_is_whole().await?, Why::Damaged),
        Part::Internet if app.internet.is_empty() => None,
        Part::Internet => {
            if !setup::reaches(&app.internet).await {
                Some(Outcome::Needs(Why::Offline))
            } else if app.anywhere.standing().is_some_and(|it| !it.reached) {
                app.anywhere.try_again();
                let reached = || app.anywhere.standing().is_none_or(|it| it.reached);
                fixed_or(within(LINE_WITHIN, reached).await, Why::Unreached)
            } else {
                Some(Outcome::Fine)
            }
        }
        // Only the service of accounts tells the time to compare with.
        Part::Clock => match app.anywhere.standing() {
            Some(it) if it.wrong_clock => Some(Outcome::Needs(Why::WrongTime)),
            Some(it) if it.reached => Some(Outcome::Fine),
            _ => None,
        },
        Part::Certificate => match &app.certificates {
            Some(certificates) => {
                let good = certificates.report().days.is_some_and(|days| days > 0);
                fine_or(good, Why::NoCertificate)
            }
            None => match app.anywhere.standing() {
                Some(it) if it.certified => Some(Outcome::Fine),
                Some(_) => {
                    app.anywhere.try_again();
                    let certified = || app.anywhere.standing().is_none_or(|it| it.certified);
                    let renewed = within(CERTIFICATE_WITHIN, certified).await;
                    fixed_or(renewed, Why::NoCertificate)
                }
                None => None,
            },
        },
        Part::Claude => tool(app, Engine::Claude).await?,
        Part::Codex => tool(app, Engine::Codex).await?,
        Part::Browser => fine_or(core.has_browser(), Why::NotThere),
        Part::Voice if core.voice_on() != Some(true) => None,
        Part::Voice => {
            if core.voice_status().await?.ready {
                Some(Outcome::Fine)
            } else {
                // What is missing of it is downloaded again: what is there stays.
                core.voice_install(false).await?;
                let downloading = async {
                    while matches!(
                        core.voice_status().await?.state,
                        VoiceState::Installing { .. }
                    ) {
                        sleep(LOOK_AGAIN).await;
                    }
                    core.voice_status().await
                };
                let status = timeout(DOWNLOAD_WITHIN, downloading).await;
                let ready = matches!(status, Ok(Ok(status)) if status.ready);
                fixed_or(ready, Why::NotThere)
            }
        }
        Part::Copy => {
            if copied_lately(app).await? {
                Some(Outcome::Fine)
            } else {
                app.backups.make(core, &app.history).await;
                app.copies.wake();
                fixed_or(copied_lately(app).await?, Why::NotCopied)
            }
        }
    })
}

/// The program of a tool the person has an account of, and whether that account is signed in. One
/// that is not there or does not open is installed again, which keeps its accounts.
async fn tool(app: &App, engine: Engine) -> Result<Option<Outcome>, CoreError> {
    let core = &app.core;
    let Some(status) = used(app, engine).await? else {
        return Ok(None);
    };
    let out = |signed_in: bool, key: bool| !signed_in && !key;
    if status.installed && !status.broken {
        return Ok(Some(
            match out(status.signed_in, status.account.key.is_some()) {
                true => Outcome::Needs(Why::SignedOut),
                false => Outcome::Fine,
            },
        ));
    }
    let id: ProviderId = engine
        .name()
        .parse()
        .map_err(|_| CoreError::Invalid("no such tool"))?;
    core.install_tool(id, None)?;
    let downloading = async {
        while core
            .tools_status(false)
            .await?
            .installing
            .is_some_and(|one| one.failed.is_none())
        {
            sleep(LOOK_AGAIN).await;
        }
        Ok::<_, CoreError>(())
    };
    // One that takes longer goes on by itself, and is not yet put right.
    let _ = timeout(DOWNLOAD_WITHIN, downloading).await;
    let back = used(app, engine)
        .await?
        .is_some_and(|one| one.installed && !one.broken);
    Ok(Some(match back {
        true => Outcome::Fixed,
        false => Outcome::Needs(Why::NotThere),
    }))
}

/// The account in use of a tool, when the person has one.
async fn used(app: &App, engine: Engine) -> Result<Option<AccountStatus>, CoreError> {
    let statuses = app.core.account_statuses(true).await?;
    Ok(statuses.into_iter().find(|status| {
        let account = &status.account;
        account.engine == engine
            && account.chosen
            && (status.installed || status.broken || status.signed_in || account.key.is_some())
    }))
}

async fn within(patience: Duration, done: impl Fn() -> bool) -> bool {
    timeout(patience, async {
        while !done() {
            sleep(LOOK_AGAIN).await;
        }
    })
    .await
    .is_ok()
}

async fn copied_lately(app: &App) -> Result<bool, CoreError> {
    let latest = app.backups.kept().await?.pop();
    Ok(!app.backups.failed().await && latest.is_some_and(|copy| now() - copy.at < LATE_AFTER))
}

/// Nothing where the system does not say how full it is.
fn disk_full(data: &Path) -> Option<bool> {
    let (used, total) = space::disk(data).ok()?;
    Some(space::is_full(used, total))
}

/// How a server installed on this computer is, as far as it can be told from outside it. Each is
/// nothing when it cannot be told, as of data that is another user's.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Outside {
    pub disk_full: Option<bool>,
    /// Looked at only while no server uses it.
    pub database_damaged: Option<bool>,
    pub offline: bool,
    pub copy_late: Option<bool>,
}

/// The same checks as "Consertar", for `anarchy-bot status`. `running` is whether a server
/// answers.
pub async fn look_outside(data: &Path, running: bool) -> Outside {
    let database = data.join(DATABASE);
    let copies = backups(&data.join(BACKUPS)).ok();
    let hosts = setup::INTERNET.map(str::to_owned);
    Outside {
        disk_full: disk_full(data),
        database_damaged: (!running && database.is_file()).then(|| readable(&database).is_err()),
        offline: !setup::reaches(&hosts).await,
        copy_late: copies
            .filter(|_| database.is_file())
            .map(|kept| kept.last().is_none_or(|copy| now() - copy.at >= LATE_AFTER)),
    }
}

#[cfg(test)]
mod tests {
    use anarchy_store::{Store, back_up};
    use anyhow::{Result, ensure};

    use super::*;

    #[tokio::test]
    async fn from_outside_a_damaged_database_and_a_late_copy_are_told() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let data = folder.path();
        let database = data.join(DATABASE);
        Store::open(&database)?.close();

        let fresh = look_outside(data, false).await;
        ensure!(fresh.database_damaged == Some(false), "{fresh:?}");
        ensure!(fresh.copy_late == Some(true), "{fresh:?}");

        back_up(&database, &data.join("files"), &data.join(BACKUPS), now())?;
        std::fs::write(&database, b"not a database any more")?;
        let after = look_outside(data, false).await;
        ensure!(after.database_damaged == Some(true), "{after:?}");
        ensure!(after.copy_late == Some(false), "{after:?}");
        // While a server uses it, it is not touched.
        ensure!(look_outside(data, true).await.database_damaged.is_none());
        Ok(())
    }

    #[test]
    fn what_was_found_is_told_by_its_state_and_why() -> Result<()> {
        let found = Found {
            part: Part::Codex,
            outcome: Outcome::Needs(Why::SignedOut),
        };
        ensure!(
            serde_json::to_string(&found)?
                == r#"{"part":"codex","state":"needs","why":"signedOut"}"#
        );
        Ok(())
    }
}
