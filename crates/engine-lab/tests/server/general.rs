//! The general settings: changing the program to a newer version, and restarting.

use std::{fs, process::Command, sync::Arc};

use sha2::{Digest, Sha256};
use tokio::net::TcpListener;

use super::*;

/// The name of the package of this computer in a release.
const PACKAGE: &str = if cfg!(windows) {
    "anarchy-bot-windows-x64.zip"
} else if cfg!(target_os = "macos") {
    "anarchy-bot-macos-arm64.tar.gz"
} else if cfg!(target_arch = "aarch64") {
    "anarchy-bot-linux-arm64.tar.gz"
} else {
    "anarchy-bot-linux-x64.tar.gz"
};
const OLD: &str = "the program there is";

/// How a release is wrong.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Flaw {
    /// The published sum is of something else.
    Sum,
    /// The package stops in the middle.
    Cut,
    /// It never comes.
    Stuck,
    /// It comes whole, and what is in it does not start.
    Broken,
    Older,
}

/// A page of releases of this machine, with one release.
struct Releases {
    address: String,
}

impl Releases {
    async fn serving(flaw: Flaw) -> Result<Self> {
        let folder = tempfile::tempdir()?;
        let program = format!("anarchy-bot{}", std::env::consts::EXE_SUFFIX);
        fs::write(folder.path().join(&program), "not a program")?;
        // Every system we run on has one that writes its own kind of package.
        let packed = Command::new("tar")
            .args(["-a", "-cf", PACKAGE, &program])
            .current_dir(folder.path())
            .status()?;
        ensure!(packed.success(), "could not pack");
        let package = fs::read(folder.path().join(PACKAGE))?;
        let sum: String = Sha256::digest(&package)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let sum = match flaw {
            Flaw::Sum => "0".repeat(64),
            _ => sum,
        };

        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let here = format!("http://{}", listener.local_addr()?);
        let tag = if flaw == Flaw::Older {
            "v0.0.0"
        } else {
            "v99.0.0"
        };
        let asset = |name: &str, size: usize| json!({"name": name, "size": size, "browser_download_url": format!("{here}/{name}")});
        let told = json!({"tag_name": tag, "assets": [asset(PACKAGE, package.len()), asset("SHA256SUMS", 100)]});
        let told = told.to_string().into_bytes();
        let sums = format!("{sum}  {PACKAGE}\n").into_bytes();
        let pages = Arc::new((told, sums, package));
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let pages = Arc::clone(&pages);
                tokio::spawn(async move {
                    let mut asked = [0; 4096];
                    let read = socket.read(&mut asked).await?;
                    let asked = String::from_utf8_lossy(&asked[..read]);
                    let (told, sums, package) = &*pages;
                    let body = match asked.split(' ').nth(1).unwrap_or_default() {
                        "/latest" => told,
                        "/SHA256SUMS" => sums,
                        _ => package,
                    };
                    let is_package = body.len() == package.len() && body == package;
                    if is_package && flaw == Flaw::Stuck {
                        std::future::pending::<()>().await;
                    }
                    let head = format!(
                        "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
                        body.len()
                    );
                    socket.write_all(head.as_bytes()).await?;
                    let sent = match is_package && flaw == Flaw::Cut {
                        true => body.len() / 2,
                        false => body.len(),
                    };
                    socket.write_all(&body[..sent]).await?;
                    socket.shutdown().await
                });
            }
        });
        Ok(Self {
            address: format!("{here}/latest"),
        })
    }
}

/// A server whose program is a file of its folders, and whose releases are these.
async fn updating(releases: &Releases) -> Result<(Running, Tab, PathBuf)> {
    let folders = Folders::new()?;
    let program = folders
        .root
        .path()
        .join(format!("anarchy-bot{}", std::env::consts::EXE_SUFFIX));
    fs::write(&program, OLD)?;
    let mut config = folders.config(PING_EVERY);
    config.updates = Updates {
        program: Some(program.clone()),
        releases: Some(releases.address.clone()),
        contained: false,
    };
    let running = Running::configured(folders, config).await?;
    let tab = running.tab().await?;
    Ok((running, tab, program))
}

