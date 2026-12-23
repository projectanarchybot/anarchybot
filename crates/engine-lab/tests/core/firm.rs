//! A service that is down, an engine that goes silent, and what is not taken for silence.

use std::time::Duration;

use anarchy_core::Settings;
use anarchy_store::Answer;

use super::*;

/// A team with one agent and these times instead of those of the product.
async fn hurried(adjust: impl FnOnce(&mut Settings)) -> Result<(Team, AgentId)> {
    let team = Team::start_with(fake(), 4, adjust).await?;
    let nina = team.agent("Nina", Engine::Claude).await?;
    Ok((team, nina))
}

/// Long enough for the fake tool to start on a busy machine.
const SHORT: Duration = Duration::from_secs(2);

fn down(state: &ActivityState) -> bool {
    matches!(state, ActivityState::Paused { down: true, .. })
}

fn failed_as(state: &ActivityState, wanted: FailureKind) -> bool {
    matches!(state, ActivityState::Failed(failure) if failure.kind == wanted)
}

#[tokio::test]
async fn a_service_that_is_down_is_tried_again_until_it_answers() -> Result<()> {
    let (team, nina) =
        hurried(|settings| settings.retries.first = Duration::from_millis(50)).await?;
    let mut events = team.core.watch();

    let id = team.converse(&[&nina], "flaky 2").await?;

    until_state(&mut events, &id, &nina, down).await?;
    until_done(&mut events, &id, &nina).await?;
    assert_eq!(last_text(&team, &id).await?, "back");
    assert_eq!(messages(&team, &id).await?.len(), 2);
    Ok(())
}

#[tokio::test]
async fn a_service_down_for_too_long_is_told() -> Result<()> {
    let (team, nina) = hurried(|settings| {
        settings.retries.first = Duration::from_millis(50);
        settings.retries.give_up_after = Duration::from_millis(300);
    })
    .await?;
    let mut events = team.core.watch();

    let id = team.converse(&[&nina], "down other").await?;

    let failed = |state: &ActivityState| failed_as(state, FailureKind::Overloaded);
    until_state(&mut events, &id, &nina, failed).await?;
    Ok(())
}

#[tokio::test]
async fn the_wait_for_a_service_can_be_stopped() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let mut events = team.core.watch();
    let id = team.converse(&[&nina], "down other").await?;
    until_state(&mut events, &id, &nina, down).await?;

    stop(&team, &mut events, &id, &nina).await?;
    Ok(())
}

#[tokio::test]
async fn an_engine_that_goes_silent_is_ended_and_told_what_stopped() -> Result<()> {
    let (team, nina) = hurried(|settings| settings.patience.model = SHORT).await?;

    let id = converse_and_wait(&team, &nina, "hush").await?;

    let answer = last_text(&team, &id).await?;
    assert!(answer.contains("saying nothing"), "{answer}");
    Ok(())
}

#[tokio::test]
async fn an_engine_silent_twice_is_told_to_the_person() -> Result<()> {
    let (team, nina) = hurried(|settings| settings.patience.model = SHORT).await?;
    let mut events = team.core.watch();

    let id = team.converse(&[&nina], "wait").await?;

    let failed = |state: &ActivityState| failed_as(state, FailureKind::Silent);
    until_state(&mut events, &id, &nina, failed).await?;
    Ok(())
}

#[tokio::test]
async fn waiting_for_the_person_is_not_silence() -> Result<()> {
    let (team, nina) = hurried(|settings| settings.patience.model = SHORT).await?;
    let mut events = team.core.watch();
    let id = team.converse(&[&nina], "use bash make").await?;
    let request = asked_of_person(&mut events).await?;

    tokio::time::sleep(SHORT * 2).await;
    team.core.answer(request.id, Answer::Once).await?;

    until_done(&mut events, &id, &nina).await?;
    assert_eq!(last_text(&team, &id).await?, "yes ");
    Ok(())
}
