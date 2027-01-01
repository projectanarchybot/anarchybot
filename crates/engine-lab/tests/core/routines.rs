//! What the team does without being asked.

use anarchy_core::Proof;
use anarchy_store::{
    OffReason, PersonId, Place, Routine, RoutineId, RoutineModel, RoutinePlan, Rules, TurnState,
    When,
};
use anyhow::Context;

use super::{waits::until_routine, *};

const HOUR: i64 = 60 * 60 * 1000;

pub(super) fn plan(agent: &AgentId, task: &str, when: When) -> RoutinePlan {
    RoutinePlan {
        id: RoutineId::random(),
        name: "Avisos".to_owned(),
        agent_id: agent.clone(),
        flow_id: None,
        task: task.to_owned(),
        on: true,
        when,
        zone: "America/Sao_Paulo".to_owned(),
        place: Place::Same,
        rules: Rules::default(),
    }
}

pub(super) async fn save(team: &Team, plan: &RoutinePlan) -> Result<()> {
    let project = team.project_id.clone();
    let core = &team.core;
    Ok(core
        .save_routine(project, plan.clone(), PersonId::owner())
        .await?)
}

pub(super) async fn kept(team: &Team) -> Result<Routine> {
    let mut routines = team
        .core
        .routines(team.project_id.clone(), Some(PersonId::owner()))
        .await?;
    routines.pop().context("no routine")
}

/// A team of one with one routine.
pub(super) async fn with_routine(task: &str, when: When) -> Result<(Team, AgentId, RoutinePlan)> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let plan = plan(&nina, task, when);
    save(&team, &plan).await?;
    Ok((team, nina, plan))
}

/// Runs the routine by hand, waits for the answer and returns where it was written.
pub(super) async fn run_and_wait(team: &Team, plan: &RoutinePlan) -> Result<ConversationId> {
    let mut events = team.core.watch();
    team.core
        .run_routine(plan.id.clone(), PersonId::owner())
        .await?;
    let id = kept(team)
        .await?
        .conversation_id
        .context("no conversation")?;
    until_done(&mut events, &id, &plan.agent_id).await?;
    Ok(id)
}

#[tokio::test]
async fn a_run_is_a_message_of_a_conversation() -> Result<()> {
    let (team, _, mut plan) = with_routine("echo Nada de novo.", When::Call).await?;

    let first = run_and_wait(&team, &plan).await?;
    let again = run_and_wait(&team, &plan).await?;

    assert_eq!(first, again);
    let messages = messages(&team, &first).await?;
    assert_eq!(messages.len(), 4);
    assert_eq!(messages[0].routine.as_deref(), Some("Avisos"));
    assert_eq!(messages[1].routine, None);
    let routine = kept(&team).await?;
    assert_eq!(routine.runs.len(), 2);
    assert_eq!(routine.runs[0].status, TurnState::Done);

    plan.place = Place::New;
    save(&team, &plan).await?;
    assert_ne!(run_and_wait(&team, &plan).await?, first);
    Ok(())
}

#[tokio::test]
async fn a_deleted_conversation_gives_way_to_another() -> Result<()> {
    let (team, _, plan) = with_routine("echo Nada de novo.", When::Call).await?;
    let first = run_and_wait(&team, &plan).await?;

    team.core
        .remove_conversation(first.clone(), PersonId::owner())
        .await?;

    let routine = kept(&team).await?;
    assert_eq!((routine.conversation_id, routine.runs.len()), (None, 0));
    assert_ne!(run_and_wait(&team, &plan).await?, first);
    Ok(())
}

#[tokio::test]
async fn never_two_of_the_same_at_once() -> Result<()> {
    let (team, _, plan) = with_routine("slow", When::Call).await?;
    team.core
        .run_routine(plan.id.clone(), PersonId::owner())
        .await?;

    let second = team
        .core
        .run_routine(plan.id.clone(), PersonId::owner())
        .await;

    assert!(matches!(second, Err(CoreError::Busy)), "{second:?}");
    assert_eq!(kept(&team).await?.runs.len(), 1);
    Ok(())
}

#[tokio::test]
async fn a_run_that_needs_permission_waits_for_the_person() -> Result<()> {
    let (team, nina, plan) = with_routine("use bash make", When::Call).await?;
    let mut events = team.core.watch();
    team.core
        .run_routine(plan.id.clone(), PersonId::owner())
        .await?;
    let id = kept(&team)
        .await?
        .conversation_id
        .context("no conversation")?;

    let waiting = |state: &ActivityState| matches!(state, ActivityState::Waiting { .. });
    until_state(&mut events, &id, &nina, waiting).await?;

    assert_eq!(kept(&team).await?.runs[0].status, TurnState::Waiting);
    Ok(())
}

