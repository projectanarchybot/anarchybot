//! A server with more asked of it than it has places for: who goes first, and what is never left
//! stuck.

use std::{fs, time::Duration};

use anarchy_core::Secret;
use anarchy_store::{AccountId, RoutinePlan, TurnState, When};
use anyhow::Context;
use rusqlite::Connection;

use super::{
    flows,
    known::keeping,
    routines::{kept, plan, save},
    waits::until_routine,
    *,
};

/// A team with one place, taken by a bot that talks until stopped.
async fn full() -> Result<(Team, AgentId, ConversationId, Receiver<Event>)> {
    let (team, nina) = team_of_one(Engine::Claude, 1).await?;
    let (events, taken) = busy(&team, &nina).await?;
    Ok((team, nina, taken, events))
}

/// Frees the place and tells in which order these conversations got it.
async fn freed(
    team: &Team,
    agent: &AgentId,
    taken: ConversationId,
    wanted: &[ConversationId],
) -> Result<Vec<ConversationId>> {
    let mut events = team.core.watch();
    team.core.stop(taken, agent.clone()).await?;
    let mut order = Vec::new();
    events_until(&mut events, |event| {
        if let Event::Message {
            conversation_id,
            message,
        } = event
            && message.agent_id.is_some()
            && wanted.contains(conversation_id)
            && !order.contains(conversation_id)
        {
            order.push(conversation_id.clone());
        }
        order.len() == wanted.len()
    })
    .await?;
    Ok(order)
}

/// Saves a routine that runs when told, runs it, and returns where it wrote.
async fn fired(team: &Team, routine: &RoutinePlan) -> Result<ConversationId> {
    save(team, routine).await?;
    team.core
        .run_routine(routine.id.clone(), PersonId::owner())
        .await?;
    kept(team).await?.conversation_id.context("no conversation")
}

fn write(team: &Team, sql: &str, value: &str) -> Result<()> {
    let database = Connection::open(team.database())?;
    database.busy_timeout(Duration::from_secs(5))?;
    database.execute(sql, [value])?;
    Ok(())
}

#[tokio::test]
async fn what_the_person_waits_for_goes_before_what_runs_by_itself() -> Result<()> {
    let (team, nina, taken, _events) = full().await?;
    let routine = fired(&team, &plan(&nina, "echo rotina", When::Call)).await?;
    let flow = flows::run(&team, vec![flows::step(&nina, "echo fluxo")]).await?;
    let talk = team.converse(&[&nina], "echo conversa").await?;
    let call = team.converse(&[&nina], "echo chamada").await?;
    let sql = "INSERT INTO calls (id, conversation_id, agent_id, started_at)
        VALUES ('chamada', ?1, '', 1)";
    write(&team, sql, &call.to_string())?;

    let expected = [call, talk, flow, routine];
    let order = freed(&team, &nina, taken, &expected).await?;

    assert_eq!(order, expected);
    Ok(())
}

#[tokio::test]
async fn what_waited_long_goes_up() -> Result<()> {
    let (team, nina, taken, _events) = full().await?;
    let routine = fired(&team, &plan(&nina, "echo rotina", When::Call)).await?;
    // It has been in line for 25 minutes, which is two classes up.
    let sql = "UPDATE turns SET queued_at = queued_at - ?1 WHERE state = 'queued'";
    write(&team, sql, "1500000")?;
    let talk = team.converse(&[&nina], "echo conversa").await?;

    let expected = [routine, talk];
    let order = freed(&team, &nina, taken, &expected).await?;

    assert_eq!(order, expected);
    Ok(())
}

#[tokio::test]
async fn one_who_asks_twenty_times_does_not_hold_one_who_asks_once() -> Result<()> {
    let (team, nina, taken, _events) = full().await?;
    let bia = joined(&team, "Bia").await?;
    let mut wanted = Vec::new();
    for _ in 0..20 {
        wanted.push(begun_by(&team, &nina, &bia, "echo b").await?.1);
    }
    let owner = team.converse(&[&nina], "echo dono").await?;
    wanted.push(owner.clone());

    let order = freed(&team, &nina, taken, &wanted).await?;

    assert_eq!(order.iter().position(|one| *one == owner), Some(1));
    Ok(())
}

