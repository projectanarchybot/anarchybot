//! When something happens, bots act.

use anarchy_core::{ItemInput, Proof};
use anarchy_store::{
    Answer, AskBefore, Automation, AutomationId, AutomationPlan, AutomationState, Compared,
    Condition, FlowStep, ItemFilter, OffReason, PersonId, Role, RoutineId,
};
use anyhow::Context;
use serde_json::{Value, json};

use super::{
    assistant::started,
    items::{put, tool},
    *,
};

/// A time after every date these tests write down.
const FAR: i64 = 4_102_444_800_000;

pub(super) fn step(agent: &AgentId, task: &str) -> FlowStep {
    FlowStep {
        agent_id: agent.clone(),
        task: task.to_owned(),
        wait: false,
    }
}

pub(super) fn plan(event: &str, steps: Vec<FlowStep>) -> AutomationPlan {
    AutomationPlan {
        id: AutomationId::random(),
        name: "Aviso".to_owned(),
        event: event.to_owned(),
        with: Default::default(),
        only_if: None,
        missing: None,
        gather: None,
        steps,
        ask: AskBefore::Outside,
        on: true,
    }
}

pub(super) fn with(mut plan: AutomationPlan, name: &str, value: &str) -> AutomationPlan {
    plan.with.insert(name.to_owned(), value.to_owned());
    plan
}

pub(super) async fn save(team: &Team, plan: &AutomationPlan) -> Result<()> {
    let project = team.project_id.clone();
    let core = &team.core;
    Ok(core
        .save_automation(project, plan.clone(), PersonId::owner())
        .await?)
}

pub(super) async fn kept(team: &Team, id: &AutomationId) -> Result<Automation> {
    let automations = team.core.automations(Some(PersonId::owner())).await?;
    let found = automations.into_iter().find(|one| one.plan.id == *id);
    found.context("no automation")
}

/// Waits until an automation is as wanted, looking again after each thing told.
pub(super) async fn until_automation(
    team: &Team,
    events: &mut Receiver<Event>,
    id: &AutomationId,
    wanted: impl Fn(&Automation) -> bool,
) -> Result<Automation> {
    loop {
        let automation = kept(team, id).await?;
        if wanted(&automation) {
            return Ok(automation);
        }
        events_until(events, |_| true)
            .await
            .with_context(|| format!("still {automation:?}"))?;
    }
}

fn ran(automation: &Automation, state: AutomationState) -> bool {
    automation
        .runs
        .first()
        .is_some_and(|run| run.state == state)
}

/// Waits for the latest run to be done, and returns where it was.
pub(super) async fn done(
    team: &Team,
    events: &mut Receiver<Event>,
    id: &AutomationId,
) -> Result<ConversationId> {
    let automation =
        until_automation(team, events, id, |one| ran(one, AutomationState::Done)).await?;
    let run = automation.runs.into_iter().next();
    run.and_then(|run| run.conversation_id)
        .context("no conversation")
}

pub(super) async fn note(team: &Team, input: Value) -> Result<anarchy_store::Item> {
    let input: ItemInput = serde_json::from_value(input)?;
    Ok(team.core.save_item(PersonId::owner(), input).await?)
}

pub(super) fn task(title: &str) -> Value {
    json!({"kind": "task", "title": title})
}

#[tokio::test]
async fn a_thing_made_or_done_is_told_to_the_bot() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let made = plan("item_made", vec![step(&nina, "echo anotado")]);
    let finished = plan("item_done", vec![step(&nina, "recite")]);
    save(&team, &made).await?;
    save(&team, &finished).await?;
    let mut events = team.core.watch();

    let item = note(&team, task("Comprar pão")).await?;
    let first = done(&team, &mut events, &made.id).await?;
    team.core
        .finish_item(PersonId::owner(), item.id, true)
        .await?;
    let second = done(&team, &mut events, &finished.id).await?;

    assert_eq!(last_text(&team, &first).await?, "anotado");
    let opening = messages(&team, &first).await?;
    assert_eq!(opening[0].automation.as_deref(), Some("Aviso"));
    let told = last_text(&team, &second).await?;
    assert!(told.contains("This happened:"), "{told}");
    assert!(told.contains("title: Comprar pão"), "{told}");
    assert_eq!(kept(&team, &made.id).await?.times, 1);
    Ok(())
}