impl Tab {
    /// The general settings a command answers with.
    async fn general(&mut self, command: Value) -> Result<Value> {
        let frames = self.done(command).await?;
        Ok(frames.last().context("no reply")?["general"].clone())
    }

    /// The program, once it is busy with nothing.
    async fn settled(&mut self) -> Result<Value> {
        timeout(PATIENCE, async {
            loop {
                let general = self.general(json!({"type": "general"})).await?;
                if general["program"]["busy"].is_null() {
                    return Ok(general["program"].clone());
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        })
        .await?
    }
}

/// Asks for an update from these releases, and returns the program as told once it settled,
/// having checked that nothing of it was changed.
async fn left_as_it_was(flaw: Flaw) -> Result<Value> {
    let releases = Releases::serving(flaw).await?;
    let (running, mut tab, program) = updating(&releases).await?;

    tab.done(json!({"type": "updateProgram"})).await?;
    let told = tab.settled().await?;

    assert_eq!(fs::read_to_string(&program)?, OLD);
    running.server.shutdown().await;
    Ok(told)
}

#[tokio::test]
async fn what_does_not_come_as_published_or_does_not_start_changes_nothing() -> Result<()> {
    for (flaw, problem) in [
        (Flaw::Sum, "checksum"),
        (Flaw::Cut, "unreachable"),
        (Flaw::Broken, "start"),
    ] {
        assert_eq!(left_as_it_was(flaw).await?["problem"], problem);
    }
    Ok(())
}

#[tokio::test]
async fn an_older_release_is_not_taken() -> Result<()> {
    let told = left_as_it_was(Flaw::Older).await?;

    assert!(
        told["latest"].is_null() && told["problem"].is_null(),
        "{told}"
    );
    assert!(told["lookedAt"].is_i64());
    Ok(())
}

#[tokio::test]
async fn two_who_ask_to_update_at_once_get_one_update() -> Result<()> {
    let releases = Releases::serving(Flaw::Stuck).await?;
    let (running, mut tab, _) = updating(&releases).await?;
    let mut other = running.tab().await?;

    let told = tab.general(json!({"type": "updateProgram"})).await?;
    let refusal = other.refusal(json!({"type": "updateProgram"})).await?;

    assert_eq!(told["program"]["busy"], "updating");
    assert_eq!(refusal.1, "busy");
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_restart_waits_for_the_bots_unless_it_is_wanted_at_once() -> Result<()> {
    let Team {
        running,
        mut tab,
        nina,
    } = Team::start().await?;
    let asked = running.server.restart_asked();
    tokio::pin!(asked);
    tab.done(create(&new_id(), &nina, "use bash make")).await?;
    tab.workspace_where(|it| it["requests"][0]["approval"]["command"] == "make")
        .await?;
    // One waits for the person, and another talks on: only that one is waited for.
    let talking = new_id();
    tab.done(create(&talking, &nina, "slow")).await?;
    tab.until(|frame| frame["type"] == "text" && frame["conversationId"] == talking.as_str())
        .await?;

    let told = tab
        .general(json!({"type": "restart", "atOnce": false}))
        .await?;

    assert_eq!(told["atWork"].as_array().map(Vec::len), Some(1), "{told}");
    assert_eq!(told["atWork"][0]["agentId"], nina.as_str());
    assert_eq!(told["program"]["busy"], "restarting");
    let early = timeout(Duration::from_secs(1), &mut asked).await;
    assert!(early.is_err(), "did not wait");
    tab.done(json!({"type": "restart", "atOnce": true})).await?;
    timeout(PATIENCE, asked).await?;
    running.server.shutdown().await;
    Ok(())
}
