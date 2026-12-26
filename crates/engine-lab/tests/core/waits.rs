//! What a bot leaves for later, and what a routine does besides running. The clock of the test is
//! the time it gives: nothing here waits for a time to come.

use anarchy_store::{
    Away, Check, Item, PersonId, Place, Routine, RoutinePlan, TurnState, Wait, When,
};
use anyhow::Context;
use engine_lab::FakePage;
use jiff::{Timestamp, tz::TimeZone};
use serde_json::{Value, json};
use tokio::time::timeout;

use super::{
    assistant::started,
    automations::propose,
    items::tool,
    routines::{kept, plan, save},
    *,
};

const MINUTE: i64 = 60 * 1000;
const DAY: i64 = 24 * 60 * MINUTE;

fn now() -> i64 {
    Timestamp::now().as_millisecond()
}

/// The local date and hour some hours from now, as a bot writes it.
fn ahead(hours: i64) -> String {
    let then = Timestamp::from_millisecond(now() + hours * 60 * MINUTE).unwrap_or_default();
    let local = then.to_zoned_datetime(TimeZone::system()).datetime();
    local.strftime("%Y-%m-%dT%H:%M").to_string()
}

fn come_back(note: &str) -> String {
    tool("come_back", &json!({"at": ahead(2), "note": note}))
}

fn wait_for(when: &str, of: &str, then: &str) -> String {
    let input = json!({"when": when, "of": of, "until": ahead(48), "then": then});
    tool("wait_for", &input)
}

async fn waits(team: &Team) -> Result<Vec<Wait>> {
    Ok(team.core.waits(Some(PersonId::owner())).await?)
}

async fn only_wait(team: &Team) -> Result<Wait> {
    let waits = waits(team).await?;
    match <[Wait; 1]>::try_from(waits) {
        Ok([wait]) => Ok(wait),
        Err(waits) => bail!("{waits:?}"),
    }
}

/// A team of one whose agent has just left something for later.
async fn left(task: &str) -> Result<(Team, AgentId, ConversationId)> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let id = converse_and_wait(&team, &nina, task).await?;
    let said = last_text(&team, &id).await?;
    assert!(said.starts_with("ok: "), "{said}");
    Ok((team, nina, id))
}

/// Looks at a time, and waits for the answer of the turn it opens.
async fn woken_at(team: &Team, id: &ConversationId, agent: &AgentId, at: i64) -> Result<String> {
    let mut events = team.core.watch();
    team.core.run_waits(at).await?;
    until_done(&mut events, id, agent).await?;
    assert_eq!(waits(team).await?, []);
    last_text(team, id).await
}

/// Looks at a time at which what is awaited has not happened.
async fn still_waits_at(team: &Team, at: i64) -> Result<()> {
    team.core.run_waits(at).await?;
    only_wait(team).await?;
    Ok(())
}

#[tokio::test]
async fn a_return_happens_once_even_late_and_after_a_restart() -> Result<()> {
    let (team, nina, id) = left(&come_back("echo voltei")).await?;
    let until = only_wait(&team).await?.ends_at;
    still_waits_at(&team, until - MINUTE).await?;

    let team = team.restart().await?;
    let said = woken_at(&team, &id, &nina, until + 3 * DAY).await?;
    team.core.run_waits(until + 4 * DAY).await?;

    assert_eq!(said, "voltei");
    // What woke it is not written as if the person had.
    assert_eq!(messages(&team, &id).await?.len(), 3);
    Ok(())
}

#[tokio::test]
async fn a_busy_conversation_waits_and_a_cancelled_return_never_comes() -> Result<()> {
    let (team, nina, id) = left(&come_back("echo voltei")).await?;
    let wait = only_wait(&team).await?;
    let mut events = team.core.watch();
    team.send(&id, "slow").await?;
    until_text(&mut events, &id).await?;

    still_waits_at(&team, wait.ends_at).await?;
    stop(&team, &mut events, &id, &nina).await?;
    team.core.cancel_wait(PersonId::owner(), wait.id).await?;
    team.core.run_waits(wait.ends_at).await?;

    assert_eq!(waits(&team).await?, []);
    assert_eq!(messages(&team, &id).await?.len(), 4);
    Ok(())
}

#[tokio::test]
async fn what_one_left_is_not_of_another_and_goes_with_the_conversation() -> Result<()> {
    let (team, _, id) = left(&come_back("echo voltei")).await?;
    let bia = joined(&team, "Bia").await?;
    let wait = only_wait(&team).await?;

    assert_eq!(team.core.waits(Some(bia.clone())).await?, []);
    team.core.cancel_wait(bia, wait.id).await?;
    only_wait(&team).await?;
    team.core.remove_conversation(id, PersonId::owner()).await?;

    assert_eq!(waits(&team).await?, []);
    Ok(())
}