#[tokio::test]
async fn a_routine_waits_for_the_limit_by_itself_across_a_restart() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let mut events = team.core.watch();
    let id = fired(&team, &plan(&nina, "quota 2 echo x >> marks", When::Call)).await?;
    let waits = |state: &ActivityState| matches!(state, ActivityState::Paused { .. });
    until_state(&mut events, &id, &nina, waits).await?;

    let team = team.restart().await?;
    let mut events = team.core.watch();
    let done = |routine: &anarchy_store::Routine| {
        routine.runs.first().map(|run| run.status) == Some(TurnState::Done)
    };
    until_routine(&team, &mut events, done).await?;

    assert_eq!(fs::read_to_string(team.folder().join("marks"))?, "x\n");
    Ok(())
}

#[tokio::test]
async fn what_stopped_signed_out_goes_on_when_the_account_signs_in() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let mut events = team.core.watch();
    let id = team.converse(&[&nina], "locked key").await?;
    let out = |state: &ActivityState| matches!(state, ActivityState::Failed(failure) if failure.kind == FailureKind::SignedOut);
    until_state(&mut events, &id, &nina, out).await?;

    fs::write(team.folder().join("key"), "")?;
    let key = Some(Secret::new("sk-test-account-1".to_owned()));
    let first = AccountId::first(Engine::Claude);
    team.core
        .put_account(first, Engine::Claude, "Claude", key)
        .await?;

    until_done(&mut events, &id, &nina).await?;
    Ok(())
}

/// `times` reads of the same file, with `between` done after each.
fn reads(times: usize, between: &str) -> String {
    let one = format!("use read log{between}");
    format!("all {}", vec![one; times].join(" && "))
}

#[tokio::test]
async fn going_round_ends_the_turn_saying_what_was_repeated() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    fs::write(team.folder().join("log"), "one\n")?;
    let mut events = team.core.watch();

    let id = team.converse(&[&nina], &reads(8, "")).await?;

    let round = |state: &ActivityState| {
        matches!(state, ActivityState::Failed(failure)
            if failure.kind == FailureKind::Repeating && failure.message.contains("log"))
    };
    until_state(&mut events, &id, &nina, round).await?;
    Ok(())
}

#[tokio::test]
async fn a_file_that_grows_and_a_timer_are_not_going_round() -> Result<()> {
    let (team, nina) = keeping().await?;
    fs::write(team.folder().join("log"), "one\n")?;

    converse_and_wait(&team, &nina, &reads(8, " && sh echo more >> log")).await?;
    let timer = format!("use {}", ["bash sleep 0"; 8].join(" ; "));
    converse_and_wait(&team, &nina, &timer).await?;
    Ok(())
}

#[tokio::test]
async fn a_tool_that_takes_long_is_not_going_round() -> Result<()> {
    let team = Team::start_with(fake(), 4, |settings| {
        settings.patience.long_use = Duration::ZERO;
    })
    .await?;
    let nina = team.agent("Nina", Engine::Claude).await?;
    fs::write(team.folder().join("log"), "one\n")?;

    converse_and_wait(&team, &nina, &reads(8, "")).await?;
    Ok(())
}

#[tokio::test]
async fn a_run_past_its_time_is_ended_and_the_next_one_begins() -> Result<()> {
    let team = Team::start_with(fake(), 4, |settings| {
        settings.patience.run_minute = Duration::from_millis(100);
    })
    .await?;
    let nina = team.agent("Nina", Engine::Claude).await?;
    let mut routine = plan(&nina, "slow", When::Call);
    routine.rules.max_minutes = Some(3);
    let over = |state: &ActivityState| {
        matches!(state, ActivityState::Failed(failure)
            if failure.kind == FailureKind::Overtime && failure.message == "3")
    };
    let mut events = team.core.watch();
    let id = fired(&team, &routine).await?;
    until_state(&mut events, &id, &nina, over).await?;

    // It is told what came before, which the fake tool says back and ends.
    let mut events = team.core.watch();
    team.core
        .run_routine(routine.id.clone(), PersonId::owner())
        .await?;
    let done = |state: &ActivityState| matches!(state, ActivityState::Done { .. });
    until_state(&mut events, &id, &nina, done).await?;

    assert_eq!(kept(&team).await?.runs.len(), 2);
    Ok(())
}