#[tokio::test]
async fn a_thing_that_is_due_or_late_is_told_once() -> Result<()> {
    for event in ["item_due", "item_late"] {
        // A team for each, so that the thing of one is not also the other's.
        let (team, nina) = team_of_one(Engine::Claude, 4).await?;
        let plan = plan(event, vec![step(&nina, "echo venceu")]);
        save(&team, &plan).await?;
        let mut events = team.core.watch();
        note(
            &team,
            json!({"kind": "task", "title": event, "date": "2099-01-10"}),
        )
        .await?;

        team.core.run_automations(FAR).await?;
        team.core.run_automations(FAR).await?;
        done(&team, &mut events, &plan.id).await?;

        let automation = kept(&team, &plan.id).await?;
        assert_eq!((automation.times, automation.runs.len()), (1, 1), "{event}");
    }
    Ok(())
}

#[tokio::test]
async fn a_file_that_arrives_goes_to_the_conversation_of_the_run() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let source = converse_and_wait(&team, &nina, "echo oi").await?;
    let plan = plan("file_arrived", vec![step(&nina, "echo guardado")]);
    save(&team, &plan).await?;
    let mut events = team.core.watch();

    let owner = PersonId::owner();
    let mut upload = team.core.upload(source, "recibo.txt", owner).await?;
    upload.write(b"R$ 12,00").await?;
    team.core.attach(upload).await?;
    let id = done(&team, &mut events, &plan.id).await?;

    let attachments = open(&team, &id).await?.attachments;
    assert_eq!(attachments.len(), 1);
    assert_eq!(attachments[0].name, "recibo.txt");
    Ok(())
}

#[tokio::test]
async fn the_end_of_a_bot_and_its_wait_are_events() -> Result<()> {
    let (team, nina, ivo) = team_of_two(4).await?;
    let after = vec![step(&ivo, "echo visto")];
    let ended = with(plan("bot_done", after.clone()), "bot", &nina.to_string());
    let failed = with(plan("bot_failed", after.clone()), "bot", &nina.to_string());
    let waits = with(
        with(plan("bot_waits", after), "bot", &nina.to_string()),
        "after",
        "0",
    );
    for plan in [&ended, &failed, &waits] {
        save(&team, plan).await?;
    }
    let mut events = team.core.watch();

    converse_and_wait(&team, &nina, "echo pronto").await?;
    done(&team, &mut events, &ended.id).await?;
    team.converse(&[&nina], "crash").await?;
    done(&team, &mut events, &failed.id).await?;
    team.converse(&[&nina], "use bash make").await?;
    done(&team, &mut events, &waits.id).await?;
    Ok(())
}

#[tokio::test]
async fn a_call_to_its_address_runs_it_with_what_came() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let plan = plan("call", vec![step(&nina, "recite")]);
    save(&team, &plan).await?;
    let id: RoutineId = plan.id.to_string().parse()?;
    let secret = team
        .core
        .new_call_secret(id.clone(), PersonId::owner())
        .await?;
    let mut events = team.core.watch();

    let proof = Proof::Secret(secret.expose());
    team.core
        .call(Some(id), proof, b"caiu o site", Some("um"))
        .await?;
    let run = done(&team, &mut events, &plan.id).await?;

    let told = last_text(&team, &run).await?;
    assert!(told.contains("text: caiu o site"), "{told}");
    Ok(())
}

#[tokio::test]
async fn an_event_noted_runs_once_after_a_restart() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let plan = plan("item_made", vec![step(&nina, "echo anotado")]);
    save(&team, &plan).await?;
    let mut events = team.core.watch();
    note(&team, task("um")).await?;
    until_automation(&team, &mut events, &plan.id, |one| one.times == 1).await?;

    // The clock naps after a run, so the second is most likely still only noted.
    note(&team, task("dois")).await?;
    let team = team.restart().await?;
    let mut events = team.core.watch();
    until_automation(&team, &mut events, &plan.id, |one| one.times >= 2).await?;

    let automation = kept(&team, &plan.id).await?;
    assert_eq!((automation.times, automation.runs.len()), (2, 2));
    Ok(())
}