#[tokio::test]
async fn what_was_woken_marks_one_more_and_no_further() -> Result<()> {
    let third = come_back("echo fim");
    let second = come_back(&third);
    let first = come_back(&second);
    let (team, nina, id) = left(&first).await?;

    let until = only_wait(&team).await?.ends_at;
    let mut events = team.core.watch();
    team.core.run_waits(until).await?;
    until_done(&mut events, &id, &nina).await?;
    let until = only_wait(&team).await?.ends_at;
    let said = woken_at(&team, &id, &nina, until).await?;

    assert!(said.contains("may not mark another one"), "{said}");
    Ok(())
}

#[tokio::test]
async fn a_person_has_room_for_twenty() -> Result<()> {
    let (team, nina, id) = left(&come_back("echo 1")).await?;
    let again = come_back("echo mais");
    for _ in 1..20 {
        ask(&team, &id, &nina, &again).await?;
    }

    let said = ask(&team, &id, &nina, &again).await?;

    assert!(said.starts_with("error: "), "{said}");
    assert_eq!(waits(&team).await?.len(), 20);
    Ok(())
}

#[tokio::test]
async fn an_item_done_wakes_by_itself() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let input = serde_json::from_value(json!({"kind": "task", "title": "pagar"}))?;
    let item: Item = team.core.save_item(PersonId::owner(), input).await?;
    let asked = wait_for("item_done", &item.id.to_string(), "echo pago");
    let id = converse_and_wait(&team, &nina, &asked).await?;
    let mut events = team.core.watch();

    team.core
        .finish_item(PersonId::owner(), item.id, true)
        .await?;
    until_done(&mut events, &id, &nina).await?;

    assert_eq!(last_text(&team, &id).await?, "pago");
    Ok(())
}

#[tokio::test]
async fn a_conversation_that_ends_wakes_who_waits_for_it() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let (_, other) = busy(&team, &nina).await?;
    let asked = wait_for("conversation_ended", "slow", "echo acabou");
    let id = converse_and_wait(&team, &nina, &asked).await?;
    only_wait(&team).await?;
    let mut events = team.core.watch();

    team.core.stop(other, nina.clone()).await?;
    until_done(&mut events, &id, &nina).await?;

    assert_eq!(last_text(&team, &id).await?, "acabou");
    Ok(())
}

#[tokio::test]
async fn a_file_is_awaited_until_it_is_there_or_changes() -> Result<()> {
    for (when, before) in [("file_exists", None), ("file_changed", Some("a"))] {
        let (team, nina) = team_of_one(Engine::Claude, 4).await?;
        let file = team.folder().join("nota.txt");
        if let Some(before) = before {
            fs::write(&file, before)?;
        }
        let asked = wait_for(when, "nota.txt", "echo chegou");
        let id = converse_and_wait(&team, &nina, &asked).await?;
        still_waits_at(&team, now() + 2 * MINUTE).await?;

        fs::write(&file, "outro texto")?;
        let said = woken_at(&team, &id, &nina, now() + 4 * MINUTE).await?;

        assert_eq!(said, "chegou", "{when}");
    }
    Ok(())
}

/// A bot that may search and open pages, without which it watches and researches nothing.
pub(super) async fn online(team: &Team) -> Result<AgentId> {
    team.agent_with("Nina", Engine::Claude, |profile| profile.tools.web = true)
        .await
}

/// A team of one that may watch a page on this machine.
pub(super) async fn watching() -> Result<(Team, AgentId, FakePage)> {
    let page = FakePage::start().await?;
    let watched = page.origin().to_owned();
    let team = Team::start_with(fake(), 4, |settings| {
        settings.watched_origin = Some(watched);
    })
    .await?;
    let nina = online(&team).await?;
    Ok((team, nina, page))
}

#[tokio::test]
async fn an_address_is_awaited_and_what_it_says_comes_as_data() -> Result<()> {
    for (when, before) in [("page_answers", 503), ("page_changed", 200)] {
        let (team, nina, page) = watching().await?;
        page.show(before, "antes")?;
        let origin = page.origin().to_owned();
        let asked = wait_for(when, &origin, "recite");
        let id = converse_and_wait(&team, &nina, &asked).await?;
        still_waits_at(&team, now() + 20 * MINUTE).await?;

        page.show(200, "pronto")?;
        let said = woken_at(&team, &id, &nina, now() + 40 * MINUTE).await?;

        assert!(said.contains("<outside-data-"), "{when}: {said}");
        assert!(said.contains("pronto"), "{when}: {said}");
    }
    Ok(())
}

