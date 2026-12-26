//! Flows of work: agents one after the other.

use anarchy_store::{Answer, Choices, FlowId, FlowRun, FlowStep, OnFail, PathStep, RunState};
use anyhow::Context;

use super::*;

pub(super) fn step(agent: &AgentId, task: &str) -> FlowStep {
    FlowStep {
        agent_id: agent.clone(),
        task: task.to_owned(),
        wait: false,
    }
}

pub(super) fn waiting_step(agent: &AgentId, task: &str) -> FlowStep {
    FlowStep {
        wait: true,
        ..step(agent, task)
    }
}

/// Saves a flow of these steps and runs it in a conversation of its own.
pub(super) async fn run(team: &Team, steps: Vec<impl Into<PathStep>>) -> Result<ConversationId> {
    let flow = FlowId::random();
    save(team, &flow, steps, OnFail::default()).await?;
    let id = ConversationId::random();
    team.core
        .run_flow(flow, id.clone(), request("Corrija o Pix"))
        .await?;
    Ok(id)
}

pub(super) async fn save(
    team: &Team,
    flow: &FlowId,
    steps: Vec<impl Into<PathStep>>,
    on_fail: OnFail,
) -> Result<()> {
    let (project, by) = (team.project_id.clone(), PersonId::owner());
    team.core
        .save_flow(project, flow.clone(), "Publicar", steps, on_fail, by)
        .await?;
    Ok(())
}

pub(super) async fn kept_run(team: &Team) -> Result<FlowRun> {
    let mut runs = team
        .core
        .flow_runs(team.project_id.clone(), Some(PersonId::owner()))
        .await?;
    runs.pop().context("no run")
}

async fn state_of_run(team: &Team) -> Result<(RunState, u32)> {
    let run = kept_run(team).await?;
    Ok((run.state, run.step))
}

/// A run that got to its end is shown no more.
async fn assert_over(team: &Team) -> Result<()> {
    let runs = team
        .core
        .flow_runs(team.project_id.clone(), Some(PersonId::owner()))
        .await?;
    assert_eq!(runs, []);
    Ok(())
}

/// Who wrote each message after the request.
async fn authors(team: &Team, id: &ConversationId) -> Result<Vec<Option<AgentId>>> {
    let messages = messages(team, id).await?;
    Ok(messages
        .into_iter()
        .skip(1)
        .map(|message| message.agent_id)
        .collect())
}

/// A team of two at work on a flow, with what is told since before it began.
struct Running {
    team: Team,
    nina: AgentId,
    ivo: AgentId,
    events: Receiver<Event>,
    id: ConversationId,
}

async fn running(steps: impl FnOnce(&AgentId, &AgentId) -> Vec<FlowStep>) -> Result<Running> {
    let (team, nina, ivo) = team_of_two(4).await?;
    let events = team.core.watch();
    let id = run(&team, steps(&nina, &ivo)).await?;
    Ok(Running {
        team,
        nina,
        ivo,
        events,
        id,
    })
}

/// A flow whose second step waits for the person, once it asks to go on.
async fn waiting_to_go_on() -> Result<(Team, AgentId, AgentId, ConversationId, Approval)> {
    let Running {
        team,
        nina,
        ivo,
        mut events,
        id,
    } = running(|nina, ivo| vec![step(nina, "echo um"), waiting_step(ivo, "recite")]).await?;
    let asked = asked_of_person(&mut events).await?;
    Ok((team, nina, ivo, id, asked))
}

/// Lets the step go on and waits for it to end.
async fn go_on(team: &Team, id: &ConversationId, ivo: &AgentId, asked: Approval) -> Result<()> {
    let mut events = team.core.watch();
    team.core.answer(asked.id, Answer::Once).await?;
    until_done(&mut events, id, ivo).await
}

#[tokio::test]
async fn each_step_receives_the_request_and_what_was_delivered() -> Result<()> {
    let Running {
        team,
        nina,
        ivo,
        mut events,
        id,
    } = running(|nina, ivo| vec![step(nina, "echo um"), step(ivo, "recite")]).await?;

    until_done(&mut events, &id, &ivo).await?;

    let told = last_text(&team, &id).await?;
    for part in [
        "Corrija o Pix",
        "Nina, a teammate, delivered this",
        "\num\n",
    ] {
        assert!(told.contains(part), "{part}: {told}");
    }
    assert_eq!(authors(&team, &id).await?, [Some(nina), Some(ivo)]);
    assert_over(&team).await?;
    Ok(())
}

