//! The copy of the backup kept somewhere else too, and the way back to an empty server from it.

use std::{fs, path::Path, time::Duration};

use anarchy_server::{CopyFrom, restore_elsewhere};
use engine_lab::FakeBucket;
use tokio::time::{sleep, timeout};

use super::{backups::conversations_of, care::care, *};

/// Waits until the screen would tell this about the copies.
pub(super) async fn copies_where(tab: &mut Tab, matches: impl Fn(&Value) -> bool) -> Result<Value> {
    let mut copies = Value::Null;
    let waited = timeout(Duration::from_secs(60), async {
        loop {
            copies = care(tab, json!({"type": "copies"})).await?;
            if matches(&copies) {
                return anyhow::Ok(());
            }
            sleep(Duration::from_millis(50)).await;
        }
    });
    let waited = waited.await;
    waited.with_context(|| format!("the copy did not get there: {copies}"))??;
    Ok(copies)
}

async fn key_of_the_copies(tab: &mut Tab) -> Result<String> {
    let made = care(tab, json!({"type": "copyKey"})).await?;
    Ok(made["key"].as_str().context("no key")?.to_owned())
}

/// A team with one conversation, a backup of it, and a key to lock its copies with.
async fn team_with_a_backup() -> Result<(Team, String, String)> {
    let mut team = Team::start().await?;
    let (kept, _) = team.answered("echo um").await?;
    team.tab.settings(json!({"type": "backUp"})).await?;
    let locked_with = key_of_the_copies(&mut team.tab).await?;
    Ok((team, kept, locked_with))
}

/// Throws the data away and brings it back from the copy, which must hold `kept`. `again` turns
/// the copies on with no key of theirs typed.
async fn thrown_away_and_back(team: Team, from: CopyFrom, kept: &str, again: Value) -> Result<()> {
    let Team { running, tab, .. } = team;
    drop(tab);
    let Running {
        server, folders, ..
    } = running;
    server.shutdown().await;
    let data = folders.root.path().join("data");
    fs::remove_dir_all(&data)?;

    let aside = restore_elsewhere(&data, None, &from).await?;

    assert!(aside.is_none(), "there was nothing to keep aside");
    let running = Running::over(folders, PING_EVERY).await?;
    let mut tab = running.tab().await?;
    assert_eq!(conversations_of(&tab), [kept]);
    // The new machine cannot open what the old one sealed, and does not send with it.
    tab.refused(again).await?;
    running.server.shutdown().await;
    Ok(())
}

fn received(data: &Path) -> Result<usize> {
    Ok(fs::read_dir(data.join("received"))?.count())
}

#[tokio::test]
async fn a_copy_kept_by_another_server_brings_back_an_empty_one() -> Result<()> {
    let keeper = Running::start().await?;
    let mut keeping = keeper.tab().await?;
    let taken = care(&mut keeping, json!({"type": "acceptCopies", "on": true})).await?;
    let server_key = taken["key"].as_str().context("no key")?.to_owned();
    let address = taken["address"].as_str().context("no address")?.to_owned();
    let (mut team, kept, locked_with) = team_with_a_backup().await?;
    let set = json!({"type": "setCopies", "kind": "server", "address": address,
        "secret": "wrong", "lockedWith": locked_with});

    care(&mut team.tab, set.clone()).await?;
    copies_where(&mut team.tab, |copies| copies["failed"] == true).await?;
    let checkup = care(&mut team.tab, json!({"type": "checkup"})).await?;
    let problems = checkup["problems"].as_array().into_iter().flatten();
    assert!(
        problems
            .into_iter()
            .any(|problem| problem["kind"] == "backup"),
        "{checkup}"
    );
    let mut right = set;
    right["secret"] = json!(server_key);
    care(&mut team.tab, right).await?;
    let copies = copies_where(&mut team.tab, |copies| copies["sentAt"].is_i64()).await?;

    assert_eq!(copies["failed"], false);
    assert_eq!(received(&keeper.folders.root.path().join("data"))?, 1);
    let again = json!({"type": "setCopies", "kind": "server", "address": address,
        "secret": server_key});
    let from = CopyFrom {
        address,
        region: String::new(),
        access_key: String::new(),
        secret: server_key.into(),
        key: locked_with.into(),
    };
    thrown_away_and_back(team, from, &kept, again).await?;
    keeper.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_bucket_keeps_the_last_seven_and_a_cut_send_goes_on() -> Result<()> {
    let bucket = FakeBucket::start().await?;
    let (mut team, kept, locked_with) = team_with_a_backup().await?;
    // Everything but what says it is whole gets there.
    bucket.refuse("done");
    let set = json!({"type": "setCopies", "kind": "bucket", "address": bucket.address(),
        "accessKey": FakeBucket::ACCESS_KEY, "secret": FakeBucket::SECRET,
        "lockedWith": locked_with});
    care(&mut team.tab, set).await?;
    copies_where(&mut team.tab, |copies| copies["failed"] == true).await?;
    assert_eq!(bucket.writes("/00000"), 1);

    // Said again with no key typed, the same place keeps the ones it has.
    let again = json!({"type": "setCopies", "kind": "bucket", "address": bucket.address(),
        "accessKey": FakeBucket::ACCESS_KEY});
    care(&mut team.tab, again).await?;
    copies_where(&mut team.tab, |copies| copies["sentAt"].is_i64()).await?;

    assert_eq!(bucket.writes("/00000"), 1, "a part was sent again");
    for _ in 0..8 {
        let settings = team.tab.settings(json!({"type": "backUp"})).await?;
        let at = settings["backup"]["at"].clone();
        copies_where(&mut team.tab, |copies| copies["sentAt"] == at).await?;
    }
    // The old ones are taken away after the new one is noted whole.
    let whole = || {
        let names = bucket.names();
        names.iter().filter(|name| name.ends_with("/done")).count()
    };
    assert_eq!(whole(), 7, "{:?}", bucket.names());
    assert_eq!(bucket.names().len(), 14);

    let again = json!({"type": "setCopies", "kind": "bucket", "address": bucket.address(),
        "accessKey": FakeBucket::ACCESS_KEY, "secret": FakeBucket::SECRET});
    let from = CopyFrom {
        address: bucket.address().to_owned(),
        region: "us-east-1".to_owned(),
        access_key: FakeBucket::ACCESS_KEY.to_owned(),
        secret: FakeBucket::SECRET.to_owned().into(),
        key: locked_with.into(),
    };
    thrown_away_and_back(team, from, &kept, again).await
}