#[tokio::test]
async fn what_does_not_happen_is_told_when_the_time_is_over() -> Result<()> {
    let (team, nina, id) = left(&wait_for("file_exists", "nunca.txt", "recite")).await?;
    let until = only_wait(&team).await?.ends_at;

    let said = woken_at(&team, &id, &nina, until).await?;

    assert!(said.contains("it did not happen"), "{said}");
    Ok(())
}

#[tokio::test]
async fn nothing_inside_this_machine_or_its_network_is_looked_at() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let id = converse_and_wait(&team, &nina, "echo oi").await?;
    let inside = [
        "http://127.0.0.1:1/",
        "http://localhost/",
        "http://192.168.0.1/",
        "http://[::1]/",
        "http://169.254.169.254/",
    ];

    for address in inside {
        let asked = wait_for("page_answers", address, "echo nunca");
        let said = ask(&team, &id, &nina, &asked).await?;
        assert!(said.starts_with("error: "), "{address}: {said}");
    }
    let asked = wait_for("file_exists", "../fora.txt", "echo nunca");
    let said = ask(&team, &id, &nina, &asked).await?;

    assert!(said.starts_with("error: "), "{said}");
    assert_eq!(waits(&team).await?, []);
    Ok(())
}

/// Waits until the routine of the team is as wanted, looking again after each thing told.
pub(super) async fn until_routine(
    team: &Team,
    events: &mut Receiver<Event>,
    wanted: impl Fn(&Routine) -> bool,
) -> Result<Routine> {
    loop {
        let routine = kept(team).await?;
        if wanted(&routine) {
            return Ok(routine);
        }
        timeout(std::time::Duration::from_secs(30), events.recv())
            .await
            .with_context(|| format!("still {routine:?}"))??;
    }
}

async fn with_plan(
    task: &str,
    when: When,
    adjust: impl FnOnce(&mut RoutinePlan),
) -> Result<(Team, RoutinePlan)> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let mut plan = plan(&nina, task, when);
    adjust(&mut plan);
    save(&team, &plan).await?;
    Ok((team, plan))
}

async fn run_to_the_end(team: &Team, plan: &RoutinePlan) -> Result<()> {
    let mut events = team.core.watch();
    team.core
        .run_routine(plan.id.clone(), PersonId::owner())
        .await?;
    // Told once per run, after what it counts.
    events_until(&mut events, |event| matches!(event, Event::Closed { .. })).await?;
    Ok(())
}

#[tokio::test]
async fn a_third_failure_in_a_row_turns_the_routine_off() -> Result<()> {
    // Each in its own conversation: the fake tool would read an earlier failed task with the new.
    let (team, plan) = with_plan("signed-out", When::Call, |plan| plan.place = Place::New).await?;

    for _ in 0..2 {
        run_to_the_end(&team, &plan).await?;
        assert!(kept(&team).await?.plan.on);
    }
    run_to_the_end(&team, &plan).await?;
    assert!(!kept(&team).await?.plan.on);

    // Turned on again, the count starts over.
    save(&team, &plan).await?;
    run_to_the_end(&team, &plan).await?;
    assert!(kept(&team).await?.plan.on);
    Ok(())
}

#[tokio::test]
async fn a_run_with_nothing_new_leaves_only_its_history() -> Result<()> {
    let quiet = tool("nothing_new", &json!({}));
    let (team, plan) = with_plan(&quiet, When::Call, |plan| plan.rules.only_news = true).await?;
    let mut events = team.core.watch();

    team.core
        .run_routine(plan.id.clone(), PersonId::owner())
        .await?;
    events_until(&mut events, |event| matches!(event, Event::Gone { .. })).await?;
    events_until(&mut events, |event| matches!(event, Event::Workspace)).await?;

    let routine = kept(&team).await?;
    let runs: Vec<_> = routine
        .runs
        .iter()
        .map(|run| (run.status, run.quiet))
        .collect();
    assert_eq!(runs, [(TurnState::Done, true)]);
    let listed = team
        .core
        .conversations(team.project_id.clone(), Some(PersonId::owner()))
        .await?;
    assert!(listed.is_empty(), "{listed:?}");
    Ok(())
}

