//! Deleting a whole conversation.

use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use anarchy_core::{CoreError, Event};
use anarchy_store::{ConversationId, Pace, PersonId, StoreError};
use anyhow::{Context, Result, ensure};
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
        .attachment(&PersonId::owner(), attachment.id, false)
        .await?
        .1)
}

#[tokio::test]
async fn deleting_stops_who_works_there_and_takes_the_files() -> Result<()> {
    for engine in ENGINES {
        // Room for one turn: the next one only starts if the stopped one gave its place back.
        let (team, nina) = team_of_one(engine, 1).await?;
        let (mut events, id) = busy(&team, &nina).await?;
        let file = attach(&team, &id).await?;
        team.send(&id, "echo nunca").await?;

        team.core
            .remove_conversation(id.clone(), PersonId::owner())
            .await?;

        events_until(
            &mut events,
            |event| matches!(event, Event::Removed { conversation_id } if *conversation_id == id),
        )
        .await?;
        assert_removed(&team, &id).await;
        assert!(!file.exists());
        team.core
            .remove_conversation(id.clone(), PersonId::owner())
            .await?;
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

#[tokio::test]
async fn the_files_of_a_deleted_conversation_wait_in_the_bin_and_come_back() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 1).await?;
    let id = converse_and_wait(&team, &nina, "echo ok").await?;
    let file = attach(&team, &id).await?;
    let owner = PersonId::owner();

    team.core
        .remove_conversation(id.clone(), owner.clone())
        .await?;
    assert!(!file.exists());

    let undone = id.to_string().parse()?;
    team.core.restore_from_bin(owner.clone(), undone).await?;
    assert_eq!(fs::read(&file)?, b"nota");

    team.core.remove_conversation(id, owner.clone()).await?;
    team.core.erase_bin(owner.clone(), None).await?;
    assert!(team.core.bin(owner).await?.is_empty());
    let kept = file.parent().context("no folder")?;
    let binned = kept.parent().context("no files")?.join(".bin");
    let left = fs::read_dir(binned).map_or(0, Iterator::count);
    assert_eq!(left, 0, "a file of what was erased stayed");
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

    team.core.remove_conversation(id, PersonId::owner()).await?;

    let mut processes = Vec::new();
    for id in ids {
        processes.push(id.to_string().parse()?);
    }
    engine_lab::until_stopped(&processes).await?;
    Ok(())
}

#[tokio::test]
async fn who_leaves_the_line_gives_nothing_back_and_a_larger_pace_lets_the_next_one_in()
-> Result<()> {
    let OneAtATime {
        team,
        nina,
        mut events,
        first,
        second,
    } = one_at_a_time("slow").await?;
    let third = team.converse(&[&nina], "slow").await?;

    // Stopping one that waits needs no place.
    stop(&team, &mut events, &second, &nina).await?;
    let pace = team.core.pace().await?;
    let mut events = team.core.watch();
    team.core
        .set_pace(Pace {
            at_once: Some(3),
            ..pace
        })
        .await?;
    until_text(&mut events, &third).await?;

    stop(&team, &mut events, &first, &nina).await?;
    stop(&team, &mut events, &third, &nina).await?;
    let none = Pace {
        at_once: Some(0),
        ..pace
    };
    assert!(team.core.set_pace(none).await.is_err());
    Ok(())
}

#[tokio::test]
async fn a_hidden_word_never_shows_in_what_a_bot_says() -> Result<()> {
    let team = Team::start(fake(), 4).await?;
    let nina = team.agent("Nina", Engine::Claude).await?;
    let person = PersonId::owner();
    team.core
        .set_hidden_word(person.clone(), "Abacaxi", true)
        .await?;
    let mut events = team.core.watch();

    let conversation = team
        .converse(&[&nina], "echo A senha é abacaxi mesmo.")
        .await?;

    let mut told = String::new();
    let answered = |event: &Event| {
        match event {
            Event::Message { message, .. } if message.agent_id.is_some() => {
                told.push_str(&message.text);
            }
            Event::Text { text, .. } => told.push_str(text),
            _ => {}
        }
        matches!(event, Event::Closed { .. })
    };
    events_until(&mut events, answered).await?;
    assert_eq!(told, "A senha é •••• mesmo.");
    assert_eq!(last_text(&team, &conversation).await?, told);
    // What the person wrote stays theirs.
    let written = messages(&team, &conversation).await?;
    assert!(written.iter().any(|one| one.text.contains("abacaxi")));

    team.core.set_hidden_word(person, "abacaxi", false).await?;
    let shown = last_text(&team, &conversation).await?;
    assert_eq!(shown, "A senha é abacaxi mesmo.");
    Ok(())
}
