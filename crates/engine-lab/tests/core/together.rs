//! Flows whose steps run at once, send back what is wrong, try again and are done for each item
//! of a list.

use std::collections::BTreeMap;

use anarchy_core::{ItemSource, ListPace};
use anarchy_store::{
    Answer, Batch, BatchId, BatchState, BotTableId, Column, ColumnKind, FlowId, FlowRun, FlowStep,
    OnFail, PathStep, PersonId, RowChange, RunState, SendBack, StepState, Way,
};
use anyhow::Context;
use serde_json::json;

use super::{
    care::pause,
    flows::{kept_run, run, save, step, waiting_step},
    items::tool,
    paths::{over, states},
    *,
};

/// The step, leading to these positions at once.
fn leading(step: FlowStep, to: &[u32]) -> PathStep {
    PathStep {
        ways: Some(to.iter().map(|&to| Way::new(to, "")).collect()),
        ..step.into()
    }
}

/// Nina, then two steps at once, then Nina with what both delivered.
fn party(nina: &AgentId, middle: [FlowStep; 2]) -> Vec<PathStep> {
    let [first, second] = middle;
    vec![
        leading(step(nina, "echo dia"), &[1, 2]),
        leading(first, &[3]),
        leading(second, &[3]),
        step(nina, "recite").into(),
    ]
}

/// Waits until the run shown is as wanted.
async fn until_run(
    team: &Team,
    events: &mut Receiver<Event>,
    wanted: impl Fn(&FlowRun) -> bool,
) -> Result<FlowRun> {
    loop {
        let mut runs = team
            .core
            .flow_runs(team.project_id.clone(), Some(PersonId::owner()))
            .await?;
        if let Some(run) = runs.pop()
            && wanted(&run)
        {
            return Ok(run);
        }
        events_until(events, |_| true).await?;
    }
}

/// A party of two bots that was started.
struct Party {
    team: Team,
    events: Receiver<Event>,
    nina: AgentId,
    ivo: AgentId,
    id: ConversationId,
}

/// Starts the party with what `middle` makes of the two bots as the steps at once.
async fn started_party(middle: impl FnOnce(&AgentId, &AgentId) -> [FlowStep; 2]) -> Result<Party> {
    let (team, nina, ivo) = team_of_two(4).await?;
    let events = team.core.watch();
    let id = run(&team, party(&nina, middle(&nina, &ivo))).await?;
    Ok(Party {
        team,
        events,
        nina,
        ivo,
        id,
    })
}

/// How many answers the bot wrote. A step that asks to begin leaves a message with no text, which
/// holds the card of the request.
async fn answers_of(team: &Team, id: &ConversationId, agent: &AgentId) -> Result<usize> {
    let messages = messages(team, id).await?;
    Ok(messages
        .iter()
        .filter(|one| one.agent_id.as_ref() == Some(agent) && !one.text.is_empty())
        .count())
}

/// Nina did the first step, one of those at once and the one after them; Ivo did the other.
async fn assert_each_step_once(
    team: &Team,
    id: &ConversationId,
    nina: &AgentId,
    ivo: &AgentId,
) -> Result<()> {
    assert_eq!(answers_of(team, id, nina).await?, 3);
    assert_eq!(answers_of(team, id, ivo).await?, 1);
    Ok(())
}

#[tokio::test]
async fn steps_at_once_both_end_before_the_one_they_lead_to_begins() -> Result<()> {
    let Party {
        team,
        mut events,
        nina,
        ivo,
        id,
    } = started_party(|nina, ivo| [step(nina, "echo salão"), step(ivo, "echo bolo")]).await?;

    over(&team, &mut events).await?;

    let told = last_text(&team, &id).await?;
    for delivered in ["\nsalão\n", "\nbolo\n", "Ivo"] {
        assert!(told.contains(delivered), "{delivered}: {told}");
    }
    assert_each_step_once(&team, &id, &nina, &ivo).await
}