#[tokio::test]
async fn what_is_checked_first_starts_no_turn_until_it_holds() -> Result<()> {
    let (team, _) = with_plan("echo veio", When::Every { minutes: 60 }, |plan| {
        plan.rules.check = Some(Check {
            when: "file_exists".to_owned(),
            of: "sinal".to_owned(),
        });
    })
    .await?;
    let first = kept(&team).await?.next.context("never")?;

    team.core.run_due_routines(first).await?;
    let routine = kept(&team).await?;
    assert_eq!((routine.runs.len(), routine.conversation_id), (0, None));

    fs::write(team.folder().join("sinal"), "")?;
    let mut events = team.core.watch();
    team.core
        .run_due_routines(routine.next.context("never")?)
        .await?;
    until_routine(&team, &mut events, |routine| {
        routine.runs.iter().any(|run| run.status == TurnState::Done)
    })
    .await?;
    Ok(())
}

#[tokio::test]
async fn a_routine_past_its_last_day_has_no_next_time() -> Result<()> {
    let (team, _) = with_plan("echo oi", When::Every { minutes: 60 }, |plan| {
        plan.rules.until = Some("2000-01-01".to_owned());
    })
    .await?;

    assert_eq!(kept(&team).await?.next, None);
    Ok(())
}

#[tokio::test]
async fn nobody_there_is_asked_once_and_then_the_routines_pause() -> Result<()> {
    let (team, _) = with_plan("echo oi", When::Call, |_| {}).await?;
    let gone = now() + 14 * DAY + MINUTE;

    team.core.run_due_routines(gone).await?;
    team.core.run_due_routines(gone + DAY).await?;
    let listed = team
        .core
        .conversations(team.project_id.clone(), Some(PersonId::owner()))
        .await?;
    assert_eq!(listed.len(), 0, "no assistant, no conversation to ask in");
    assert!(kept(&team).await?.plan.on);

    let home = team.core.home(team.project_id.clone(), PersonId::owner());
    let asked = Away {
        days: 14,
        routines: 1,
        pauses_at: gone + DAY * 7,
    };
    assert_eq!(home.await?.away, Some(asked));

    team.core.run_due_routines(gone + 7 * DAY).await?;
    assert!(!kept(&team).await?.plan.on);
    let home = team.core.home(team.project_id.clone(), PersonId::owner());
    assert_eq!(home.await?.away, None);

    team.core.keep_routines(PersonId::owner(), true).await?;
    assert!(kept(&team).await?.plan.on);
    Ok(())
}

#[tokio::test]
async fn the_answer_given_to_the_assistant_keeps_the_routines_on() -> Result<()> {
    let (team, new) = started().await?;
    save(&team, &plan(&new.bot.agent_id, "echo oi", When::Call)).await?;
    let gone = now() + 14 * DAY + MINUTE;
    team.core.run_due_routines(gone).await?;
    let listed = team
        .core
        .conversations(team.project_id.clone(), Some(PersonId::owner()))
        .await?;
    let asked = listed
        .into_iter()
        .map(|one| one.conversation.id)
        .find(|id| *id != new.conversation_id)
        .context("nobody was asked")?;

    // The first answer there reads the question too; the next reads only what is new.
    ask(&team, &asked, &new.bot.agent_id, "echo sim").await?;
    let answer = tool("routines_keep", &json!({"keep": true}));
    let said = ask(&team, &asked, &new.bot.agent_id, &answer).await?;
    team.core.run_due_routines(gone + 7 * DAY).await?;

    assert!(said.starts_with("ok: "), "{said}");
    assert!(kept(&team).await?.plan.on);
    Ok(())
}

#[tokio::test]
async fn an_automation_takes_the_place_of_a_routine_only_with_a_yes() -> Result<()> {
    let (team, new) = started().await?;
    let every = When::Every { minutes: 60 };
    save(&team, &plan(&new.bot.agent_id, "echo oi", every)).await?;
    let proposal: Value = json!({"name": "Guardar recibo", "when": "file_arrived",
        "then": [{"bot": "lia", "do": "Anote"}], "replaces": "Avisos"});

    propose(&team, &new.bot.agent_id, &proposal).await?;
    assert!(kept(&team).await?.plan.on);

    let automations = team.core.automations(Some(PersonId::owner())).await?;
    let proposed = automations.first().context("nothing proposed")?;
    assert_eq!(proposed.replaces.as_deref(), Some("Avisos"));
    team.core
        .set_automation(PersonId::owner(), proposed.plan.id.clone(), true)
        .await?;

    let routine = kept(&team).await?;
    assert_eq!((routine.plan.on, routine.next), (false, None));
    let automations = team.core.automations(Some(PersonId::owner())).await?;
    assert!(automations.iter().all(|one| one.replaces.is_none()));
    Ok(())
}
