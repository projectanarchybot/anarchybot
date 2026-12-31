//! Flows that are paths: ways to choose from, which meet again, and steps of the person.

use anarchy_store::{
    Answer, FlowId, FlowStep, OnFail, PathStep, PersonId, Place, RunState, StepState, Way, When,
};
use anyhow::Context;
use serde_json::json;

use super::{
    assistant::started,
    automations::{self, done, note, plan, task},
    flows::{kept_run, run, save, step, waiting_step},
    items::tool,
    routines, *,
};

fn bot(agent: &AgentId, task: &str) -> PathStep {
    step(agent, task).into()
}

/// A step of the person.
fn yours(task: &str) -> PathStep {
    PathStep {
        agent_id: None,
        task: task.to_owned(),
        ..PathStep::default()
    }
}

fn leading(step: PathStep, ways: &[(u32, &str)]) -> PathStep {
    let ways = ways.iter().map(|&(to, when)| Way::new(to, when));
    PathStep {
        ways: Some(ways.collect()),
        ..step
    }
}

const EITHER: [(u32, &str); 2] = [(1, "Se couber"), (2, "Se passar")];

/// Nina chooses one of two ways for Ivo, which meet again in Nina.
fn fork(nina: &AgentId, ivo: &AgentId, first: &str) -> Vec<PathStep> {
    vec![
        leading(bot(nina, first), &EITHER),
        leading(bot(ivo, "echo caber"), &[(3, "")]),
        bot(ivo, "echo passar"),
        bot(nina, "recite"),
    ]
}

fn choose(way: &str) -> String {
    tool("flow_choose", &json!({ "way": way }))
}

/// Waits until no run is shown any more: it got to its end.
pub(super) async fn over(team: &Team, events: &mut Receiver<Event>) -> Result<()> {
    while !team
        .core
        .flow_runs(team.project_id.clone(), Some(PersonId::owner()))
        .await?
        .is_empty()
    {
        events_until(events, |_| true).await?;
    }
    Ok(())
}

pub(super) async fn states(team: &Team) -> Result<Vec<StepState>> {
    let run = kept_run(team).await?;
    Ok(run.steps.into_iter().map(|step| step.state).collect())
}

/// What the last step was told has what the way taken delivered, and nothing of the other.
async fn assert_told(team: &Team, id: &ConversationId, taken: &str, not: &str) -> Result<()> {
    let told = last_text(team, id).await?;
    assert!(told.contains(&format!("\n{taken}\n")), "{told}");
    assert!(!told.contains(&format!("\n{not}\n")), "{told}");
    Ok(())
}

async fn answer_with(team: &Team, asked: Approval, way: u32, added: &str) -> Result<()> {
    team.core.choose_way(asked.id.clone(), way).await?;
    team.core.add_to_step(asked.id.clone(), added).await?;
    Ok(team.core.answer(asked.id, Answer::Once).await?)
}

#[tokio::test]
async fn the_bot_chooses_the_way_and_the_ways_meet_again() -> Result<()> {
    let (team, nina, ivo) = team_of_two(4).await?;
    let mut events = team.core.watch();
    let id = run(&team, fork(&nina, &ivo, &choose("Se passar"))).await?;

    over(&team, &mut events).await?;

    assert_told(&team, &id, "passar", "caber").await
}

#[tokio::test]
async fn a_turn_that_chooses_nothing_asks_the_person() -> Result<()> {
    let (team, nina, ivo) = team_of_two(4).await?;
    let mut events = team.core.watch();
    let id = run(&team, fork(&nina, &ivo, "echo sem escolha")).await?;

    let asked = asked_of_person(&mut events).await?;
    let waiting = kept_run(&team).await?;
    assert_eq!(
        (waiting.state, waiting.step, waiting.waiting),
        (RunState::Running, 0, true)
    );
    assert_eq!(
        states(&team).await?[..2],
        [StepState::Waiting, StepState::Next]
    );
    // A yes says nothing of where to, and the step does not lead just anywhere.
    let unsaid = team.core.answer(asked.id.clone(), Answer::Once).await;
    assert!(unsaid.is_err(), "{unsaid:?}");
    let elsewhere = team.core.choose_way(asked.id.clone(), 3).await;
    assert!(elsewhere.is_err(), "{elsewhere:?}");
    answer_with(&team, asked, 1, "com calma").await?;
    over(&team, &mut events).await?;

    let told = last_text(&team, &id).await?;
    assert!(told.contains("com calma"), "{told}");
    assert_told(&team, &id, "caber", "passar").await
}

