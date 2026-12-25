//! What waits behind a bot, what is kept for later, the cards under an answer and who answers an
//! idea that waits.

use anarchy_core::{Event, now};
use anarchy_store::{Card, Profile, QueueChange};

use super::*;

/// The next thing of one kind that is told.
async fn told<T>(
    events: &mut Receiver<Event>,
    mut wanted: impl FnMut(&Event) -> Option<T>,
) -> Result<T> {
    let mut found = None;
    events_until(events, |event| {
        found = wanted(event);
        found.is_some()
    })
    .await?;
    found.context("nothing told")
}

#[tokio::test]
async fn what_is_taken_out_of_the_line_is_never_answered() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let mut events = team.core.watch();
    let id = team.converse(&[&nina], "nap 800").await?;
    until_answering(&mut events, &nina).await?;
    team.send(&id, "echo depois").await?;
    let waiting = open(&team, &id).await?.waiting;
    assert_eq!(waiting.len(), 1);

    let change = QueueChange::Drop {
        id: waiting[0].clone(),
    };
    team.core
        .change_queue(id.clone(), PersonId::owner(), change)
        .await?;

    told(&mut events, |event| match event {
        Event::Gone { message_id, .. } => (*message_id == waiting[0]).then_some(()),
        _ => None,
    })
    .await?;
    until_done(&mut events, &id, &nina).await?;
    let told: Vec<String> = messages(&team, &id)
        .await?
        .into_iter()
        .map(|message| message.text)
        .collect();
    assert_eq!(told, ["nap 800", "rested"]);
    Ok(())
}

#[tokio::test]
async fn a_message_kept_for_later_is_sent_by_the_clock() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let id = converse_and_wait(&team, &nina, "echo oi").await?;
    let mut events = team.core.watch();

    team.core
        .schedule(id.clone(), request("echo mais tarde"), now() + 200)
        .await?;

    until_done(&mut events, &id, &nina).await?;
    assert_eq!(last_text(&team, &id).await?, "mais tarde");
    Ok(())
}

#[tokio::test]
async fn one_no_bot_can_answer_stays_as_not_sent() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let id = converse_and_wait(&team, &nina, "echo oi").await?;
    team.core.remove_agent(nina).await?;
    let mut events = team.core.watch();

    team.core
        .schedule(id, request("echo ninguém"), now() + 100)
        .await?;

    let failed = told(&mut events, |event| match event {
        Event::Scheduled { scheduled, .. } => scheduled
            .iter()
            .find(|one| one.failed)
            .map(|one| one.text.clone()),
        _ => None,
    })
    .await?;
    assert_eq!(failed, "echo ninguém");
    Ok(())
}

#[tokio::test]
async fn a_bot_puts_a_card_under_its_answer_and_the_next_words_answer_its_idea() -> Result<()> {
    let (team, nina, ivo) = team_of_two(4).await?;
    let mut lawyer = Profile::new("Ivo", Engine::Claude, "fake");
    lawyer.role = "Contratos".to_owned();
    team.core.update_agent(ivo.clone(), lawyer).await?;
    let asking = r#"tool answer_card {"proposal":true}"#;
    let mut events = team.core.watch();
    // Who comes first answers what names nobody: the fake does only what begins a message.
    let id = team.converse(&[&nina, &ivo], asking).await?;
    until_done(&mut events, &id, &nina).await?;
    let answer = messages(&team, &id).await?.pop().context("no answer")?;
    assert_eq!(
        answer.card.as_deref(),
        Some(&Card {
            proposal: true,
            ..Card::default()
        })
    );

    // It speaks of what Ivo does, and still answers Nina's idea.
    send_and_wait(&team, &id, &nina, "echo os contratos, pode").await?;

    assert_eq!(last_text(&team, &id).await?, "os contratos, pode");
    Ok(())
}
