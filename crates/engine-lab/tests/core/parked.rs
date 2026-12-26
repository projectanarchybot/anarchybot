//! Only the step that depends on the person waits for them: what does not goes on, and the answer
//! takes the bot on from there, once.

use std::{io::Write, time::Instant};

use anarchy_core::ActivityState;
use anarchy_store::{Answer, Autonomy, Engine, PersonId, When};

use super::{
    permissions::{Asking, autonomy, short_wait, verdicts},
    routines::{plan, run_and_wait, save},
    *,
};

/// A bot that asked to run something, was left unanswered and ended what else it had to do.
async fn parked(engine: Engine, uses: &str) -> Result<(Asking, Approval)> {
    let mut asking = Asking::start(engine, uses, short_wait, autonomy(Autonomy::Ask)).await?;
    let request = asking.request().await?;
    asking.gave_up().await?;
    Ok((asking, request))
}

async fn open_requests(team: &Team) -> Result<usize> {
    Ok(team.core.requests(Some(PersonId::owner())).await?.len())
}

async fn said(asking: &Asking) -> Result<String> {
    Ok(verdicts(&last_text(&asking.team, &asking.id).await?))
}

#[tokio::test]
async fn one_step_waits_while_three_go_on() -> Result<()> {
    for engine in ENGINES {
        let uses = "use bash make ; write a.txt ; bash make ; bash ls ; bash git status";
        let (mut asking, request) = parked(engine, uses).await?;
        // What was asked is not asked again, and what needs nobody is done.
        assert_eq!(said(&asking).await?, "no yes no yes yes ", "{engine:?}");
        assert_eq!(open_requests(&asking.team).await?, 1, "{engine:?}");

        let began = Instant::now();
        asking
            .team
            .core
            .answer(request.id.clone(), Answer::Once)
            .await?;
        let is_working = |state: &ActivityState| matches!(state, ActivityState::Working { .. });
        until_state(&mut asking.events, &asking.id, &asking.nina, is_working).await?;
        let took = began.elapsed();
        // Straight to the stream, which the harness of the tests does not hold: read in the log.
        writeln!(std::io::stderr(), "from the answer to going on: {took:?}")?;
        assert_eq!(asking.done().await?, "yes ", "{engine:?}");

        // Answered twice, it goes on once: what is said after comes right after it.
        let before = messages(&asking.team, &asking.id).await?.len();
        asking.team.core.answer(request.id, Answer::Once).await?;
        let mut events = asking.team.core.watch();
        asking.team.send(&asking.id, "echo depois").await?;
        until_done(&mut events, &asking.id, &asking.nina).await?;
        let after = messages(&asking.team, &asking.id).await?.len();
        assert_eq!(after, before + 2, "{engine:?}");
    }
    Ok(())
}

#[tokio::test]
async fn what_comes_after_is_left_for_them_and_each_answer_is_heard() -> Result<()> {
    let uses = "use bash make ; bash make --two ; write a.txt";
    let (mut asking, first) = parked(Engine::Claude, uses).await?;
    assert_eq!(said(&asking).await?, "no no yes ");
    let waiting = asking.team.core.requests(Some(PersonId::owner())).await?;
    assert_eq!(waiting.len(), 2);

    asking
        .team
        .core
        .answer(first.id.clone(), Answer::Once)
        .await?;
    assert_eq!(asking.done().await?, "yes ");

    // The other still waits, and a no ends that step alone.
    let second = asking.team.core.requests(Some(PersonId::owner())).await?;
    let [second] = second.as_slice() else {
        bail!("{second:?}");
    };
    asking
        .team
        .core
        .answer(second.approval.id.clone(), Answer::Refuse)
        .await?;
    asking.done().await?;
    assert_eq!(open_requests(&asking.team).await?, 0);
    Ok(())
}

#[tokio::test]
async fn what_was_left_is_answered_after_a_restart() -> Result<()> {
    let (asking, request) = parked(Engine::Claude, "use bash make ; bash make --two").await?;
    let Asking { team, nina, id, .. } = asking;
    let team = team.restart().await?;
    assert_eq!(open_requests(&team).await?, 2);

    let mut events = team.core.watch();
    team.core.answer(request.id, Answer::Once).await?;
    until_done(&mut events, &id, &nina).await?;

    assert_eq!(verdicts(&last_text(&team, &id).await?), "yes ");
    assert_eq!(open_requests(&team).await?, 1);
    Ok(())
}

#[tokio::test]
async fn a_bot_that_waits_holds_neither_another_bot_nor_its_routines() -> Result<()> {
    let (asking, request) = parked(Engine::Claude, "use bash make").await?;
    let Asking { team, nina, id, .. } = asking;
    let tobias = team
        .agent_with("Tobias", Engine::Claude, autonomy(Autonomy::Ask))
        .await?;
    let mut other = Asking::of(team, tobias, "use bash make").await?;
    other.request().await?;
    other.gave_up().await?;

    let routine = plan(&nina, "echo rotina", When::Call);
    save(&other.team, &routine).await?;
    let ran = run_and_wait(&other.team, &routine).await?;
    assert_eq!(last_text(&other.team, &ran).await?, "rotina");

    let mut events = other.team.core.watch();
    other.team.core.answer(request.id, Answer::Once).await?;
    until_done(&mut events, &id, &nina).await?;
    // The answer of one is not the answer of the other.
    assert_eq!(open_requests(&other.team).await?, 1);
    Ok(())
}
