use std::{collections::HashMap, sync::atomic::AtomicU64};

use anarchy_store::Store;
#[cfg(unix)]
use anyhow::Context;
use anyhow::{Result, ensure};
use sha2::{Digest, Sha256};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::TcpListener,
};

use super::*;
use crate::{Programs, Settings};

const TOOL: Listed = Listed {
    id: "made-up",
    name: "Made Up",
    licence: "MIT",
    source: Source::GitHub("nobody/made-up"),
    version: "1.0.0",
    program: Some(["tool", "tool.exe"]),
    script: None,
    args: &[],
    env: &[],
    sign_in: None,
    builds: &[],
};

/// Answers the greeting and the opening of a conversation, as a tool of the protocol does.
#[cfg(unix)]
const ANSWERS: &str = r#"#!/bin/sh
read -r greeting
echo '{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1}}'
read -r opening
echo '{"jsonrpc":"2.0","id":2,"result":{"sessionId":"s"}}'
cat > /dev/null
"#;

/// A site with these files, each asked for by its name.
async fn site(files: &[(&'static str, &'static str)]) -> Result<String> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = format!("http://{}", listener.local_addr()?);
    let files: HashMap<_, _> = files.iter().copied().collect();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let mut stream = BufReader::new(stream);
            let mut asked = String::new();
            if stream.read_line(&mut asked).await.is_err() {
                continue;
            }
            let name = asked.split_whitespace().nth(1).unwrap_or_default();
            let body = files.get(name.trim_start_matches('/')).copied();
            let status = if body.is_some() { 200 } else { 404 };
            let body = body.unwrap_or_default();
            let answer = format!(
                "HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            // One that stopped listening is served no further.
            let _ = stream.get_mut().write_all(answer.as_bytes()).await;
        }
    });
    Ok(address)
}

async fn core(folder: &Path, site: String) -> Result<Core> {
    let programs = Programs {
        claude: folder.join("claude"),
        codex: folder.join("codex"),
    };
    let mut settings = Settings::new(programs, folder.to_owned(), 1);
    settings.tool_site = Some(site);
    let store = Store::open(&folder.join("data.db"))?;
    Ok(Core::start(store, settings).await?)
}

fn release(version: &str, file: &str, content: &str) -> AcpRelease {
    let sum = Sha256::digest(content);
    AcpRelease {
        version: version.to_owned(),
        file: file.to_owned(),
        bytes: Some(content.len() as u64),
        sum: Some(sum.iter().map(|byte| format!("{byte:02x}")).collect()),
    }
}

async fn install(core: &Core, release: &AcpRelease) -> Result<(), InstallFailure> {
    let (done, cancel) = (AtomicU64::new(0), CancellationToken::new());
    core.inner
        .install_release(&TOOL, release, &done, &cancel)
        .await
}

#[tokio::test]
async fn what_is_not_what_its_maker_published_is_not_kept() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let core = core(folder.path(), site(&[("one", "altered")]).await?).await?;

    let ended = install(&core, &release("1.0.0", "one", "genuine")).await;

    ensure!(ended == Err(InstallFailure::Checksum));
    ensure!(core.inner.store.acp_tools().await?.is_empty());
    core.shutdown().await;
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn a_version_that_does_not_open_leaves_the_one_before() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let served = site(&[("one", ANSWERS), ("two", "#!/bin/sh\nexit 1\n")]).await?;
    let core = core(folder.path(), served).await?;

    let mut first = release("1.0.0", "one", ANSWERS);
    // One whose maker publishes no sum is taken as it comes.
    first.sum = None;
    let ended = install(&core, &first).await;
    ensure!(ended.is_ok(), "{ended:?}");
    let ended = install(&core, &release("2.0.0", "two", "#!/bin/sh\nexit 1\n")).await;
    ensure!(ended == Err(InstallFailure::Broken), "{ended:?}");

    let tools = core.inner.store.acp_tools().await?;
    let kept = tools.first().context("nothing was kept")?;
    ensure!(kept.version == "1.0.0" && kept.signed_in);
    ensure!(folder.path().join("tools/made-up/1.0.0/tool").is_file());
    ensure!(!folder.path().join("tools/made-up/2.0.0").exists());
    core.shutdown().await;
    Ok(())
}

#[test]
fn only_versions_that_can_name_a_folder_are_taken() {
    let said =
        |version: &str| format!(r#"{{"tag_name":"{version}","assets":[{{"name":"a","size":1}}]}}"#);
    assert_eq!(
        github_release(said("v2.0.1-rc.1").as_bytes(), "a").map(|release| release.version),
        Some("2.0.1-rc.1".to_owned())
    );
    for version in ["..", "1/2", "v", "latest"] {
        assert_eq!(
            github_release(said(version).as_bytes(), "a"),
            None,
            "{version}"
        );
    }
}

#[test]
fn a_file_the_system_does_not_let_be_written_is_told_apart() {
    use std::io::{Error, ErrorKind};

    let said = |kind: ErrorKind| written(&Error::from(kind));

    assert_eq!(said(ErrorKind::PermissionDenied), InstallFailure::Blocked);
    assert_eq!(said(ErrorKind::StorageFull), InstallFailure::Disk);
    assert_eq!(said(ErrorKind::InvalidData), InstallFailure::Broken);
}

/// A manifest that points elsewhere would have the server run a file of whoever wrote it.
#[test]
fn only_a_file_of_the_maker_of_antigravity_is_taken_from_its_manifest() {
    let sum = "ab".repeat(64);
    let said = |url: &str| format!(r#"{{"version":"1.7.0","url":"{url}","sha512":"{sum}"}}"#);
    let here = format!("{ANTIGRAVITY_FILES}/1.7.0-1/linux-x64/cli_linux_x64.tar.gz");
    let taken = antigravity_release(said(&here).as_bytes());
    assert_eq!(
        taken.map(|release| (release.version, release.file, release.sum)),
        Some((
            "1.7.0".to_owned(),
            "1.7.0-1/linux-x64/cli_linux_x64.tar.gz".to_owned(),
            Some(sum.clone())
        ))
    );
    for url in [
        "https://example.com/antigravity.tar.gz".to_owned(),
        format!("{ANTIGRAVITY_FILES}.example.com/a"),
        format!("{ANTIGRAVITY_FILES}/../a"),
        format!("{ANTIGRAVITY_FILES}/a/"),
        format!("{ANTIGRAVITY_FILES}/a?b=c"),
    ] {
        assert_eq!(antigravity_release(said(&url).as_bytes()), None, "{url}");
    }
}
