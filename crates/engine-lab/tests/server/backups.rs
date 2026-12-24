//! Backups and the way back from one.

use std::{fs, path::PathBuf};

use anarchy_server::{back_up, restore};

use super::*;

/// The files of the backups, the oldest first.
fn backups(data: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(data.join("backups"))? {
        files.push(entry?.path());
    }
    files.sort();
    Ok(files)
}

/// The conversations a tab was told of when it began.
pub(super) fn conversations_of(tab: &Tab) -> Vec<&str> {
    let listed = tab.workspace["conversations"].as_array().into_iter();
    listed
        .flatten()
        .filter_map(|one| one["id"].as_str())
        .collect()
}

#[tokio::test]
async fn a_backup_is_private_and_only_the_last_ones_are_kept() -> Result<()> {
    let running = Running::start().await?;
    let mut tab = running.tab().await?;
    let mut settings = Value::Null;

    for _ in 0..16 {
        settings = tab.settings(json!({"type": "backUp"})).await?;
    }

    let backup = &settings["backup"];
    assert_eq!(backup["days"].as_array().map(Vec::len), Some(14));
    assert!(backup["at"].is_i64() && backup["bytes"].as_u64() > Some(0));
    assert_eq!(backup["failed"], Value::Null);
    let files = backups(&running.folders.root.path().join("data"))?;
    assert_eq!(files.len(), 14);
    assert_eq!(backup["folder"], "~/data/backups");
    let newest = files.iter().rev().map(|file| file.file_name()?.to_str());
    let names = backup["copies"].as_array().into_iter().flatten();
    assert!(names.map(|copy| copy["name"].as_str()).eq(newest));
    assert_eq!(backup["copies"][0]["at"], backup["at"]);
    assert_eq!(backup["copies"][0]["bytes"], backup["bytes"]);
    // Elsewhere a file is as private as the folder it is in.
    #[cfg(unix)]
    for file in files {
        use std::os::unix::fs::PermissionsExt;

        assert_eq!(fs::metadata(&file)?.permissions().mode() & 0o777, 0o600);
    }
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn restoring_brings_back_what_there_was() -> Result<()> {
    let mut team = Team::start().await?;
    let data = team.running.folders.root.path().join("data");
    let (kept, _) = team.answered("echo um").await?;
    // Beside the running server, as whoever keeps it does.
    back_up(&data, None)?;
    let (lost, _) = team.answered("echo dois").await?;
    let Team { running, tab, .. } = team;
    drop(tab);
    let backup = backups(&data)?.pop().context("no backup")?;

    let refused = restore(&data, None, &backup);
    assert!(refused.is_err(), "restored under a running server");
    let Running {
        server, folders, ..
    } = running;
    server.shutdown().await;
    let damaged = folders.root.path().join("damaged.db");
    let mut bytes = fs::read(&backup)?;
    let middle = bytes.len() / 2;
    bytes[middle..].fill(0x5a);
    fs::write(&damaged, bytes)?;
    let nonsense = folders.root.path().join("nonsense.db");
    fs::write(&nonsense, "not a database at all")?;
    let before = fs::read(data.join("anarchy.db"))?;
    for file in [&damaged, &nonsense] {
        assert!(restore(&data, None, file).is_err(), "{}", file.display());
    }
    assert_eq!(fs::read(data.join("anarchy.db"))?, before);
    let aside = restore(&data, None, &backup)?.context("nothing was kept aside")?;

    assert!(aside.exists());
    let running = Running::over(folders, PING_EVERY).await?;
    let tab = running.tab().await?;
    let ids = conversations_of(&tab);
    assert_eq!(ids, [kept.as_str()], "{lost} came after the backup");
    running.server.shutdown().await;
    Ok(())
}
