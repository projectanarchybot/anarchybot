//! Browsers and the files a restore accepts.

use anarchy_store::{Browser, BrowserId, PersonId, Role, Store, StoreError, backups, restore};
use anyhow::{Context, Result};
use rusqlite::Connection;

#[tokio::test]
async fn a_browser_not_seen_for_too_long_is_gone() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let store = Store::open(&folder.path().join("team.db"))?;
    let browser = |seen_at| Browser {
        id: BrowserId::random(),
        name: "Firefox".to_owned(),
        seen_at,
        person_id: PersonId::owner(),
        extension: false,
        anywhere: false,
    };
    let old = browser(100);
    store.add_browser([1; 32], old.clone(), 0).await?;

    assert_eq!(
        store.browser([1; 32], 99, false).await?,
        Some((old.clone(), Role::Owner, true))
    );
    assert_eq!(store.browser([1; 32], 100, false).await?, None);
    assert_eq!(store.browser([2; 32], 0, false).await?, None);
    // Noted only when the last note is old enough.
    store.see_browser(old.id.clone(), 500, 50).await?;
    assert_eq!(store.browsers(0).await?[0].seen_at, 100);
    store.see_browser(old.id.clone(), 500, 100).await?;
    assert_eq!(store.browsers(0).await?[0].seen_at, 500);
    // Adding another forgets the ones that expired.
    store.add_browser([2; 32], browser(1000), 500).await?;
    assert_eq!(store.browsers(0).await?.len(), 1);
    Ok(())
}

#[tokio::test]
async fn only_a_database_this_program_can_read_is_restored() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let database = folder.path().join("team.db");
    let kept = folder.path().join("backups");
    let store = Store::open(&database)?;
    let files = folder.path().join("files");
    store.back_up(kept.clone(), files.clone(), 0).await?;
    store.close();
    let backup = backups(&kept)?.pop().context("no backup")?.path;
    assert!(backup.ends_with("anarchy-19700101T000000.000Z.db"));

    let changed = |change: &str| -> Result<_> {
        let file = folder.path().join("changed.db");
        std::fs::copy(&backup, &file)?;
        Connection::open(&file)?.execute_batch(change)?;
        Ok(restore(&database, &files, &file, 1))
    };
    let newer = changed("PRAGMA user_version = 999")?;
    assert!(matches!(newer, Err(StoreError::Newer { found: 999, .. })));
    let foreign = changed("PRAGMA user_version = 0")?;
    assert!(matches!(foreign, Err(StoreError::Damaged)));
    assert!(restore(&database, &files, &backup, 1)?.is_some());
    Store::open(&database)?;
    Ok(())
}
