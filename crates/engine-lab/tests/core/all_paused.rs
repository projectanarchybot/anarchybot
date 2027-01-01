//! Every bot paused at once: nothing begins, what arrives waits, and going on brings no flood.

use std::time::Duration;

use anarchy_store::{BrowserId, PersonId, When};
use rusqlite::Connection;
use tokio::time::{sleep, timeout};

use super::{
    automations::{self, done, note, task},
    calls::{caller, voiced_with},
    flows::step,
    routines::{kept, with_routine},
    *,
};

const PATIENCE: Duration = Duration::from_secs(20);
const HOUR: i64 = 60 * 60 * 1000;
/// Two hundred answers of the fake tool, on the slowest of the runners.
const MANY_ANSWERS: Duration = Duration::from_secs(5 * 60);

async fn pause_all(team: &Team) -> Result<()> {
    Ok(team.core.pause_all().await?)
}

async fn resume_all(team: &Team) -> Result<()> {
    Ok(team.core.resume_all().await?)
}

/// A conversation the bot already answered in.
async fn greeted(team: &Team, nina: &AgentId) -> Result<ConversationId> {
    let mut events = team.core.watch();
    let id = team.converse(&[nina], "echo oi").await?;
    until_done(&mut events, &id, nina).await?;
    Ok(id)
}

fn is_in_line(state: &ActivityState) -> bool {
    matches!(state, ActivityState::Queued { .. })
}

/// Waits until nothing of a conversation is left to do, and returns how many messages it has.
async fn answered(team: &Team, id: &ConversationId) -> Result<usize> {
    loop {
        let opened = open(team, id).await?;
        if opened.activities.is_empty() {
            return Ok(opened.latest.messages.len());
        }
        sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test]
async fn pausing_all_stops_what_runs_and_it_goes_on_after() -> Result<()> {
    let (team, nina, ivo) = team_of_two(4).await?;
    let (mut events, first) = busy(&team, &nina).await?;
    // One watcher each: waiting for one would read past what is said of the other.
    let (mut others, second) = busy(&team, &ivo).await?;

    pause_all(&team).await?;
    assert!(team.core.bots_paused());
    until_state(&mut events, &first, &nina, is_in_line).await?;
    until_state(&mut others, &second, &ivo, is_in_line).await?;

    resume_all(&team).await?;
    assert!(!team.core.bots_paused());
    // As with the pause of one bot, what was already written stays and the rest comes after it.
    for id in [&first, &second] {
        assert_eq!(timeout(PATIENCE, answered(&team, id)).await??, 3);
        let cut = &messages(&team, id).await?[1].text;
        assert!(cut.starts_with('.'), "{cut}");
    }
    Ok(())
}

#[tokio::test]
async fn what_arrives_while_all_are_paused_waits_even_after_a_restart() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    pause_all(&team).await?;
    let id = team.converse(&[&nina], "echo depois").await?;

    let team = team.restart().await?;
    assert!(team.core.bots_paused(), "the restart let them go");
    assert_eq!(messages(&team, &id).await?.len(), 1);
    resume_all(&team).await?;

    assert_eq!(timeout(PATIENCE, answered(&team, &id)).await??, 2);
    assert_eq!(last_text(&team, &id).await?, "depois");
    Ok(())
}

#[tokio::test]
async fn two_hundred_messages_that_waited_are_all_answered() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    pause_all(&team).await?;
    let mut waiting = Vec::new();
    for _ in 0..200 {
        waiting.push(team.converse(&[&nina], "echo sim").await?);
    }

    resume_all(&team).await?;

    timeout(MANY_ANSWERS, async {
        for id in &waiting {
            assert_eq!(answered(&team, id).await?, 2);
        }
        anyhow::Ok(())
    })
    .await
    .context("some were not answered")?
}

#[tokio::test]
async fn a_routine_does_not_start_while_all_are_paused() -> Result<()> {
    let (team, ..) = with_routine("echo Hora certa.", When::every(240)).await?;
    let first = kept(&team).await?.next.context("never")?;

    pause_all(&team).await?;
    team.core.run_due_routines(first + HOUR).await?;
    assert!(kept(&team).await?.runs.is_empty());

    resume_all(&team).await?;
    team.core.run_due_routines(first + HOUR).await?;
    assert_eq!(kept(&team).await?.runs.len(), 1);
    Ok(())
}

/// The clock stops looking at routines while all are paused: going on has to wake it, or a
/// routine that came due meanwhile waits for whatever else wakes it.
#[tokio::test]
async fn going_on_wakes_the_clock_for_a_routine_that_came_due() -> Result<()> {
    let (team, ..) = with_routine("echo Hora certa.", When::every(240)).await?;
    pause_all(&team).await?;
    let due = "UPDATE routines SET next_at = 1";
    Connection::open(team.database())?.execute(due, [])?;

    resume_all(&team).await?;

    timeout(PATIENCE, async {
        while kept(&team).await?.runs.is_empty() {
            sleep(Duration::from_millis(50)).await;
        }
        anyhow::Ok(())
    })
    .await
    .context("the clock slept on")?
}

#[tokio::test]
async fn what_happened_meanwhile_is_one_run_of_an_automation() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let made = automations::plan("item_made", vec![step(&nina, "echo anotado")]);
    automations::save(&team, &made).await?;
    pause_all(&team).await?;
    for title in ["Comprar pão", "Ligar para Marina", "Pagar a luz"] {
        note(&team, task(title)).await?;
    }
    team.core.run_automations(i64::MAX / 2).await?;
    assert!(automations::kept(&team, &made.id).await?.runs.is_empty());

    let mut events = team.core.watch();
    resume_all(&team).await?;

    done(&team, &mut events, &made.id).await?;
    assert_eq!(automations::kept(&team, &made.id).await?.runs.len(), 1);
    Ok(())
}

#[tokio::test]
async fn a_question_apart_is_refused_while_all_are_paused() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let id = greeted(&team, &nina).await?;
    pause_all(&team).await?;

    let asked = team
        .core
        .ask_apart(PersonId::owner(), "q1".to_owned(), id, "e agora?")
        .await;

    assert!(matches!(asked, Err(CoreError::Paused)), "{asked:?}");
    Ok(())
}

#[tokio::test]
async fn nobody_calls_while_all_are_paused() -> Result<()> {
    let team = voiced_with(|_| {}).await?;
    let nina = team.agent("Nina", Engine::Claude).await?;
    let id = greeted(&team, &nina).await?;
    pause_all(&team).await?;

    let started = team.core.start_call(id, caller(&BrowserId::random())).await;

    assert!(matches!(started, Err(CoreError::Paused)));
    Ok(())
}
