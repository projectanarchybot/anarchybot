//! Deleting a whole conversation.

use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use anarchy_core::{CoreError, Event};
use anarchy_store::{ConversationId, PersonId, StoreError};
use anyhow::{Context, Result, bail, ensure};
use engine_lab::{Team, events_until};

use super::*;

async fn assert_removed(team: &Team, id: &ConversationId) {
    let opened = team.core.open(id.clone(), 50).await;
    assert!(matches!(opened, Err(CoreError::Store(StoreError::Removed))));
}

/// A file attached to a conversation, and where its bytes are.
pub(super) async fn attach(team: &Team, id: &ConversationId) -> Result<PathBuf> {
    let mut upload = team
        .core
        .upload(id.clone(), "nota.txt", PersonId::owner())
        .await?;
    upload.write(b"nota").await?;
    let attachment = team.core.attach(upload).await?;
    Ok(team
        .core
        .attachment(&PersonId::owner(), attachment.id)
        .await?
        .1)
}

async fn until_gone(path: &Path) -> Result<()> {
    for _ in 0..500 {
        if !path.exists() {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    bail!("{} is still there", path.display())
}

#[tokio::test]
async fn deleting_stops_who_works_there_and_takes_the_files() -> Result<()> {
    for engine in ENGINES {
        // Room for one turn: the next one only starts if the stopped one gave its place back.
        let (team, nina) = team_of_one(engine, 1).await?;
        let (mut events, id) = busy(&team, &nina).await?;
        let file = attach(&team, &id).await?;
        team.send(&id, "echo nunca").await?;

        team.core.remove_conversation(id.clone()).await?;

        events_until(
            &mut events,
            |event| matches!(event, Event::Removed { conversation_id } if *conversation_id == id),
        )
        .await?;
        assert_removed(&team, &id).await;
        assert!(!file.exists());
        team.core.remove_conversation(id.clone()).await?;
        assert!(matches!(
            team.send(&id, "tarde").await,
            Err(error) if matches!(
                error.downcast_ref(),
                Some(CoreError::Store(StoreError::Removed))
            )
        ));
        let other = converse_and_wait(&team, &nina, "echo ok").await?;
        assert_eq!(last_text(&team, &other).await?, "ok");
    }
    Ok(())
}

/// The processes the fake tool recorded.
fn started(record: &Path) -> Result<Vec<u32>> {
    let ids = fs::read_to_string(record)?;
    ids.lines()
        .map(|line| line.parse().context("not a process"))
        .collect()
}

#[tokio::test]
async fn deleting_ends_the_process_kept_warm() -> Result<()> {
    let (team, record, _, _, id) = recording_starts().await?;
    // Nina's waits after its turn, and Ivo's is started ahead.
    team.core
        .warm(id.clone(), "@Ivo ", PersonId::owner())
        .await?;
    let mut ids = Vec::new();
    for _ in 0..500 {
        ids = started(&record)?;
        if ids.len() == 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    ensure!(ids.len() == 2, "{ids:?}");

    team.core.remove_conversation(id).await?;

    for process in ids {
        until_gone(&Path::new("/proc").join(process.to_string())).await?;
    }
    Ok(())
}
