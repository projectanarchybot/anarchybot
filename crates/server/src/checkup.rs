//! "Is all well?": checks of the server, each with one repair, which the screen shows before it
//! is done.

use std::sync::Arc;

use anarchy_core::{CoreError, Who};
use anarchy_store::{Engine, StoreError};
use serde::{Deserialize, Serialize};

use crate::{App, places, space};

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
    /// By building the indexes of the database again.
    Database,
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
    let full = disk.is_ok_and(|(used, total)| space::is_full(used, total));
    checkup.check(Check::Disk, full.then_some(None));
    let broken = !core.database_is_whole().await?;
    checkup.check(Check::Database, broken.then_some(None));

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

    let connectors = core.connectors().await?;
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
        Check::Database => core.reindex_database().await?,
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
