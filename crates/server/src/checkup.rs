//! "Is all well?": checks of the server, each with one repair, which the screen shows before it
//! is done.

use std::sync::{Arc, atomic::Ordering};

use anarchy_core::{CoreError, Who};
use anarchy_platform::machine;
use anarchy_store::{Engine, StoreError};
use serde::{Deserialize, Serialize};

use crate::{App, going_back, places, pulse::Fall, space};

const DAY: i64 = 24 * 60 * 60 * 1000;
/// Without a copy for longer than this, something is wrong: one is made every day.
const LATE_AFTER: i64 = 2 * DAY;

/// What is looked at. Each one that fails has one thing that can be done about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Check {
    /// Repaired by making a copy now.
    Backup,
    /// By cleaning what can be made again.
    Disk,
    /// A damaged database: by going back to the last copy that is whole.
    Database,
    /// By building the indexes and search tables again and giving back the empty room.
    Tidy,
    /// The rest of the tools and accounts are put right by the person on their own screens.
    Claude,
    Codex,
    SignIn,
    /// Linked apps that do not answer.
    Apps,
    /// By reading them again.
    Calendars,
    Mail,
    /// By turning it on again.
    Private,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Problem {
    kind: Check,
    /// Of what is wrong, by name.
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    /// Since the last copy.
    #[serde(skip_serializing_if = "Option::is_none")]
    days: Option<i64>,
}

#[derive(Debug, Default, Serialize)]
pub(crate) struct Checkup {
    /// How many are in order.
    ok: u32,
    problems: Vec<Problem>,
    #[serde(skip_serializing_if = "Option::is_none")]
    server: Option<Health>,
}

/// How the server is, in numbers a person cares about.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Health {
    since: i64,
    /// The last stop nobody asked for.
    #[serde(skip_serializing_if = "Option::is_none")]
    fall: Option<Fall>,
    /// What is left of the disk of the data, and all of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    room: Option<(u64, u64)>,
    /// What is in use of the memory, and all of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    memory: Option<(u64, u64)>,
    working: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    copy_at: Option<i64>,
    /// The address that waits for signs of life, and whether it did not answer the last one.
    #[serde(skip_serializing_if = "Option::is_none")]
    away: Option<String>,
    unanswered: bool,
    /// The numbers for a program are on.
    figures: bool,
}

impl Checkup {
    fn check(&mut self, kind: Check, wrong: Option<Option<String>>) {
        match wrong {
            Some(name) => self.problems.push(Problem {
                kind,
                name,
                days: None,
            }),
            None => self.ok += 1,
        }
    }
}