#[tokio::test]
async fn one_of_those_at_once_that_fails_leaves_the_other_to_end() -> Result<()> {
    let Party {
        team, mut events, ..
    } = started_party(|nina, ivo| [step(nina, "echo salão"), step(ivo, "crash")]).await?;

    let failed = until_run(&team, &mut events, |run| run.state == RunState::Failed).await?;

    let stood: Vec<_> = failed.steps.iter().map(|step| step.state).collect();
    assert_eq!(
        stood[..3],
        [StepState::Done, StepState::Done, StepState::Failed]
    );
    assert_ne!(stood[3], StepState::Done);
    Ok(())
}

#[tokio::test]
async fn the_step_after_those_at_once_begins_once_also_after_a_restart() -> Result<()> {
    let Party {
        team,
        mut events,
        nina,
        ivo,
        id,
    } = started_party(|nina, ivo| {
        [
            waiting_step(nina, "echo salão"),
            waiting_step(ivo, "echo bolo"),
        ]
    })
    .await?;
    let asked = [
        asked_of_person(&mut events).await?,
        asked_of_person(&mut events).await?,
    ];

    let team = team.restart().await?;
    let mut events = team.core.watch();
    for one in asked {
        team.core.answer(one.id, Answer::Once).await?;
    }
    over(&team, &mut events).await?;

    assert_each_step_once(&team, &id, &nina, &ivo).await
}

#[tokio::test]
async fn two_steps_of_one_bot_at_once_wait_in_its_line_and_stop_together() -> Result<()> {
    let Party {
        team, mut events, ..
    } = started_party(|nina, _| [step(nina, "slow"), step(nina, "slow")]).await?;

    let lined = until_run(&team, &mut events, |run| {
        run.steps.iter().any(|step| step.state == StepState::Lined)
    })
    .await?;
    team.core.stop_flow(lined.id).await?;

    until_run(&team, &mut events, |run| run.state == RunState::Stopped).await?;
    Ok(())
}

#[tokio::test]
async fn a_step_sends_back_until_the_ceiling_and_then_the_person_is_asked() -> Result<()> {
    let (team, nina, ivo) = team_of_two(4).await?;
    let mut events = team.core.watch();
    let wrong = tool("flow_send_back", &json!({ "wrong": "ficou caro" }));
    let steps = vec![
        step(&nina, "echo um").into(),
        PathStep {
            back: Some(SendBack { to: 0, times: 1 }),
            ..step(&ivo, &wrong).into()
        },
    ];
    let id = run(&team, steps).await?;

    let asked = asked_of_person(&mut events).await?;
    let reason = asked.reason.clone().context("no reason")?;
    assert!(reason.contains("ficou caro"), "{reason}");
    assert_eq!(states(&team).await?, [StepState::Done, StepState::Waiting]);
    team.core.answer(asked.id, Answer::Once).await?;
    over(&team, &mut events).await?;

    assert_eq!(answers_of(&team, &id, &nina).await?, 2);
    Ok(())
}

/// Runs one step of this task, tried again twice by itself, until the run fails.
async fn failed_step(task: &str) -> Result<FlowRun> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let flow = FlowId::random();
    let on_fail = OnFail {
        retries: 2,
        hand: false,
    };
    save(&team, &flow, vec![step(&nina, task)], on_fail).await?;
    let mut events = team.core.watch();
    let id = ConversationId::random();
    team.core
        .run_flow(flow, id, request("Corrija o Pix"))
        .await?;
    until_run(&team, &mut events, |run| run.state == RunState::Failed).await
}

#[tokio::test]
async fn a_step_is_tried_again_by_itself_unless_it_changed_something() -> Result<()> {
    let tried = failed_step("crash").await?;
    assert!(tried.steps[0].tried);

    let changed = failed_step("all use write a.txt && crash").await?;
    assert!(!changed.steps[0].tried);
    Ok(())
}

/// Saves a flow of one step of this task and does it for each item of the source, three at once.
async fn started_list(
    team: &Team,
    agent: &AgentId,
    task: &str,
    source: ItemSource,
    first_alone: bool,
) -> Result<BatchId> {
    let flow = FlowId::random();
    save(team, &flow, vec![step(agent, task)], OnFail::default()).await?;
    let id = BatchId::random();
    let pace = ListPace {
        at_once: 3,
        first_alone,
    };
    let (by, sight) = (PersonId::owner(), Some(PersonId::owner()));
    team.core
        .run_flow_items(id.clone(), flow, source, pace, by, sight)
        .await?;
    Ok(id)
}

