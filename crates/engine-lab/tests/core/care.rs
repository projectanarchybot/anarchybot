//! Pausing, hiding, retiring, and what is said about it.

use anarchy_core::Change;
use anarchy_store::{Autonomy, PersonId, RunState, When};
use anyhow::Context;
use jiff::Timestamp;
use serde_json::json;

use super::{
    assistant::started,
    flows::{kept_run, run, step, waiting_step},
    items::tool,
    routines::{kept, plan, save},
    *,
};

const HOUR: i64 = 60 * 60 * 1000;

fn in_an_hour() -> i64 {
    Timestamp::now().as_millisecond() + HOUR
}

async fn pause(team: &Team, agent: &AgentId) -> Result<()> {
    Ok(team
        .core
        .pause(vec![agent.clone()], Some(in_an_hour()))
        .await?)
}

async fn go_on(team: &Team, agent: &AgentId) -> Result<()> {
    Ok(team.core.pause(vec![agent.clone()], None).await?)
}

fn is_held(state: &ActivityState) -> bool {
    matches!(state, ActivityState::Held { .. })
}

#[tokio::test]
async fn a_pause_stops_what_runs_and_it_goes_on_after() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let (mut events, id) = busy(&team, &nina).await?;

    pause(&team, &nina).await?;
    until_state(&mut events, &id, &nina, is_held).await?;

    go_on(&team, &nina).await?;
    let working = |state: &ActivityState| matches!(state, ActivityState::Working { .. });
    until_state(&mut events, &id, &nina, working).await?;
    stop(&team, &mut events, &id, &nina).await
}

#[tokio::test]
async fn a_pause_neither_answers_nor_loses_a_request() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let mut events = team.core.watch();
    team.converse(&[&nina], "use bash make").await?;
    let asked = asked_of_person(&mut events).await?;

    pause(&team, &nina).await?;

    let requests = team.core.requests(Some(PersonId::owner())).await?;
    assert_eq!(requests.len(), 1, "{requests:?}");
    assert_eq!(requests[0].approval.id, asked.id);
    assert_eq!(requests[0].approval.answer, None);
    Ok(())
}

#[tokio::test]
async fn what_is_asked_during_a_pause_waits_even_after_a_restart() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    pause(&team, &nina).await?;
    let id = team.converse(&[&nina], "echo depois").await?;

    let team = team.restart().await?;
    assert_eq!(messages(&team, &id).await?.len(), 1);
    let mut events = team.core.watch();
    go_on(&team, &nina).await?;

    until_done(&mut events, &id, &nina).await?;
    assert_eq!(messages(&team, &id).await?.len(), 2);
    Ok(())
}

#[tokio::test]
async fn ten_things_that_waited_are_all_done_after() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 1).await?;
    pause(&team, &nina).await.context("pausing")?;
    let mut waiting = Vec::new();
    for number in 0..10 {
        let asked = team.converse(&[&nina], "echo sim").await;
        waiting.push(asked.with_context(|| format!("asking number {number}"))?);
    }

    let mut events = team.core.watch();
    go_on(&team, &nina).await.context("going on")?;

    for id in &waiting {
        until_done(&mut events, id, &nina).await?;
    }
    Ok(())
}

#[tokio::test]
async fn the_main_bot_is_not_retired() -> Result<()> {
    let (team, new) = started().await?;

    let refused = team.core.retire(new.bot.agent_id, None).await;

    let why = refused.err().context("it was retired")?.to_string();
    assert!(why.contains("main assistant"), "{why}");
    Ok(())
}

#[tokio::test]
async fn retiring_passes_the_routines_on_or_turns_them_off() -> Result<()> {
    let (team, nina, ivo) = team_of_two(4).await?;
    save(&team, &plan(&nina, "echo oi", When::Call)).await?;

    team.core.retire(nina.clone(), Some(ivo.clone())).await?;
    let routine = kept(&team).await?;
    assert_eq!(
        (routine.plan.agent_id, routine.plan.on),
        (ivo.clone(), true)
    );

    team.core.retire(ivo, None).await?;
    assert!(!kept(&team).await?.plan.on);
    Ok(())
}

#[tokio::test]
async fn a_mission_whose_bot_retired_halfway_stops() -> Result<()> {
    let (team, nina, ivo) = team_of_two(4).await?;
    let mut events = team.core.watch();
    let steps = vec![step(&nina, "echo um"), waiting_step(&ivo, "echo dois")];
    let id = run(&team, steps).await?;
    until_done(&mut events, &id, &nina).await?;
    assert_eq!(kept_run(&team).await?.state, RunState::Running);

    team.core.retire(ivo, None).await?;

    let runs = team
        .core
        .flow_runs(team.project_id.clone(), Some(PersonId::owner()))
        .await?;
    assert!(
        runs.iter().all(|run| run.state != RunState::Running),
        "{runs:?}"
    );
    Ok(())
}

#[tokio::test]
async fn a_change_of_several_leaves_what_someone_else_changed() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let change = |from, to| Change::Autonomy {
        agent_id: nina.clone(),
        from,
        to,
    };
    let project = team.project_id.clone();
    let asked = team.core.change_bots(
        PersonId::owner(),
        project.clone(),
        vec![change(Autonomy::Ask, Autonomy::Read)],
    );
    assert!(asked.await?.is_empty());

    let late = team.core.change_bots(
        PersonId::owner(),
        project,
        vec![change(Autonomy::Ask, Autonomy::Read)],
    );

    assert_eq!(late.await?, [nina]);
    Ok(())
}

#[tokio::test]
async fn a_bot_with_nothing_to_add_writes_nothing() -> Result<()> {
    let (team, nina, ivo) = team_of_two(1).await?;
    let mut events = team.core.watch();
    let quiet = tool("stay_quiet", &json!({}));

    let id = team.converse(&[&nina, &ivo], "@Nina @Ivo echo oi").await?;
    until_done(&mut events, &id, &ivo).await?;
    let before = messages(&team, &id).await?.len();
    team.send(&id, &format!("@Ivo {quiet}")).await?;
    until_done(&mut events, &id, &ivo).await?;

    // The only one asked always answers: there is nobody else to have said it.
    assert_eq!(messages(&team, &id).await?.len(), before + 2);
    Ok(())
}