#[tokio::test]
async fn a_step_that_fails_stops_the_flow() -> Result<()> {
    let Running {
        team,
        nina,
        ivo,
        mut events,
        id,
    } = running(|nina, ivo| {
        vec![
            step(nina, "echo um"),
            step(ivo, "crash"),
            step(nina, "echo três"),
        ]
    })
    .await?;

    let failed = |state: &ActivityState| matches!(state, ActivityState::Failed(_));
    until_state(&mut events, &id, &ivo, failed).await?;

    assert_eq!(state_of_run(&team).await?, (RunState::Failed, 1));
    assert_eq!(authors(&team, &id).await?, [Some(nina)]);
    Ok(())
}

#[tokio::test]
async fn a_step_goes_on_with_what_the_person_adds() -> Result<()> {
    let (team, _, ivo, id, asked) = waiting_to_go_on().await?;
    assert_eq!(state_of_run(&team).await?, (RunState::Running, 1));

    team.core
        .add_to_step(asked.id.clone(), "sem pressa")
        .await?;
    go_on(&team, &id, &ivo, asked).await?;

    let told = last_text(&team, &id).await?;
    assert!(told.contains("The person added:\nsem pressa"), "{told}");
    assert_over(&team).await?;
    Ok(())
}

#[tokio::test]
async fn a_refused_step_stops_the_flow() -> Result<()> {
    let (team, _, _, _, asked) = waiting_to_go_on().await?;

    team.core.answer(asked.id, Answer::Refuse).await?;

    assert_eq!(state_of_run(&team).await?, (RunState::Stopped, 1));
    Ok(())
}

#[tokio::test]
async fn stopping_the_flow_stops_whoever_is_on_its_step() -> Result<()> {
    let Running {
        team,
        nina,
        ivo: _,
        mut events,
        id,
    } = running(|nina, ivo| vec![step(nina, "slow"), step(ivo, "echo nunca")]).await?;
    until_text(&mut events, &id).await?;

    team.core.stop_flow(kept_run(&team).await?.id).await?;
    until_stopped(&mut events, &id, &nina).await?;

    assert_eq!(state_of_run(&team).await?, (RunState::Stopped, 0));
    assert_eq!(authors(&team, &id).await?, [Some(nina)]);
    Ok(())
}

#[tokio::test]
async fn a_flow_goes_on_after_a_restart_without_repeating_a_step() -> Result<()> {
    let (team, nina, ivo, id, asked) = waiting_to_go_on().await?;

    let team = team.restart().await?;
    go_on(&team, &id, &ivo, asked).await?;

    let told = authors(&team, &id).await?;
    assert_eq!(
        told.iter()
            .filter(|one| one.as_ref() == Some(&nina))
            .count(),
        1
    );
    assert_eq!(told.last(), Some(&Some(ivo)));
    assert_over(&team).await?;
    Ok(())
}

#[tokio::test]
async fn removing_the_agent_of_a_step_ends_the_flow() -> Result<()> {
    let (team, _, ivo, _, _) = waiting_to_go_on().await?;

    team.core.remove_agent(ivo, PersonId::owner()).await?;

    assert_eq!(state_of_run(&team).await?, (RunState::Failed, 1));
    Ok(())
}

#[tokio::test]
async fn a_limit_leaves_the_step_waiting_as_any_turn() -> Result<()> {
    let (team, nina, ivo) = team_of_two(4).await?;
    let choices = Choices {
        auto_switch: false,
        auto_wait: true,
    };
    team.core.set_choices(choices).await?;
    let mut events = team.core.watch();
    let steps = vec![step(&nina, "quota 3600 true"), step(&ivo, "echo nunca")];
    let id = run(&team, steps).await?;

    let limited = |state: &ActivityState| matches!(state, ActivityState::Paused { .. });
    until_state(&mut events, &id, &nina, limited).await?;

    assert_eq!(state_of_run(&team).await?, (RunState::Running, 0));
    Ok(())
}