#[tokio::test]
async fn a_way_that_is_not_offered_is_not_taken() -> Result<()> {
    let (team, nina, ivo) = team_of_two(4).await?;
    let mut events = team.core.watch();
    let id = run(&team, fork(&nina, &ivo, &choose("Outra"))).await?;

    asked_of_person(&mut events).await?;

    let said = messages(&team, &id).await?;
    let refused = said
        .iter()
        .any(|one| one.text.starts_with("error: ") && one.text.contains("not one of the ways"));
    assert!(refused, "{said:?}");
    assert_eq!(kept_run(&team).await?.step, 0);
    Ok(())
}

#[tokio::test]
async fn only_a_step_with_ways_to_choose_is_given_the_tool() -> Result<()> {
    let (team, nina, ivo) = team_of_two(4).await?;
    for (steps, offered) in [
        (fork(&nina, &ivo, "tools"), true),
        (vec![bot(&nina, "tools"), bot(&ivo, "slow")], false),
    ] {
        let mut events = team.core.watch();
        let id = run(&team, steps).await?;
        // With ways to choose and none chosen, the person is asked: the answer just ends.
        events_until(&mut events, |event| matches!(event, Event::Closed { .. })).await?;

        let said = messages(&team, &id).await?;
        let listed = said.iter().find(|one| one.text.starts_with("tools: "));
        let listed = &listed.context("no tools")?.text;
        assert_eq!(listed.contains("flow_choose"), offered, "{listed}");
    }
    Ok(())
}

#[tokio::test]
async fn the_person_does_a_step_after_a_restart() -> Result<()> {
    let (team, nina, ivo) = team_of_two(4).await?;
    let steps = vec![
        bot(&nina, "echo hotéis"),
        leading(
            yours("Escolher o hotel"),
            &[(2, "Se couber"), (3, "Se passar")],
        ),
        leading(bot(&ivo, "echo caber"), &[(4, "")]),
        bot(&ivo, "echo passar"),
        waiting_step(&nina, "recite").into(),
    ];
    let mut events = team.core.watch();
    let id = run(&team, steps).await?;
    let asked = asked_of_person(&mut events).await?;
    assert_eq!(kept_run(&team).await?.steps[1].agent_id, None);
    assert_eq!(
        states(&team).await?,
        [
            StepState::Done,
            StepState::Waiting,
            StepState::Next,
            StepState::Next,
            StepState::Next
        ]
    );

    let team = team.restart().await?;
    let mut events = team.core.watch();
    answer_with(&team, asked, 3, "o da praia").await?;
    let asked = asked_of_person(&mut events).await?;

    assert_eq!(
        states(&team).await?,
        [
            StepState::Done,
            StepState::Done,
            StepState::NotTaken,
            StepState::Done,
            StepState::Waiting
        ]
    );
    assert_eq!(kept_run(&team).await?.steps[1].taken, Some(3));
    team.core.answer(asked.id, Answer::Once).await?;
    over(&team, &mut events).await?;
    let told = last_text(&team, &id).await?;
    assert!(told.contains("o da praia"), "{told}");
    assert_told(&team, &id, "passar", "caber").await
}

#[tokio::test]
async fn a_bot_removed_from_a_way_not_taken_changes_nothing() -> Result<()> {
    let (team, nina, ivo) = team_of_two(4).await?;
    let dora = team.agent("Dora", Engine::Claude).await?;
    let steps = vec![
        bot(&nina, "echo um"),
        leading(yours("Escolher"), &[(2, "Dora"), (3, "Ivo")]),
        leading(bot(&dora, "echo dora"), &[(4, "")]),
        bot(&ivo, "echo ivo"),
        bot(&nina, "recite"),
    ];
    let mut events = team.core.watch();
    let id = run(&team, steps).await?;
    let asked = asked_of_person(&mut events).await?;

    team.core.remove_agent(dora, PersonId::owner()).await?;
    answer_with(&team, asked, 3, "").await?;
    over(&team, &mut events).await?;

    assert_told(&team, &id, "ivo", "dora").await
}