#[tokio::test]
async fn two_that_wake_each_other_stop_after_one_turn_each() -> Result<()> {
    let (team, nina, ivo) = team_of_two(4).await?;
    let first = with(
        plan("bot_done", vec![step(&ivo, "echo um")]),
        "bot",
        &nina.to_string(),
    );
    let second = with(
        plan("bot_done", vec![step(&nina, "echo dois")]),
        "bot",
        &ivo.to_string(),
    );
    save(&team, &first).await?;
    save(&team, &second).await?;
    let mut events = team.core.watch();

    converse_and_wait(&team, &nina, "echo começo").await?;
    done(&team, &mut events, &second.id).await?;
    team.core.run_automations(FAR).await?;

    assert_eq!(kept(&team, &first.id).await?.times, 1);
    assert_eq!(kept(&team, &second.id).await?.times, 1);
    Ok(())
}

#[tokio::test]
async fn one_that_runs_too_often_turns_itself_off() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let plan = plan("item_made", vec![step(&nina, "echo ok")]);
    save(&team, &plan).await?;
    let mut events = team.core.watch();

    for number in 0..21 {
        note(&team, task(&number.to_string())).await?;
    }
    let automation =
        until_automation(&team, &mut events, &plan.id, |one| one.off.is_some()).await?;

    assert_eq!(automation.off, Some(OffReason::Often));
    assert_eq!((automation.plan.on, automation.times), (false, 20));
    Ok(())
}

#[tokio::test]
async fn what_is_not_so_troubles_nobody() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let mut judged = plan("item_made", vec![step(&nina, "echo feito")]);
    judged.only_if = Some(Condition::Sentence {
        text: "never".to_owned(),
    });
    let mut compared = plan("item_made", vec![step(&nina, "echo luz")]);
    compared.only_if = Some(Condition::Compare {
        field: "title".to_owned(),
        op: Compared::Has,
        value: "luz".to_owned(),
    });
    save(&team, &judged).await?;
    save(&team, &compared).await?;
    let mut events = team.core.watch();

    note(&team, task("Comprar pão")).await?;
    let gone = until_automation(&team, &mut events, &judged.id, |one| {
        ran(one, AutomationState::Skipped) && one.runs[0].conversation_id.is_none()
    })
    .await?;
    assert_eq!(gone.times, 1);
    assert_eq!(kept(&team, &compared.id).await?.times, 0);

    note(&team, task("Pagar a luz")).await?;
    done(&team, &mut events, &compared.id).await?;
    Ok(())
}

#[tokio::test]
async fn a_thing_of_another_person_never_sets_it_off() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let bia = joined(&team, "Bia").await?;
    let plan = plan("item_made", vec![step(&nina, "echo ok")]);
    save(&team, &plan).await?;

    let input = serde_json::from_value(task("da Bia"))?;
    team.core.save_item(bia.clone(), input).await?;
    team.core.run_automations(FAR).await?;

    assert_eq!(kept(&team, &plan.id).await?.times, 0);
    let of_bia = team.core.automations(Some(bia.clone())).await?;
    assert_eq!(of_bia, []);
    let removing = team
        .core
        .set_automation(bia.clone(), plan.id.clone(), false)
        .await;
    assert!(removing.is_err(), "{removing:?}");

    // Nor does one of who may only read.
    let theirs = AutomationPlan {
        id: AutomationId::random(),
        ..plan
    };
    let project = team.project_id.clone();
    team.core
        .save_automation(project, theirs, bia.clone())
        .await?;
    team.core.set_role(bia.clone(), Role::Viewer, None).await?;
    let of_bia = team.core.automations(Some(bia.clone())).await?;
    assert_eq!((of_bia.len(), of_bia[0].plan.on), (1, false));
    Ok(())
}

