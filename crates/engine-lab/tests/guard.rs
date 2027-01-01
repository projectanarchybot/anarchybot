//! The watcher over a new version, with a program that imitates each way of passing ill.

use std::{
    env::consts::EXE_SUFFIX,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use anarchy_platform::signals;
use anarchy_server::{GuardPace, back_up, guard};
use anarchy_store::{Store, backups};
use anyhow::{Context, Result, ensure};
use rusqlite::Connection;
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::time::{sleep, timeout};

/// What the person wrote after the copy of before the change was made.
const WRITTEN: &str = "lembrar da consulta da Marina";
const PATIENCE: Duration = Duration::from_secs(90);
const PACE: GuardPace = GuardPace {
    tick: Duration::from_millis(50),
    look_every: Duration::from_millis(200),
    window: Duration::from_secs(5),
    // A busy machine takes seconds to start a program.
    first_up: Duration::from_secs(6),
};

/// A data folder whose program was just changed, the one of before beside it.
struct Change {
    _folder: TempDir,
    data: PathBuf,
    program: PathBuf,
}

fn written(database: &Path) -> Result<Vec<String>> {
    let connection = Connection::open(database)?;
    let mut all = connection.prepare("SELECT text FROM written")?;
    let texts = all.query_map([], |row| row.get(0))?;
    Ok(texts.collect::<rusqlite::Result<_>>()?)
}

impl Change {
    fn new(behaviour: &str) -> Result<Self> {
        let folder = tempfile::tempdir()?;
        let data = folder.path().join("data");
        fs::create_dir_all(data.join("update"))?;
        let program = folder.path().join(format!("anarchy-bot{EXE_SUFFIX}"));
        let fake = env!("CARGO_BIN_EXE_fake-program");
        fs::copy(fake, &program)?;
        fs::copy(
            fake,
            folder.path().join(format!("anarchy-bot{EXE_SUFFIX}.old")),
        )?;

        let (database, files) = (data.join("anarchy.db"), data.join("files"));
        Store::open(&database)?.close();
        back_up(&data, None)?;
        let copy = backups(&data.join("backups"))?.pop().context("no copy")?;
        let connection = Connection::open(&database)?;
        connection.execute("CREATE TABLE written (text TEXT NOT NULL)", [])?;
        connection.execute("INSERT INTO written VALUES (?1)", [WRITTEN])?;

        fs::write(data.join("behaviour"), behaviour)?;
        let watch = json!({
            "from": "0.0.0",
            "to": env!("CARGO_PKG_VERSION"),
            "program": program,
            "files": files,
            "copy": [copy.path, 1_000],
        });
        fs::write(data.join("update/watch.json"), watch.to_string())?;
        Ok(Self {
            _folder: folder,
            data,
            program,
        })
    }

    async fn watched(&self) -> Result<()> {
        let words = [OsString::from("--data"), self.data.clone().into()];
        timeout(PATIENCE, guard(&self.data, &words, PACE))
            .await
            .context("the watcher did not end")??;
        Ok(())
    }

    /// Waits for the program of before to be up again, asks it to end, and says what was told of
    /// the version gone back from.
    async fn gone_back(&self) -> Result<Value> {
        timeout(PATIENCE, async {
            while !self.data.join("old-up").exists() {
                sleep(Duration::from_millis(50)).await;
            }
        })
        .await
        .context("the program of before did not come back")?;
        signals::ask_to_stop(&self.data).await?;
        ensure!(self.program.exists(), "there is no program");
        ensure!(
            !self.data.join("update/watch.json").exists(),
            "it would be gone back from again"
        );
        let told = fs::read(self.data.join("update/went-back.json"))?;
        Ok(serde_json::from_slice(&told)?)
    }
}

/// Goes back from a version that passes ill, with what was written still there.
async fn goes_back_from(behaviour: &str) -> Result<()> {
    let change = Change::new(behaviour)?;

    change.watched().await?;
    let told = change.gone_back().await?;

    assert_eq!(told["version"], env!("CARGO_PKG_VERSION"), "{behaviour}");
    assert!(told["apartSince"].is_null(), "{behaviour}: {told}");
    assert_eq!(written(&change.data.join("anarchy.db"))?, [WRITTEN]);
    Ok(())
}

#[tokio::test]
async fn one_that_does_not_get_up_is_gone_back_from() -> Result<()> {
    goes_back_from("ends").await
}

#[tokio::test]
async fn one_that_falls_twice_is_gone_back_from() -> Result<()> {
    goes_back_from("falls").await
}

#[tokio::test]
async fn one_whose_database_does_not_answer_is_gone_back_from() -> Result<()> {
    goes_back_from("sick").await
}

#[tokio::test]
async fn one_that_answers_nothing_is_gone_back_from() -> Result<()> {
    goes_back_from("hangs").await
}

#[tokio::test]
async fn what_the_program_of_before_cannot_read_is_kept_aside() -> Result<()> {
    let change = Change::new("falls")?;
    let database = change.data.join("anarchy.db");
    // As a version with a later step of the database leaves it.
    Connection::open(&database)?.pragma_update(None, "user_version", 999)?;

    change.watched().await?;
    let told = change.gone_back().await?;

    assert_eq!(told["apartSince"], 1_000);
    ensure!(written(&database).is_err(), "not the one of before");
    let aside = fs::read_dir(&change.data)?
        .flatten()
        .find(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let companion = name.ends_with("-wal") || name.ends_with("-shm");
            name.contains(".before-restore-") && !companion && entry.path().is_file()
        })
        .context("the newer database was not kept")?;
    assert_eq!(written(&aside.path())?, [WRITTEN]);
    Ok(())
}

/// The server holds its lock a moment before it tells where it answers, longer on a slow machine.
/// Looked at then, a version that is well was gone back from.
#[tokio::test]
async fn one_that_has_not_told_where_it_answers_is_not_looked_at_yet() -> Result<()> {
    let change = Change::new("well")?;
    let held = fs::File::create(change.data.join("update/running"))?;
    held.lock()?;

    // Long enough for several looks.
    let looked = async {
        sleep(PACE.look_every * 8).await;
        let went_back = change.data.join("update/went-back.json").exists();
        drop(held);
        went_back
    };
    let (watched, went_back) = tokio::join!(change.watched(), looked);

    watched?;
    ensure!(
        !went_back,
        "gone back from a server that was still getting up"
    );
    Ok(())
}

#[tokio::test]
async fn one_that_is_well_stays_and_is_watched_no_more() -> Result<()> {
    let change = Change::new("well")?;

    change.watched().await?;
    signals::ask_to_stop(&change.data).await?;

    ensure!(change.data.join("new-up").exists());
    ensure!(!change.data.join("update/watch.json").exists());
    ensure!(!change.data.join("update/went-back.json").exists());
    Ok(())
}