/// Looks at everything that applies here.
pub(crate) async fn look(app: &App, who: &Who, now: i64) -> Result<Checkup, CoreError> {
    let core = &app.core;
    let mut checkup = Checkup::default();

    let copies = app.backups.kept().await?;
    let latest = copies.last().map(|copy| copy.at);
    // A copy that does not get where it is also kept is a backup that did not work.
    let elsewhere = core.copies_state().await?;
    let failed = app.backups.failed().await || elsewhere.sends && elsewhere.failed;
    match latest.filter(|at| now - at < LATE_AFTER) {
        Some(_) if !failed => checkup.ok += 1,
        _ => checkup.problems.push(Problem {
            kind: Check::Backup,
            name: None,
            days: latest.map(|at| (now - at) / DAY),
        }),
    }
    let data = app.folders.data.clone();
    let disk = tokio::task::spawn_blocking(move || space::disk(&data)).await;
    let disk = disk.map_err(|_| StoreError::Stopped)?;
    let disk = disk.ok();
    let full = disk.is_some_and(|(used, total)| space::is_full(used, total));
    checkup.check(Check::Disk, full.then_some(None));
    let whole = core.database_is_whole().await?;
    checkup.check(Check::Database, (!whole).then_some(None));
    // Nothing of a damaged one is asked further.
    if whole {
        let slack = core.database_has_slack().await?;
        checkup.check(Check::Tidy, slack.then_some(None));
    }
    checkup.server = Some(Health {
        since: app.pulse.started,
        fall: app.pulse.fall,
        room: disk.map(|(used, total)| (total - used, total)),
        memory: machine::memory_use(),
        working: core.turns_now().await?.0,
        copy_at: latest,
        away: core.away_address().await?,
        unanswered: app.pulse.unanswered.load(Ordering::Relaxed),
        figures: core.figures_key().await?.is_some(),
    });

    let accounts = core.account_statuses(false).await?;
    for (engine, kind) in [
        (Engine::Claude, Check::Claude),
        (Engine::Codex, Check::Codex),
    ] {
        // Only a tool the person has an account of.
        let used = accounts
            .iter()
            .find(|status| status.account.engine == engine && status.account.chosen);
        if let Some(status) = used
            && (status.installed || status.signed_in || status.account.key.is_some())
        {
            checkup.check(kind, (!status.installed).then_some(None));
        }
    }
    let signed_out = accounts.iter().find(|status| {
        status.installed
            && !status.signed_in
            && status.account.key.is_none()
            && status.account.chosen
    });
    let someone_in = accounts
        .iter()
        .any(|status| status.signed_in || status.account.key.is_some());
    // With no account at all, there is one thing to say, not one per tool.
    let out = signed_out.filter(|_| !someone_in);
    checkup.check(
        Check::SignIn,
        out.map(|status| Some(status.account.name.clone())),
    );

    let mut connectors = core.connectors().await?;
    connectors.retain(|connector| connector.reached_by(&who.person));
    if !connectors.is_empty() {
        let failing = connectors
            .into_iter()
            .find(|connector| connector.on && connector.error.is_some());
        checkup.check(Check::Apps, failing.map(|connector| Some(connector.name)));
    }
    let calendars = core.calendars(who.person.clone()).await?;
    if !calendars.is_empty() {
        let failing = calendars.into_iter().find(|one| one.error.is_some());
        checkup.check(Check::Calendars, failing.map(|one| Some(one.name)));
    }
    let mail = core.mail_accounts(who.person.clone()).await?;
    if !mail.is_empty() {
        let failing = mail.into_iter().find(|one| one.error.is_some());
        checkup.check(Check::Mail, failing.map(|one| Some(one.name)));
    }
    if app.access.private().is_some() {
        let trouble = app.tailnet.look(true).await.trouble;
        checkup.check(Check::Private, trouble.map(|_| None));
    }
    Ok(checkup)
}

/// Does the one thing about a check, after the person saw it and agreed.
pub(crate) async fn repair(app: &Arc<App>, who: &Who, check: Check) -> Result<(), CoreError> {
    let core = &app.core;
    match check {
        Check::Backup => {
            app.backups.make(core).await;
            app.copies.wake();
        }
        Check::Disk => {
            let (folders, old) = (app.folders.clone(), core.old_tool_versions());
            let cleaned = tokio::task::spawn_blocking(move || folders.clean(&old)).await;
            cleaned
                .map_err(|_| StoreError::Stopped)?
                .map_err(StoreError::from)?;
        }
        // The damaged file is never written to: it is moved aside and a copy takes its place.
        Check::Database => {
            if !core.database_is_whole().await? {
                if app.backups.kept().await?.is_empty() {
                    return Err(CoreError::Invalid("there is no copy to go back to"));
                }
                going_back::ask_for_copy(&app.data).map_err(StoreError::from)?;
                app.restart(true);
            }
        }
        Check::Tidy => {
            app.backups.make(core).await;
            if app.backups.failed().await {
                return Err(CoreError::Invalid("nothing is tidied without a copy"));
            }
            core.tidy_database().await?;
        }
        Check::Calendars => core.refresh_calendars(who.person.clone()).await?,
        Check::Mail => core.refresh_mail(who.person.clone()).await?,
        Check::Private => {
            places::turned(app, true)
                .await
                .map_err(|_| CoreError::Offline)?;
        }
        // The screen takes the person to where these are put right.
        Check::Claude | Check::Codex | Check::SignIn | Check::Apps => {}
    }
    Ok(())
}
