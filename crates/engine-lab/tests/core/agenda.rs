//! A routine of several hours, what it does while the run before is still going, who called its
//! address, the calendar of the routines and the folders of a person.

use anarchy_core::{Proof, RoutineEntryKind, Span};
use anarchy_store::{
    CallOutcome, FolderChange, FolderId, Listing, Missing, Overlap, Period, PersonId, RoutineId,
    RoutinePlan, RoutineRun, TurnState, When,
};
use anyhow::Context;
use jiff::{Timestamp, ToSpan, ZonedDateTime, civil::Weekday, tz::TimeZone};

use super::{
    automations,
    flows::step,
    routines::{kept, plan, save},
    waits::until_routine,
    *,
};

const MINUTE: i64 = 60 * 1000;
const HOUR: i64 = 60 * MINUTE;
const ZONE: &str = "America/Sao_Paulo";

fn at(times: &[&str]) -> When {
    let (first, also) = times.split_first().unwrap_or((&"07:00", &[]));
    When::Clock {
        days: vec![1, 2, 3, 4, 5, 6, 7],
        at: (*first).to_owned(),
        month_day: None,
        month: None,
        also: also.iter().map(|time| (*time).to_owned()).collect(),
    }
}

/// A team of one with one routine at these hours, and the next of its times.
async fn with_hours(
    task: &str,
    hours: &[&str],
    overlap: Option<Overlap>,
) -> Result<(Team, AgentId, RoutinePlan, i64)> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let mut one = plan(&nina, task, at(hours));
    one.rules.overlap = overlap;
    save(&team, &one).await?;
    let next = kept(&team).await?.next.context("never")?;
    Ok((team, nina, one, next))
}

async fn due(team: &Team, at: i64) -> Result<Vec<RoutineRun>> {
    team.core.run_due_routines(at).await?;
    Ok(kept(team).await?.runs)
}

/// The time of the clock after the one that just came.
async fn following(team: &Team) -> Result<i64> {
    kept(team).await?.next.context("never")
}

/// Stops the run that is going and waits until it has ended.
async fn stop(team: &Team, agent: &AgentId, run: &RoutineRun) -> Result<()> {
    let mut events = team.core.watch();
    let conversation = run.conversation_id.clone();
    team.core.stop(conversation, agent.clone()).await?;
    let ended = run.message_id.clone();
    until_routine(team, &mut events, |routine| {
        let stopped =
            |one: &RoutineRun| one.message_id == ended && one.status == TurnState::Stopped;
        routine.runs.iter().any(stopped)
    })
    .await?;
    Ok(())
}

#[tokio::test]
async fn each_of_several_hours_runs_once() -> Result<()> {
    let (team, _, _, first) = with_hours("echo oi", &["07:00", "19:00", "07:00"], None).await?;
    let mut events = team.core.watch();

    for count in 1..=3 {
        let next = following(&team).await?;
        team.core.run_due_routines(next).await?;
        until_routine(&team, &mut events, |routine| {
            let done = |run: &RoutineRun| run.status == TurnState::Done;
            routine.runs.len() == count && routine.runs.iter().all(done)
        })
        .await?;
    }

    // One of each day twice, however often an hour was said.
    assert_eq!(following(&team).await?, first + 36 * HOUR);
    Ok(())
}

/// Begins a run and reaches the next time while it is going: no second run begins. Gives what is
/// going and that next time.
async fn find_it_busy(team: &Team, first: i64) -> Result<(Vec<RoutineRun>, i64)> {
    let runs = due(team, first).await?;
    let second = following(team).await?;
    assert_eq!(due(team, second).await?.len(), 1);
    Ok((runs, second))
}

#[tokio::test]
async fn a_time_that_finds_it_busy_waits_for_its_turn() -> Result<()> {
    let (team, nina, _, first) = with_hours("slow", &["07:00", "08:00"], None).await?;

    let (runs, second) = find_it_busy(&team, first).await?;
    assert!(following(&team).await? > second);

    // Nothing else is due until tomorrow: the end of the run is what begins the one that waited.
    let mut events = team.core.watch();
    stop(&team, &nina, runs.first().context("no run")?).await?;
    until_routine(&team, &mut events, |routine| routine.runs.len() == 2).await?;
    Ok(())
}

#[tokio::test]
async fn a_time_that_finds_it_busy_may_be_skipped() -> Result<()> {
    let skip = Some(Overlap::Skip);
    let (team, nina, _, first) = with_hours("slow", &["07:00", "08:00"], skip).await?;

    let (runs, second) = find_it_busy(&team, first).await?;
    let routine = kept(&team).await?;
    assert!(routine.skipped_busy && routine.skipped_at.is_some());

    stop(&team, &nina, runs.first().context("no run")?).await?;
    assert_eq!(due(&team, second + MINUTE).await?.len(), 1);
    Ok(())
}