/// A list of `rows` rows of a file under way.
async fn listed(task: &str, rows: usize, first_alone: bool) -> Result<(Team, BatchId)> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let source = ItemSource::Rows {
        name: "Clientes".to_owned(),
        columns: vec!["nome".to_owned()],
        rows: (0..rows)
            .map(|row| vec![format!("Cliente {row}")])
            .collect(),
    };
    let id = started_list(&team, &nina, task, source, first_alone).await?;
    Ok((team, id))
}

/// Waits until the list is in this state.
async fn until_list(
    team: &Team,
    events: &mut Receiver<Event>,
    wanted: BatchState,
) -> Result<Batch> {
    loop {
        let batches = team
            .core
            .flow_batches(team.project_id.clone(), PersonId::owner())
            .await?;
        if let Some(one) = batches.into_iter().find(|one| one.state == wanted) {
            return Ok(one);
        }
        events_until(events, |_| true).await?;
    }
}

#[tokio::test]
async fn a_flow_is_done_for_each_row_of_a_file() -> Result<()> {
    let (team, _) = listed("echo feito", 4, false).await?;
    let mut events = team.core.watch();

    let ended = until_list(&team, &mut events, BatchState::Done).await?;
    assert_eq!(ended.done, 4);
    Ok(())
}

#[tokio::test]
async fn an_empty_list_and_one_too_long_are_refused() -> Result<()> {
    for rows in [0, 201] {
        assert!(listed("echo feito", rows, false).await.is_err(), "{rows}");
    }
    Ok(())
}

#[tokio::test]
async fn a_list_stopped_in_the_middle_starts_nothing_more() -> Result<()> {
    let (team, id) = listed("slow", 200, true).await?;
    let mut events = team.core.watch();

    team.core.stop_flow_items(id, PersonId::owner()).await?;

    let stopped = until_list(&team, &mut events, BatchState::Stopped).await?;
    assert_eq!(stopped.done, 0);
    assert_eq!(kept_run(&team).await?.state, RunState::Stopped);
    Ok(())
}

#[tokio::test]
async fn a_row_removed_before_its_turn_is_passed_over() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let table = BotTableId::random();
    let column = Column {
        name: "nome".to_owned(),
        kind: ColumnKind::Text,
        currency: None,
    };
    team.core
        .put_table(nina.clone(), table.clone(), "Clientes", vec![column])
        .await?;
    let rows = ["Padaria", "Ótica"].map(|name| RowChange {
        id: None,
        cells: BTreeMap::from([(0, json!(name))]),
    });
    team.core.put_rows(table.clone(), rows.into()).await?;
    let source = ItemSource::Table { id: table.clone() };
    let id = started_list(&team, &nina, "echo feito", source, true).await?;
    let mut events = team.core.watch();
    until_list(&team, &mut events, BatchState::Shown).await?;

    let (_, kept) = team.core.table(table.clone()).await?;
    let last = kept.last().context("no row")?.id;
    team.core.remove_rows(table, vec![last]).await?;
    team.core.go_flow_items(id, PersonId::owner()).await?;

    let ended = until_list(&team, &mut events, BatchState::Done).await?;
    assert_eq!((ended.done, ended.passed), (1, 1));
    Ok(())
}

#[tokio::test]
async fn a_paused_bot_holds_only_its_step_and_removing_it_fails_that_step() -> Result<()> {
    let (team, nina, ivo) = team_of_two(4).await?;
    pause(&team, &ivo).await?;
    let mut events = team.core.watch();
    let middle = [step(&nina, "echo salão"), step(&ivo, "echo bolo")];
    run(&team, party(&nina, middle)).await?;

    let held = until_run(&team, &mut events, |run| {
        run.steps[1].state == StepState::Done
    })
    .await?;
    assert_eq!(held.state, RunState::Running);
    assert_ne!(held.steps[2].state, StepState::Done);

    team.core.remove_agent(ivo, PersonId::owner()).await?;

    let failed = until_run(&team, &mut events, |run| run.state == RunState::Failed).await?;
    assert_eq!(failed.steps[2].state, StepState::Failed);
    Ok(())
}
