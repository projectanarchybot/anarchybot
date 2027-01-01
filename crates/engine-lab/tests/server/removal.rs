//! "Remover o servidor": nothing is erased before the time to give up, nor without its copy, and
//! what is erased is only what the server made. Each test removes a server it made itself.

use std::fs;

use anarchy_server::{Uninstall, finish_removal};

use super::{care::care, moving::download, *};

/// A server with one bot, taken off the machine as `uninstall` says.
async fn started(uninstall: Uninstall) -> Result<(Running, Tab, String)> {
    let folders = Folders::new()?;
    let mut config = folders.config(PING_EVERY);
    config.uninstall = uninstall;
    let running = Running::configured(folders, config).await?;
    let mut tab = running.tab().await?;
    tab.new_agent("Nina").await?;
    let called = tab.workspace["serverName"].as_str().unwrap_or("anarchy");
    let called = called.to_owned();
    Ok((running, tab, called))
}

fn remove(name: &str, copy: bool) -> Value {
    json!({"type": "removeServer", "name": name, "copy": copy})
}

/// Downloads the copy a removal waits for: how that went, and what came.
async fn take_copy(running: &Running, tab: &mut Tab) -> Result<(u16, Vec<u8>)> {
    let made = care(tab, json!({"type": "downloadCopy"})).await?;
    let address = made["address"].as_str().context("no address")?;
    let (status, _, copy) = download(running, address).await?;
    Ok((status, copy))
}

/// Where the server keeps its data, and the end of waiting for it to ask to be started again.
fn watched(running: &Running) -> (PathBuf, impl Future<Output = ()> + use<>) {
    let data = running.folders.root.path().join("data");
    (data, running.server.restart_asked())
}

/// Stops the server and checks that nothing was written down to erase.
async fn nothing_was_asked(running: Running) -> Result<()> {
    let data = running.folders.root.path().join("data");
    let Running {
        server, folders, ..
    } = running;
    server.shutdown().await;
    assert!(finish_removal(&data)?.is_none(), "something was asked");
    assert!(data.join("anarchy.db").is_file());
    drop(folders);
    Ok(())
}

#[tokio::test]
async fn removing_takes_the_name_of_the_server_and_can_be_given_up() -> Result<()> {
    let (running, mut tab, called) = started(Uninstall::default()).await?;

    let refused = tab.refusal(remove("another", false)).await?;
    assert_eq!(refused.1, "invalid");
    // However its capitals are typed.
    tab.done(remove(&called.to_uppercase(), false)).await?;
    let told = tab
        .workspace_where(|workspace| workspace["removal"]["at"].is_i64())
        .await?;
    // Where the program cannot take itself away, nothing is given to be typed.
    assert_eq!(told["removal"]["programGoes"], Value::Null);
    assert_eq!(told["removal"]["command"], Value::Null);
    // One at a time.
    assert_eq!(tab.refusal(remove(&called, false)).await?.1, "busy");
    tab.done(json!({"type": "giveUpRemoval"})).await?;
    tab.workspace_where(|workspace| workspace["removal"].is_null())
        .await?;

    nothing_was_asked(running).await
}

#[tokio::test]
async fn the_server_is_erased_once_its_copy_went_out_and_the_installer_is_run() -> Result<()> {
    let installer = tempfile::tempdir()?;
    let (name, script) = if cfg!(windows) {
        (
            "install.ps1",
            "$args -join ' ' | Set-Content (Join-Path $PSScriptRoot 'ran')\n",
        )
    } else {
        ("install.sh", "echo \"$@\" > \"$(dirname \"$0\")/ran\"\n")
    };
    fs::write(installer.path().join(name), script)?;
    let (running, mut tab, called) = started(Uninstall {
        installer: Some(installer.path().join(name)),
        wait: Some(Duration::from_millis(500)),
        ..Uninstall::default()
    })
    .await?;
    let (data, asked) = watched(&running);

    // Answered only once the copy is out.
    let removal = tab.ask(remove(&called, true)).await?;
    tab.workspace_where(|workspace| workspace["removal"]["download"] == true)
        .await?;
    let (status, copy) = take_copy(&running, &mut tab).await?;
    assert_eq!(status, 200);
    assert!(!copy.is_empty());
    let frames = tab.until(|frame| frame["request"] == removal).await?;
    let reply = frames.last().context("no reply")?;
    assert!(reply["error"].is_null(), "refused: {reply}");
    timeout(PATIENCE, asked).await?;

    let Running {
        server, folders, ..
    } = running;
    server.shutdown().await;
    assert!(data.join("anarchy.db").is_file(), "erased while in use");
    let left = finish_removal(&data)?.context("nothing was asked")?;
    let kept: Vec<_> = fs::read_dir(&data)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name())
        .collect();
    assert!(kept.is_empty(), "left behind: {kept:?}");
    left.take_program_away()?;
    let ran = installer.path().join("ran");
    timeout(PATIENCE, async {
        while !fs::read_to_string(&ran).is_ok_and(|said| said.ends_with('\n')) {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await?;
    assert_eq!(
        fs::read_to_string(&ran)?.trim(),
        "uninstall --delete-data --yes"
    );
    drop(folders);
    Ok(())
}

/// Catches a server installed for all saying that its program stays, or asking the system to take
/// it away before what it kept is erased, or with words of its own.
#[tokio::test]
async fn a_server_the_system_changes_asks_it_to_take_the_program_once_erased() -> Result<()> {
    let how = Uninstall {
        by_system: true,
        wait: Some(Duration::from_millis(500)),
        ..Uninstall::default()
    };
    let (running, mut tab, called) = started(how).await?;
    let (data, asked) = watched(&running);
    let request = data.join("update/remove");

    tab.done(remove(&called, false)).await?;
    tab.workspace_where(|workspace| workspace["removal"]["programGoes"] == true)
        .await?;
    timeout(PATIENCE, asked).await?;

    let Running {
        server, folders, ..
    } = running;
    server.shutdown().await;
    assert!(!request.exists(), "asked before anything was erased");
    let left = finish_removal(&data)?.context("nothing was asked")?;
    left.take_program_away()?;

    assert!(!data.join("anarchy.db").exists());
    assert_eq!(fs::metadata(&request)?.len(), 0);
    drop(folders);
    Ok(())
}

#[tokio::test]
async fn nothing_is_erased_when_the_copy_is_not_kept() -> Result<()> {
    let (running, mut tab, called) = started(Uninstall::default()).await?;
    let data = running.folders.root.path().join("data");
    let backups = data.join("backups");
    // The first copy is made soon after the start: only then is nothing writing there.
    timeout(PATIENCE, async {
        let made = || {
            fs::read_dir(&backups).is_ok_and(|files| {
                files
                    .flatten()
                    .any(|file| file.path().extension().is_some_and(|kind| kind == "db"))
            })
        };
        while !made() {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await?;
    // As a disk that takes no more: the copy cannot be written.
    fs::remove_dir_all(&backups)?;
    fs::write(&backups, "in the way")?;

    let removal = tab.ask(remove(&called, true)).await?;
    let (status, _) = take_copy(&running, &mut tab).await?;
    assert_eq!(status, 500);
    let frames = tab.until(|frame| frame["request"] == removal).await?;
    let reply = frames.last().context("no reply")?;
    assert_eq!(reply["reason"], "notCopied", "{reply}");

    nothing_was_asked(running).await
}
