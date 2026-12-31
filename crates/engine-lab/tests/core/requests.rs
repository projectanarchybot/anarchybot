//! Several requests answered at once, a no with its reason, and what takes more than a tap: the
//! server decides each, whatever the screen sent.

use std::time::Duration;

use anarchy_core::{CoreError, Event, Settings};
use anarchy_store::{Answer, Engine, PersonId, Weight};
use anyhow::{Context, Result};
use engine_lab::events_until;

use super::permissions::Asking;

#[tokio::test]
async fn a_serious_one_is_not_allowed_with_others_and_may_be_refused_with_them() -> Result<()> {
    let mut asking =
        Asking::start(Engine::Claude, "use bash git push --force", |_| {}, |_| {}).await?;
    let request = asking.request().await?;
    assert_eq!(request.weight, Weight::Hold);
    let core = &asking.team.core;

    let allowed = core
        .answer_together(request.id.clone(), Answer::Once, None)
        .await;

    assert!(matches!(allowed, Err(CoreError::Invalid(_))));
    assert_eq!(core.requests(Some(PersonId::owner())).await?.len(), 1);
    core.answer_together(request.id, Answer::Refuse, None)
        .await?;
    assert_eq!(asking.done().await?, "no ");
    Ok(())
}

#[tokio::test]
async fn of_two_answers_given_at_once_one_counts_and_the_other_is_told() -> Result<()> {
    let mut asking =
        Asking::start(Engine::Claude, "use bash mkdir relatorios", |_| {}, |_| {}).await?;
    let request = asking.request().await?;
    assert_eq!(request.weight, Weight::Light);
    let core = &asking.team.core;

    let (yes, no) = tokio::join!(
        core.answer_together(request.id.clone(), Answer::Once, None),
        core.answer_together(request.id.clone(), Answer::Refuse, None),
    );

    assert_ne!(yes.is_ok(), no.is_ok());
    let said = if yes.is_ok() { "yes " } else { "no " };
    assert_eq!(asking.done().await?, said);
    Ok(())
}

#[tokio::test]
async fn a_yes_that_comes_after_the_time_ran_out_is_left_out() -> Result<()> {
    let expiring =
        |settings: &mut Settings| settings.approval_lifetime = Duration::from_millis(400);
    let mut asking = Asking::start(
        Engine::Claude,
        "use bash mkdir relatorios",
        expiring,
        |_| {},
    )
    .await?;
    let request = asking.request().await?;
    events_until(&mut asking.events, |event| {
        matches!(event, Event::Approval { approval, .. }
            if approval.answer == Some(Answer::Expired))
    })
    .await?;

    let late = asking
        .team
        .core
        .answer_together(request.id, Answer::Once, None)
        .await;

    assert!(matches!(late, Err(CoreError::Invalid(_))));
    Ok(())
}

#[tokio::test]
async fn what_was_refused_with_a_reason_is_not_asked_again() -> Result<()> {
    let uses = "use bash make ; bash make";
    let mut asking = Asking::start(Engine::Claude, uses, |_| {}, |_| {}).await?;
    let request = asking.request().await?;
    let core = &asking.team.core;
    let long = "a".repeat(501);
    let refused = core.refuse_saying(request.id.clone(), &long, None).await;
    assert!(matches!(refused, Err(CoreError::Invalid(_))));

    core.refuse_saying(request.id, "o nome é Clara", None)
        .await?;

    let (asked, said) = asking.refusing_all().await?;
    assert_eq!((asked, said.as_str()), (vec![], "no no "));
    let answered = asking.team.core.answered(Some(PersonId::owner())).await?;
    let kept = answered.first().context("nothing was answered")?;
    assert_eq!(kept.approval.why.as_deref(), Some("o nome é Clara"));
    Ok(())
}