#[tokio::test]
async fn the_clock_runs_what_is_due_and_lets_go_of_what_is_old() -> Result<()> {
    let every = When::every(240);
    let (team, nina, plan) = with_routine("echo Hora certa.", every).await?;
    let first = kept(&team).await?.next.context("never")?;

    let mut events = team.core.watch();
    team.core.run_due_routines(first).await?;
    let routine = kept(&team).await?;
    let id = routine.conversation_id.context("it did not run")?;
    until_done(&mut events, &id, &nina).await?;
    assert_eq!(routine.next, Some(first + 4 * HOUR));

    let daily = When::Clock {
        days: vec![1, 2, 3, 4, 5, 6, 7],
        at: "07:00".to_owned(),
        month_day: None,
        month: None,
        also: Vec::new(),
    };
    save(
        &team,
        &RoutinePlan {
            when: daily,
            ..plan
        },
    )
    .await?;
    let morning = kept(&team).await?.next.context("never")?;
    // The computer woke up too late for that morning.
    team.core.run_due_routines(morning + 7 * HOUR).await?;
    let routine = kept(&team).await?;
    assert_eq!(routine.runs.len(), 1);
    assert!(routine.next > Some(morning));
    Ok(())
}

#[tokio::test]
async fn a_routine_whose_agent_or_folder_is_gone_turns_itself_off() -> Result<()> {
    let team = Team::start(fake(), 4).await?;
    let own = team.folder().join("own");
    fs::create_dir(&own)?;
    let folder = own.to_str().context("a folder without a name")?.to_owned();
    let nina = team
        .agent_with("Nina", Engine::Claude, |profile| {
            profile.folder = Some(folder);
        })
        .await?;
    let plan = plan(&nina, "echo oi", When::every(60));
    save(&team, &plan).await?;

    fs::remove_dir(&own)?;
    let run = team
        .core
        .run_routine(plan.id.clone(), PersonId::owner())
        .await;

    assert!(matches!(run, Err(CoreError::Folder)), "{run:?}");
    let routine = kept(&team).await?;
    assert_eq!((routine.plan.on, routine.next), (false, None));
    assert_eq!(routine.off, Some(OffReason::Folder));

    save(&team, &plan).await?;
    assert_eq!(kept(&team).await?.off, None);
    team.core.remove_agent(nina, PersonId::owner()).await?;
    let routine = kept(&team).await?;
    assert_eq!(routine.off, Some(OffReason::Agent));
    assert!(!routine.plan.on);
    Ok(())
}

#[tokio::test]
async fn without_a_secret_no_call_gets_in() -> Result<()> {
    let team = Team::start(fake(), 4).await?;
    let nina = team.agent("Nina", Engine::Claude).await?;
    let plan = plan(&nina, "echo Chegou.", When::Call);
    save(&team, &plan).await?;
    let call = team
        .core
        .call(Some(plan.id.clone()), Proof::Secret("x"), b"", None)
        .await;
    assert!(matches!(call, Err(CoreError::Denied)), "{call:?}");
    let unknown = team.core.call(None, Proof::Secret("x"), b"", None).await;
    assert!(matches!(unknown, Err(CoreError::Denied)), "{unknown:?}");
    Ok(())
}

#[tokio::test]
async fn a_routine_follows_the_time_zone_a_person_picks() -> Result<()> {
    let morning = When::Clock {
        days: (1..=7).collect(),
        at: "08:00".to_owned(),
        month_day: None,
        month: None,
        also: Vec::new(),
    };
    let (team, _, _) = with_routine("echo oi", morning).await?;
    let before = kept(&team).await?.next.context("never")?;

    let zone = Some("Asia/Tokyo".to_owned());
    team.core.set_time_zone(PersonId::owner(), zone).await?;

    let routine = kept(&team).await?;
    assert_eq!(routine.plan.zone, "Asia/Tokyo");
    assert_ne!(routine.next.context("never")?, before);
    let unknown = Some("Lua/Base".to_owned());
    assert!(
        team.core
            .set_time_zone(PersonId::owner(), unknown)
            .await
            .is_err()
    );
    Ok(())
}

/// Runs the routine of a team now and returns how it answered, which for the imitated engine is
/// with what it was started with.
async fn ran_with(team: &Team, plan: &RoutinePlan) -> Result<String> {
    let mut events = team.core.watch();
    save(team, plan).await?;
    team.core
        .run_routine(plan.id.clone(), PersonId::owner())
        .await?;
    let routine = until_routine(team, &mut events, |routine| {
        routine
            .runs
            .first()
            .is_some_and(|run| run.status == TurnState::Done)
    })
    .await?;
    let conversation = routine.conversation_id.context("no conversation")?;
    last_text(team, &conversation).await
}

#[tokio::test]
async fn a_routine_with_a_model_of_its_own_runs_on_it_while_it_exists() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let mut plan = plan(&nina, "args", When::Call);
    plan.rules.model = Some(RoutineModel {
        engine: Engine::Claude,
        model: "haiku".to_owned(),
        effort: None,
    });

    let told = ran_with(&team, &plan).await?;
    assert!(told.contains("--model haiku"), "{told}");
    assert_eq!(kept(&team).await?.plan.rules.model, plan.rules.model);

    // One of a service that is no more, in a routine with a conversation of its own.
    team.core
        .remove_routine(plan.id.clone(), PersonId::owner())
        .await?;
    plan.id = RoutineId::random();
    plan.rules.model = Some(RoutineModel {
        engine: Engine::Codex,
        model: "@gone:some".to_owned(),
        effort: None,
    });
    let told = ran_with(&team, &plan).await?;
    assert!(told.contains("--model fake"), "{told}");
    Ok(())
}