#[tokio::test]
async fn a_routine_runs_a_path() -> Result<()> {
    let (team, nina, ivo) = team_of_two(4).await?;
    let flow = FlowId::random();
    let steps = fork(&nina, &ivo, &choose("Se couber"));
    save(&team, &flow, steps, OnFail::default()).await?;
    let mut plan = routines::plan(&nina, "Corrija o Pix", When::Call);
    plan.flow_id = Some(flow);
    plan.place = Place::New;
    routines::save(&team, &plan).await?;
    let mut events = team.core.watch();

    team.core
        .run_routine(plan.id.clone(), PersonId::owner())
        .await?;
    over(&team, &mut events).await?;

    let routines = team
        .core
        .routines(team.project_id.clone(), Some(PersonId::owner()))
        .await?;
    let run = routines.first().and_then(|routine| routine.runs.first());
    let id = run.context("no run")?.conversation_id.clone();
    assert_told(&team, &id, "caber", "passar").await
}

#[tokio::test]
async fn an_automation_of_several_steps_runs_to_its_end() -> Result<()> {
    let (team, nina, ivo) = team_of_two(4).await?;
    let steps: Vec<FlowStep> = vec![
        step(&nina, "echo um"),
        step(&ivo, "echo dois"),
        step(&nina, "recite"),
    ];
    let plan = plan("item_made", steps);
    automations::save(&team, &plan).await?;
    let mut events = team.core.watch();

    note(&team, task("Publicar")).await?;
    let id = done(&team, &mut events, &plan.id).await?;

    let told = last_text(&team, &id).await?;
    assert!(
        told.contains("\num\n") && told.contains("\ndois\n"),
        "{told}"
    );
    Ok(())
}

#[tokio::test]
async fn a_flow_the_assistant_proposes_waits_to_be_accepted() -> Result<()> {
    let (team, new) = started().await?;
    let proposal = json!({"name": "Viagem", "steps": [
        {"bot": "lia", "do": "Compare", "ways": [{"to": 2, "if": "a"}, {"to": 3, "if": "b"}]},
        {"do": "Escolher o hotel"},
        {"bot": "lia", "do": "Anote na agenda"},
    ]});
    let asked = tool("flow_propose", &proposal);
    let conversation = converse_and_wait(&team, &new.bot.agent_id, &asked).await?;

    let said = last_text(&team, &conversation).await?;
    let project = team
        .core
        .open(conversation, 1)
        .await?
        .conversation
        .project_id;
    let flows = team.core.flows(project).await?;
    let [proposed] = flows.as_slice() else {
        bail!("{flows:?}: {said}");
    };
    assert!(proposed.proposed);
    let id = ConversationId::random();
    let early = team
        .core
        .run_flow(proposed.id.clone(), id.clone(), request("Recife"))
        .await;
    assert!(early.is_err(), "{early:?}");
    team.core
        .accept_flow(proposed.id.clone(), PersonId::owner())
        .await?;
    team.core
        .run_flow(proposed.id.clone(), id, request("Recife"))
        .await?;
    Ok(())
}

#[tokio::test]
async fn a_form_the_assistant_writes_is_off_until_the_person_turns_it_on() -> Result<()> {
    let (team, new) = started().await?;
    let lia = &new.bot.agent_id;
    let id = FlowId::random();
    save(
        &team,
        &id,
        vec![bot(lia, "Anote o pedido")],
        OnFail::default(),
    )
    .await?;
    let ask = async |label: &str| {
        let form = json!({"flow": "publicar", "title": "Pedido de bolo", "questions": [
            {"label": label, "kind": "short", "required": true},
            {"label": "Sabor", "kind": "choice", "options": ["Coco", "Chocolate"]},
        ]});
        let asked = tool("form_propose", &form);
        let conversation = converse_and_wait(&team, lia, &asked).await?;
        let said = last_text(&team, &conversation).await?;
        let kept = team.core.flow_form(id.clone()).await?;
        kept.with_context(|| format!("no form: {said}"))
    };

    let written = ask("Seu nome").await?;
    assert!(!written.receiving && written.token.is_none(), "{written:?}");
    assert_eq!(written.plan.title, "Pedido de bolo");
    assert_eq!(written.plan.per_day, 20);

    team.core
        .switch_flow_form(id.clone(), true, PersonId::owner())
        .await?;
    let still = ask("Senha do banco").await?;
    assert!(still.receiving, "{still:?}");
    assert_eq!(still.plan, written.plan, "what strangers see changed alone");
    Ok(())
}