#[tokio::test]
async fn together_there_are_two_at_most() -> Result<()> {
    let together = Some(Overlap::Together);
    let hours = ["07:00", "08:00", "09:00"];
    let (team, _, _, first) = with_hours("slow", &hours, together).await?;

    due(&team, first).await?;
    let runs = due(&team, following(&team).await?).await?;
    let [second, earlier] = runs.as_slice() else {
        bail!("{runs:?}");
    };
    assert_ne!(second.conversation_id, earlier.conversation_id);
    // The conversation of the routine stays the one it had.
    let own = kept(&team).await?.conversation_id;
    assert_eq!(own.as_ref(), Some(&earlier.conversation_id));
    assert_eq!(due(&team, following(&team).await?).await?.len(), 2);
    Ok(())
}

#[tokio::test]
async fn who_called_is_noted_and_never_what_came() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let one = plan(&nina, "slow", When::Call);
    save(&team, &one).await?;
    let id = one.id.clone();
    let core = &team.core;
    let secret = core.new_call_secret(id.clone(), PersonId::owner()).await?;
    let call = async |proof: &str, delivery: &str| {
        let proof = Proof::Secret(proof);
        core.call(Some(id.clone()), proof, b"private", Some(delivery))
            .await
    };

    call(secret.expose(), "um").await?;
    call(secret.expose(), "um").await?;
    let wrong = call("not it", "dois").await;
    assert!(matches!(wrong, Err(CoreError::Denied)), "{wrong:?}");
    let busy = call(secret.expose(), secret.expose()).await;
    assert!(matches!(busy, Err(CoreError::Busy)), "{busy:?}");
    core.called_without_proof(id.clone()).await?;
    core.called_without_proof(RoutineId::random()).await?;

    let calls = core.routine_calls(id.clone()).await?;
    let outcomes: Vec<CallOutcome> = calls.iter().map(|call| call.outcome).collect();
    let expected = [
        CallOutcome::NoProof,
        CallOutcome::Busy,
        CallOutcome::WrongSecret,
        CallOutcome::Repeated,
        CallOutcome::Ran,
    ];
    assert_eq!(outcomes, expected);
    let told: Vec<&str> = calls.iter().filter_map(|c| c.delivery.as_deref()).collect();
    assert_eq!(told, ["um", "um"]);
    Ok(())
}

/// The day of a moment in the zone of the routines, `ahead` days on.
fn day(at: i64, ahead: i64) -> Result<String> {
    let zone = TimeZone::get(ZONE)?;
    let at = Timestamp::from_millisecond(at + ahead * 24 * HOUR)?;
    Ok(at.to_zoned_datetime(zone).date().to_string())
}

fn span(first: &str, days: u32) -> Span {
    Span {
        first: first.to_owned(),
        days,
        chosen: first.to_owned(),
        zone: ZONE.to_owned(),
    }
}

#[tokio::test]
async fn the_calendar_tells_the_times_the_clock_runs() -> Result<()> {
    let (team, nina, one, next) = with_hours("echo oi", &["07:00", "19:00"], None).await?;
    let calendar = async |days: Span| {
        let project = team.project_id.clone();
        team.core
            .routine_calendar(project, PersonId::owner(), days, next - MINUTE)
            .await
    };

    let week = calendar(span(&day(next, 0)?, 7)).await?;
    assert_eq!(week.days.len(), 7);
    assert!(week.days.iter().all(|day| day.agent_ids == [nina.clone()]));
    let first = week.entries.first().context("nothing to come")?;
    assert_eq!((first.at, first.status), (next, None));
    assert_eq!(first.id, one.id.to_string());

    // A day gone by with nothing that ran has nothing on it.
    let gone = calendar(span(&day(next, -10)?, 2)).await?;
    assert!(gone.days.iter().all(|day| day.agent_ids.is_empty()));
    assert!(gone.entries.is_empty());

    let too_many = calendar(span(&day(next, 0)?, 63)).await;
    assert!(
        matches!(too_many, Err(CoreError::Invalid(_))),
        "{too_many:?}"
    );
    Ok(())
}

#[tokio::test]
async fn folders_are_of_one_person_and_let_go_of_what_is_removed() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let one = plan(&nina, "echo oi", When::Call);
    let two = plan(&nina, "echo oi", When::Call);
    save(&team, &one).await?;
    save(&team, &two).await?;
    let owner = PersonId::owner();
    let folder = FolderId::random();
    let arrange = async |change: FolderChange| {
        team.core
            .arrange_folders(owner.clone(), Listing::Routines, change)
            .await
    };
    let file = |item: &RoutineId, before: Option<&RoutineId>| FolderChange::File {
        item: item.to_string(),
        folder: Some(folder.clone()),
        before: before.map(ToString::to_string),
    };
    let held = async || {
        let folders = team.core.list_folders(owner.clone(), Listing::Routines);
        Ok::<_, CoreError>(
            folders
                .await?
                .into_iter()
                .map(|one| one.items)
                .collect::<Vec<_>>(),
        )
    };

    let name = "Casa".to_owned();
    arrange(FolderChange::Save {
        id: folder.clone(),
        name,
    })
    .await?;
    arrange(file(&one.id, None)).await?;
    arrange(file(&two.id, Some(&one.id))).await?;
    arrange(file(&RoutineId::random(), None)).await?;
    assert_eq!(held().await?, [[two.id.to_string(), one.id.to_string()]]);
    let others = team.core.list_folders(owner.clone(), Listing::Automations);
    assert!(others.await?.is_empty());

    team.core
        .remove_routine(two.id.clone(), owner.clone())
        .await?;
    assert_eq!(held().await?, [[one.id.to_string()]]);
    arrange(FolderChange::Remove { id: folder.clone() }).await?;
    assert!(held().await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn a_routine_takes_twelve_hours_at_most() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let hours: Vec<String> = (0..13).map(|hour| format!("{hour:02}:00")).collect();
    let mut hours: Vec<&str> = hours.iter().map(String::as_str).collect();
    let save_with = async |times: &[&str]| {
        let one = plan(&nina, "echo oi", at(times));
        let project = team.project_id.clone();
        team.core
            .save_routine(project, one, PersonId::owner())
            .await
    };

    let refused = save_with(&hours).await;
    assert!(matches!(refused, Err(CoreError::Invalid(_))), "{refused:?}");
    // A repeated one does not count.
    hours.pop();
    hours.push("00:00");
    save_with(&hours).await?;
    Ok(())
}