/// The bot proposes an automation, in a conversation of its own: the fake tool does what the
/// whole of what it reads begins with.
pub(super) async fn propose(
    team: &Team,
    agent: &AgentId,
    proposal: &Value,
) -> Result<ConversationId> {
    let asked = tool("automation_propose", proposal);
    let conversation = converse_and_wait(team, agent, &asked).await?;
    let said = last_text(team, &conversation).await?;
    assert!(said.starts_with("ok: "), "{said}");
    Ok(conversation)
}

#[tokio::test]
async fn the_assistant_proposes_and_the_person_turns_it_on() -> Result<()> {
    let (team, new) = started().await?;
    let proposal = json!({"name": "Guardar recibo", "when": "file_arrived",
        "with": {"type": "image"}, "then": [{"bot": "lia", "do": "Anote o valor"}]});

    let conversation = propose(&team, &new.bot.agent_id, &proposal).await?;
    let owner = Some(PersonId::owner());
    let automations = team.core.automations(owner).await?;
    let [proposed] = automations.as_slice() else {
        bail!("{automations:?}");
    };
    assert!(proposed.proposed && !proposed.plan.on);
    assert_eq!(proposed.conversation_id.as_ref(), Some(&conversation));
    let id = proposed.plan.id.clone();
    team.core
        .set_automation(PersonId::owner(), id.clone(), true)
        .await?;
    let accepted = kept(&team, &id).await?;
    assert!(accepted.plan.on && !accepted.proposed);
    Ok(())
}

/// Tests an automation of the owner, and asserts that what its bot did was refused.
pub(super) async fn refused_in_a_test(
    team: &Team,
    agent: &AgentId,
    plan: AutomationPlan,
) -> Result<()> {
    let id = ConversationId::random();
    let mut events = team.core.watch();
    team.core
        .test_automation(team.project_id.clone(), PersonId::owner(), plan, id.clone())
        .await?;
    until_done(&mut events, &id, agent).await?;

    let said = last_text(team, &id).await?;
    assert!(
        said.starts_with("error: ") && said.contains("test"),
        "{said}"
    );
    Ok(())
}

#[tokio::test]
async fn a_test_says_what_it_would_do_and_changes_nothing() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let plan = plan("item_made", vec![step(&nina, &put("não anote"))]);

    refused_in_a_test(&team, &nina, plan).await?;

    let owner = Some(PersonId::owner());
    let items = team
        .core
        .items(owner.clone(), ItemFilter::default(), 0)
        .await?;
    assert!(items.is_empty(), "{items:?}");
    assert_eq!(team.core.automations(owner).await?, []);
    Ok(())
}

#[tokio::test]
async fn two_bots_in_a_row_with_a_yes_in_between() -> Result<()> {
    let (team, nina, ivo) = team_of_two(4).await?;
    let waiting = FlowStep {
        wait: true,
        ..step(&ivo, "echo dois")
    };
    let plan = plan("item_made", vec![step(&nina, "echo um"), waiting]);
    save(&team, &plan).await?;
    let mut events = team.core.watch();

    note(&team, task("Publicar")).await?;
    let asked = asked_of_person(&mut events).await?;
    team.core.answer(asked.id, Answer::Once).await?;
    let id = done(&team, &mut events, &plan.id).await?;

    assert_eq!(last_text(&team, &id).await?, "dois");
    Ok(())
}

#[tokio::test]
async fn one_that_always_asks_does_before_noting_anything() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let mut plan = plan("file_arrived", vec![step(&nina, &put("recibo"))]);
    plan.ask = AskBefore::Always;
    save(&team, &plan).await?;
    let source = converse_and_wait(&team, &nina, "echo oi").await?;
    let mut events = team.core.watch();

    let owner = PersonId::owner();
    let mut upload = team
        .core
        .upload(source, "recibo.txt", owner.clone())
        .await?;
    upload.write(b"R$ 12,00").await?;
    team.core.attach(upload).await?;
    let asked = asked_of_person(&mut events).await?;
    team.core.answer(asked.id, Answer::Refuse).await?;
    done(&team, &mut events, &plan.id).await?;

    let items = team
        .core
        .items(Some(owner), ItemFilter::default(), 0)
        .await?;
    assert!(items.is_empty(), "{items:?}");
    Ok(())
}
