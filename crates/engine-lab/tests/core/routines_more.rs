//! What a routine does with a run the server lost, how often it may run, who does it and what it
//! remembers; a flow that waits and a conversation that goes quiet.

use anarchy_store::{FlowId, Missed, OnFail, PersonId, Rules, TurnState, When};
use anyhow::Context;
use jiff::Timestamp;

use super::{
    automations::{self, done},
    flows::{self, step},
    routines::{kept, plan, run_and_wait, save},
    waits::until_routine,
    *,
};

const MINUTE: i64 = 60 * 1000;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

fn daily(at: &str) -> When {
    When::Clock {
        days: vec![1, 2, 3, 4, 5, 6, 7],
        at: at.to_owned(),
        month_day: None,
        month: None,
        also: Vec::new(),
    }
}

#[tokio::test]
async fn after_three_days_off_each_of_twenty_routines_does_as_it_says() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let choices = [
        (None, 1),
        (Some(Missed::Always), 1),
        (Some(Missed::Recent), 0),
        (Some(Missed::Skip), 0),
    ];
    let mut saved = Vec::new();
    for (number, (missed, runs)) in choices.iter().cycle().take(20).enumerate() {
        let mut one = plan(&nina, "echo oi", daily("07:00"));
        one.name = format!("Rotina {number}");
        one.rules.missed = *missed;
        save(&team, &one).await?;
        saved.push((one.id, *runs));
    }
    let routines = || {
        team.core
            .routines(team.project_id.clone(), Some(PersonId::owner()))
    };
    let first = routines().await?.first().and_then(|one| one.next);
    // Back three hours after the time of the third day.
    let back = first.context("never")? + 2 * DAY + 3 * HOUR;

    team.core.run_due_routines(back).await?;
    team.core.run_due_routines(back + MINUTE).await?;

    let listed = routines().await?;
    for (id, runs) in saved {
        let routine = listed.iter().find(|one| one.plan.id == id);
        let routine = routine.context("a routine is gone")?;
        assert_eq!(routine.runs.len(), runs, "{:?}", routine.plan.rules.missed);
        assert!(routine.next > Some(back));
    }
    Ok(())
}

#[tokio::test]
async fn no_more_runs_a_day_than_it_may_make_by_itself() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let mut one = plan(&nina, "echo oi", When::every(60));
    one.rules.per_day = Some(1);
    save(&team, &one).await?;
    let mut events = team.core.watch();

    team.core
        .run_due_routines(kept(&team).await?.next.context("never")?)
        .await?;
    let routine = until_routine(&team, &mut events, |routine| {
        routine.runs.iter().any(|run| run.status == TurnState::Done)
    })
    .await?;
    assert_eq!(routine.skipped_at, None);
    team.core
        .run_due_routines(routine.next.context("never")?)
        .await?;

    let routine = kept(&team).await?;
    assert_eq!(routine.runs.len(), 1);
    let skipped = routine.skipped_at.context("not noted")?;
    // Noted once a day: the next one over does not move it.
    team.core
        .run_due_routines(routine.next.context("never")?)
        .await?;
    assert_eq!(kept(&team).await?.skipped_at, Some(skipped));
    // By hand it runs all the same.
    run_and_wait(&team, &one).await?;
    assert_eq!(kept(&team).await?.runs.len(), 2);
    Ok(())
}

#[tokio::test]
async fn each_of_several_bots_answers_in_its_own_conversation() -> Result<()> {
    let team = Team::start(fake(), 4).await?;
    let nina = team.agent("Nina", Engine::Claude).await?;
    let own = team.folder().join("own");
    fs::create_dir(&own)?;
    let folder = own.to_str().context("a folder without a name")?.to_owned();
    let ivo = team
        .agent_with("Ivo", Engine::Claude, |profile| {
            profile.folder = Some(folder);
        })
        .await?;
    let mut one = plan(&nina, "echo oi", When::Call);
    one.rules.also = vec![ivo.clone()];
    save(&team, &one).await?;

    // One that cannot do it does not stop the other. Before it ever worked there: Windows keeps
    // a folder that a program is in.
    fs::remove_dir(&own)?;
    run_and_wait(&team, &one).await?;
    let routine = kept(&team).await?;
    assert!(routine.plan.on);
    assert_eq!(routine.runs.len(), 1);
    assert_eq!(routine.runs[0].agent_id, Some(nina));

    fs::create_dir(&own)?;
    let mut events = team.core.watch();
    team.core
        .run_routine(one.id.clone(), PersonId::owner())
        .await?;
    let routine = until_routine(&team, &mut events, |routine| {
        let done = |run: &&anarchy_store::RoutineRun| run.status == TurnState::Done;
        routine.runs.iter().filter(done).count() == 3
    })
    .await?;

    let [first, second, _] = routine.runs.as_slice() else {
        bail!("{:?}", routine.runs);
    };
    assert_ne!(first.conversation_id, second.conversation_id);
    assert_ne!(first.agent_id, second.agent_id);
    Ok(())
}

#[tokio::test]
async fn a_routine_that_remembers_is_told_what_it_said_before() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    // The fake tool answers this with all that ends what it was asked, from the time on.
    let mut one = plan(&nina, "day", When::Call);
    one.rules = Rules {
        only_news: true,
        remember: true,
        ..Rules::default()
    };
    save(&team, &one).await?;

    let id = run_and_wait(&team, &one).await?;
    let first = last_text(&team, &id).await?;
    run_and_wait(&team, &one).await?;
    let second = last_text(&team, &id).await?;

    let marker = "What you told the last time";
    assert!(!first.contains(marker), "{first}");
    assert!(second.contains(marker), "{second}");
    Ok(())
}

#[tokio::test]
async fn a_flow_that_waits_is_begun_by_hand_only() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let flow = FlowId::random();
    flows::save(
        &team,
        &flow,
        vec![step(&nina, "echo oi")],
        OnFail::default(),
    )
    .await?;
    let mut one = plan(&nina, "Publique", When::every(60));
    one.flow_id = Some(flow.clone());
    save(&team, &one).await?;
    team.core.pause_flow(flow.clone(), true).await?;

    let due = kept(&team).await?.next.context("never")?;
    team.core.run_due_routines(due).await?;

    let routine = kept(&team).await?;
    assert!(routine.flow_paused);
    assert_eq!(routine.runs.len(), 0);
    assert!(routine.next > Some(due));
    team.core
        .run_routine(one.id.clone(), PersonId::owner())
        .await?;
    assert_eq!(kept(&team).await?.runs.len(), 1);
    team.core.pause_flow(flow, false).await?;
    assert!(!kept(&team).await?.flow_paused);
    Ok(())
}

#[tokio::test]
async fn a_conversation_gone_quiet_sets_an_automation_off_once() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let plan = automations::with(
        automations::plan("quiet", vec![step(&nina, "echo vi")]),
        "after",
        "60",
    );
    automations::save(&team, &plan).await?;
    let mut events = team.core.watch();
    converse_and_wait(&team, &nina, "echo oi").await?;
    let spoken = Timestamp::now().as_millisecond();

    team.core.run_automations(spoken + 30 * MINUTE).await?;
    assert_eq!(automations::kept(&team, &plan.id).await?.runs.len(), 0);
    team.core.run_automations(spoken + 61 * MINUTE).await?;
    done(&team, &mut events, &plan.id).await?;
    // What it left in its own conversation is nobody speaking.
    team.core.run_automations(spoken + 3 * HOUR).await?;

    let automation = automations::kept(&team, &plan.id).await?;
    assert_eq!((automation.times, automation.runs.len()), (1, 1));
    Ok(())
}