#[tokio::test]
async fn a_routine_that_comes_back_returns_to_its_folder_and_waits_for_nothing() -> Result<()> {
    let (team, nina, one, first) = with_hours("slow", &["07:00", "08:00"], None).await?;
    let owner = PersonId::owner();
    let folder = FolderId::random();
    team.core
        .new_call_secret(one.id.clone(), owner.clone())
        .await?;
    team.core.called_without_proof(one.id.clone()).await?;
    let change = FolderChange::Save {
        id: folder.clone(),
        name: "Casa".to_owned(),
    };
    team.core
        .arrange_folders(owner.clone(), Listing::Routines, change)
        .await?;
    let change = FolderChange::File {
        item: one.id.to_string(),
        folder: Some(folder.clone()),
        before: None,
    };
    team.core
        .arrange_folders(owner.clone(), Listing::Routines, change)
        .await?;
    // A time is left waiting for the run that is going.
    let (_, second) = find_it_busy(&team, first).await?;
    let held = async || {
        let folders = team.core.list_folders(owner.clone(), Listing::Routines);
        Ok::<_, CoreError>(
            folders
                .await?
                .into_iter()
                .map(|one| one.items)
                .collect::<Vec<_>>(),
        )
    };
    let remove_and_bring_back = async || -> Result<()> {
        team.core
            .remove_routine(one.id.clone(), owner.clone())
            .await?;
        let entry = one.id.to_string().parse()?;
        team.core.restore_from_bin(owner.clone(), entry).await?;
        Ok(())
    };

    remove_and_bring_back().await?;
    assert_eq!(held().await?, [[one.id.to_string()]]);
    assert_eq!(team.core.routine_calls(one.id.clone()).await?.len(), 1);
    // The time that waited does not come back with it: the end of the run begins nothing.
    let going = kept(&team).await?.runs;
    stop(&team, &nina, going.first().context("no run")?).await?;
    assert_eq!(due(&team, second + MINUTE).await?.len(), going.len());

    // With the folder gone meanwhile, it comes back out of any.
    team.core
        .remove_routine(one.id.clone(), owner.clone())
        .await?;
    let gone = FolderChange::Remove { id: folder.clone() };
    team.core
        .arrange_folders(owner.clone(), Listing::Routines, gone)
        .await?;
    let entry = one.id.to_string().parse()?;
    team.core.restore_from_bin(owner.clone(), entry).await?;
    assert!(held().await?.is_empty());
    assert_eq!(kept(&team).await?.plan.id, one.id);
    Ok(())
}

#[tokio::test]
async fn an_automation_waited_for_by_a_day_is_on_that_day_of_the_calendar() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let mut waited = automations::plan("file_arrived", vec![step(&nina, "echo oi")]);
    waited.missing = Some(Missing {
        every: Period::Week,
        day: 3,
        hour: None,
    });
    automations::save(&team, &waited).await?;
    let now = ZonedDateTime::now().with_time_zone(TimeZone::UTC);
    let mut wednesday = now.date();
    while wednesday.weekday() != Weekday::Wednesday {
        wednesday = wednesday.checked_add(1.days())?;
    }
    let chosen = wednesday.to_string();
    let days = Span {
        first: chosen.clone(),
        days: 1,
        chosen,
        zone: "UTC".to_owned(),
    };

    let project = team.project_id.clone();
    let at = now.timestamp().as_millisecond();
    let shown = team
        .core
        .routine_calendar(project, PersonId::owner(), days, at)
        .await?;

    assert!(shown.days.iter().all(|day| day.agent_ids == [nina.clone()]));
    let told = shown.entries.first().context("not on the calendar")?;
    let time = Timestamp::from_millisecond(told.at)?.to_zoned_datetime(TimeZone::UTC);
    assert_eq!(told.kind, RoutineEntryKind::Automation);
    assert_eq!(told.id, waited.id.to_string());
    // The whole of the day is waited: it is told on that day, not at the next one's midnight.
    assert_eq!(
        (time.date(), time.hour(), time.minute()),
        (wednesday, 23, 59)
    );
    Ok(())
}
