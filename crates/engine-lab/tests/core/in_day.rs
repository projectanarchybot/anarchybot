//! Keeping the tools of the accounts in day.

use std::{
    net::Ipv4Addr,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use anarchy_store::Engine;
use anyhow::{Context, Result};
use engine_lab::Team;
use sha2::{Digest, Sha256};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

use super::fake;

const NEW: &str = "99.0.0";
/// What comes as the newer program, which starts nowhere.
const BROKEN: &[u8] = b"not a program";

/// The site of the makers, with a newer version of Claude Code that does not start. Returns its
/// address and how many times the program itself was asked for.
async fn makers() -> Result<(String, Arc<AtomicUsize>)> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let site = format!("http://{}", listener.local_addr()?);
    let asked_for = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&asked_for);
    let sum: String = Sha256::digest(BROKEN)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let build = format!(r#"{{"checksum":"{sum}","size":{}}}"#, BROKEN.len());
    let platforms: Vec<_> = ["linux", "darwin", "win32"]
        .iter()
        .flat_map(|system| {
            ["x64", "arm64", "x64-musl", "arm64-musl"]
                .map(|processor| format!(r#""{system}-{processor}":{build}"#))
        })
        .collect();
    let manifest = format!(r#"{{"platforms":{{{}}}}}"#, platforms.join(","));
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let (manifest, counted) = (manifest.clone(), Arc::clone(&counted));
            tokio::spawn(async move {
                let mut asked = [0; 4096];
                let read = socket.read(&mut asked).await?;
                let asked = String::from_utf8_lossy(&asked[..read]).into_owned();
                let path = asked.split(' ').nth(1).unwrap_or_default();
                let (status, body) = if path == "/claude/latest" {
                    ("200 OK", NEW.as_bytes().to_vec())
                } else if path == format!("/claude/{NEW}/manifest.json") {
                    ("200 OK", manifest.into_bytes())
                } else if path.starts_with(&format!("/claude/{NEW}/")) {
                    counted.fetch_add(1, Ordering::Relaxed);
                    ("200 OK", BROKEN.to_vec())
                } else {
                    ("404 Not Found", Vec::new())
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                socket.write_all(head.as_bytes()).await?;
                socket.write_all(&body).await?;
                socket.shutdown().await
            });
        }
    });
    Ok((site, asked_for))
}

#[tokio::test]
async fn a_newer_version_that_does_not_start_is_told_and_not_tried_again() -> Result<()> {
    let (site, asked_for) = makers().await?;
    let team = Team::start_with(fake(), 4, |settings| settings.tool_site = Some(site)).await?;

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
