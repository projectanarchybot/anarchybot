//! Keeping the tools of the accounts in day.

use std::{
    future::ready,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use anarchy_core::InstallFailure;
use anarchy_store::{Engine, Language, PersonId, PushSubscription};
use anyhow::{Context, Result, bail};
use axum::{Router, routing::get};
use engine_lab::{FakeAway, PUSH_KEYS, Serving, Team, sha256_hex};
use tokio::time::sleep;

use super::fake;

pub(super) const NEW: &str = "99.0.0";
/// Time enough for a second notice to come, if there were one.
const SETTLED: Duration = Duration::from_millis(500);
/// What comes as the newer program, which starts nowhere.
pub(super) const BROKEN: &[u8] = b"not a program";

/// The site of the makers, with `latest` as the newest Claude Code, whose program is said to be
/// `program` and comes as `sent`. Returns it and how many times the program was asked for.
pub(super) async fn makers(
    latest: &'static str,
    program: &[u8],
    sent: Vec<u8>,
) -> Result<(Serving, Arc<AtomicUsize>)> {
    makers_after(latest, program, sent, Duration::ZERO).await
}

/// The same, with the program coming only `after` a wait.
async fn makers_after(
    latest: &'static str,
    program: &[u8],
    sent: Vec<u8>,
    after: Duration,
) -> Result<(Serving, Arc<AtomicUsize>)> {
    let asked_for = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&asked_for);
    let sum = sha256_hex(program);
    let build = format!(r#"{{"checksum":"{sum}","size":{}}}"#, program.len());
    let platforms: Vec<_> = ["linux", "darwin", "win32"]
        .iter()
        .flat_map(|system| {
            ["x64", "arm64", "x64-musl", "arm64-musl"]
                .map(|processor| format!(r#""{system}-{processor}":{build}"#))
        })
        .collect();
    let manifest = format!(r#"{{"platforms":{{{}}}}}"#, platforms.join(","));
    let program = get(move || {
        counted.fetch_add(1, Ordering::Relaxed);
        let sent = sent.clone();
        async move {
            sleep(after).await;
            sent
        }
    });
    let router = Router::new()
        .route("/claude/latest", get(move || ready(latest)))
        .route(
            &format!("/claude/{latest}/manifest.json"),
            get(move || ready(manifest.clone())),
        )
        .route(&format!("/claude/{latest}/{{platform}}/{{file}}"), program);
    Ok((Serving::start(router).await?, asked_for))
}

#[tokio::test]
async fn a_newer_version_that_does_not_start_is_told_once_and_not_tried_again() -> Result<()> {
    let (site, asked_for) = makers(NEW, BROKEN, BROKEN.to_vec()).await?;
    let away = FakeAway::start().await?;
    let team = Team::start_with(fake(), 4, |settings| {
        settings.tool_site = Some(site.origin.clone());
        settings.push_service = Some(away.origin().to_owned());
    })
    .await?;
    let browser_id = team
        .core
        .add_extension([3; 32], "browser".to_owned(), PersonId::owner())
        .await?;
    let subscription = PushSubscription {
        browser_id,
        endpoint: away.endpoint("ok"),
        p256dh: PUSH_KEYS.0.to_owned(),
        auth: PUSH_KEYS.1.to_owned(),
        language: Language::Pt,
    };
    team.core.subscribe(subscription).await?;

    team.core.keep_tools_in_day().await?;
    team.core.keep_tools_in_day().await?;

    let (on, tools) = team.core.tools_in_day().await?;
    let claude = tools
        .iter()
        .find(|tool| tool.engine == Engine::Claude)
        .context("no tool told")?;
    assert!(on);
    assert_eq!(claude.version, "9.9.9");
    assert_eq!(claude.failed.as_deref(), Some(NEW));
    assert_eq!(claude.changed_at, None);
    assert_eq!(asked_for.load(Ordering::Relaxed), 1);
    away.first_push("ok").await?;
    sleep(SETTLED).await;
    assert_eq!(away.pushed("ok").len(), 1);
    Ok(())
}

/// Whether an installation that was asked for is over, and how it failed when it did.
async fn installed(team: &Team) -> Result<Option<InstallFailure>> {
    for _ in 0..200 {
        let status = team.core.tools_status(false).await?;
        match status.installing {
            None => return Ok(None),
            Some(one) if one.failed.is_some() => return Ok(one.failed),
            Some(_) => sleep(Duration::from_millis(50)).await,
        }
    }
    bail!("it is still being installed")
}

/// A team whose makers send `sent` for a newer Claude Code, `after` a wait.
async fn installing(sent: Vec<u8>, after: Duration) -> Result<(Team, Serving)> {
    let (site, _) = makers_after(NEW, BROKEN, sent, after).await?;
    let team = Team::start_with(fake(), 4, |settings| {
        settings.tool_site = Some(site.origin.clone());
    })
    .await?;
    team.core.install_tool("claude".parse()?, None)?;
    Ok((team, site))
}

/// The person is told why, and may try again: the version in use stays.
#[tokio::test]
async fn an_installer_that_fails_says_why_and_leaves_the_one_there_was() -> Result<()> {
    let (team, _site) = installing(BROKEN.to_vec(), Duration::ZERO).await?;

    assert_eq!(installed(&team).await?, Some(InstallFailure::Broken));
    let (_, tools) = team.core.tools_in_day().await?;
    let claude = tools.iter().find(|tool| tool.engine == Engine::Claude);
    assert_eq!(claude.context("no tool told")?.version, "9.9.9");
    Ok(())
}

/// Stopped while it comes, nothing is told as failed and another may be asked for.
#[tokio::test]
async fn an_installer_that_takes_long_is_stopped_by_the_person() -> Result<()> {
    let (team, _site) = installing(BROKEN.to_vec(), Duration::from_secs(600)).await?;
    let status = team.core.tools_status(false).await?;
    assert!(status.installing.is_some_and(|one| one.failed.is_none()));

    team.core.stop_installing();

    assert_eq!(installed(&team).await?, None);
    team.core.install_tool("claude".parse()?, None)?;
    Ok(())
}
