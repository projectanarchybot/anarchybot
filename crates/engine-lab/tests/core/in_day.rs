//! Keeping the tools of the accounts in day.

use std::{
    future::ready,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use anarchy_store::Engine;
use anyhow::{Context, Result};
use axum::{Router, routing::get};
use engine_lab::{Serving, Team, sha256_hex};

use super::fake;

const NEW: &str = "99.0.0";
/// What comes as the newer program, which starts nowhere.
const BROKEN: &[u8] = b"not a program";

/// The site of the makers, with a newer version of Claude Code that does not start. Returns it
/// and how many times the program itself was asked for.
async fn makers() -> Result<(Serving, Arc<AtomicUsize>)> {
    let asked_for = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&asked_for);
    let sum = sha256_hex(BROKEN);
    let build = format!(r#"{{"checksum":"{sum}","size":{}}}"#, BROKEN.len());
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
        ready(BROKEN)
    });
    let router = Router::new()
        .route("/claude/latest", get(|| ready(NEW)))
        .route(
            &format!("/claude/{NEW}/manifest.json"),
            get(move || ready(manifest.clone())),
        )
        .route(&format!("/claude/{NEW}/{{platform}}/{{file}}"), program);
    Ok((Serving::start(router).await?, asked_for))
}

#[tokio::test]
async fn a_newer_version_that_does_not_start_is_told_and_not_tried_again() -> Result<()> {
    let (site, asked_for) = makers().await?;
    let team = Team::start_with(fake(), 4, |settings| {
        settings.tool_site = Some(site.origin.clone());
    })
    .await?;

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
    Ok(())
}
