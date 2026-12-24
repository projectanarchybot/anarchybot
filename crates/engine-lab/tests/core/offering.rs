//! Offering help: off until the person says yes, one offer by a tool, a no that lasts, the quiet
//! hours, and the numbers of a week.

use anarchy_core::{NewAssistant, OfferingState};
use anarchy_store::{Home, Often, PersonId, Quiet, RoutinePlan};
use anyhow::Context;
use jiff::{Timestamp, ToSpan, ZonedDateTime, tz::TimeZone};
use serde_json::json;

use super::{
    assistant::started,
    items::tool,
    routines::{kept, save},
    waits::until_routine,
    *,
};

async fn home(team: &Team) -> Result<Home> {
    let project = team.project_id.clone();
    Ok(team.core.home(project, PersonId::owner()).await?)
}

pub(super) async fn turned(team: &Team, on: bool) -> Result<OfferingState> {
    let project = team.project_id.clone();
    let state = team
        .core
        .set_offering(PersonId::owner(), project, on, Often::Normal)
        .await?;
    Ok(state)
}

/// Noon of tomorrow, when the routine may look.
pub(super) fn noon() -> Result<i64> {
    let tomorrow = ZonedDateTime::now()
        .with_time_zone(TimeZone::system())
        .date();
    let tomorrow = tomorrow.checked_add(1.day())?;
    let noon = tomorrow
        .at(12, 0, 0, 0)
        .to_zoned_datetime(TimeZone::system())?;
    Ok(noon.timestamp().as_millisecond())
}

/// Says something to the main bot where it greeted. The first turn there reads the greeting
/// too: only after it is a message read by itself, as the imitated engine takes a tool from.
async fn said(team: &Team, new: &NewAssistant, text: &str) -> Result<()> {
    for text in ["oi", text] {
        send_and_wait(team, &new.conversation_id, &new.bot.agent_id, text).await?;
    }
    Ok(())
}

/// Turns the offering on and has the routine say what the test asks of the fake tool.
async fn looking_for(team: &Team, input: &str) -> Result<RoutinePlan> {
    turned(team, true).await?;
    let plan = RoutinePlan {
        task: input.to_owned(),
        ..kept(team).await?.plan
    };
    save(team, &plan).await?;
    Ok(plan)
}

fn offers() -> String {
    let input = json!({
        "subject": "relatorio",
        "title": "Sexta você entrega o relatório",
        "detail": "Preparo um rascunho?",
        "button": "Preparar",
    });
    tool("offer_help", &input)
}

/// Looks at a time and waits for the run to end.
async fn looked(team: &Team, at: i64) -> Result<()> {
    let mut events = team.core.watch();
    team.core.run_due_routines(at).await?;
    until_routine(team, &mut events, |routine| {
        routine.runs.iter().any(|run| run.quiet)
    })
    .await?;
    Ok(())
}

#[tokio::test]
async fn nothing_looks_until_the_person_says_yes() -> Result<()> {
    let (team, _) = started().await?;
    let none = team
        .core
        .routines(team.project_id.clone(), Some(PersonId::owner()))
        .await?;
    assert!(none.is_empty(), "{none:?}");

    let state = turned(&team, true).await?;
    assert!(state.on);
    assert_eq!(kept(&team).await?.plan.name, "Oferecer ajuda");
    assert!(!turned(&team, false).await?.on);
    Ok(())
}

#[tokio::test]
async fn one_offer_comes_by_the_tool_and_a_no_keeps_the_subject_quiet() -> Result<()> {
    let (team, _) = started().await?;
    looking_for(&team, &offers()).await?;

    looked(&team, noon()?).await?;
    let help = home(&team).await?.help.context("nothing offered")?;
    assert_eq!(help.button, "Preparar");

    team.core
        .answer_offer(PersonId::owner(), help.id, false)
        .await?;
    assert_eq!(home(&team).await?.help, None);
    let next = kept(&team).await?.next.context("never")?;
    looked(&team, next.max(noon()?)).await?;
    assert_eq!(home(&team).await?.help, None);
    Ok(())
}

#[tokio::test]
async fn days_off_or_with_nothing_to_offer_say_nothing() -> Result<()> {
    let (team, _) = started().await?;
    looking_for(&team, &tool("nothing_new", &json!({}))).await?;
    // As after the program was off for days: one look for all of them, not one for each.
    let at = noon()? + 3 * 24 * 60 * 60 * 1000;

    looked(&team, at).await?;

    let routine = kept(&team).await?;
    assert_eq!(routine.runs.len(), 1);
    assert!(routine.next.context("never")? > at);
    assert_eq!(home(&team).await?.help, None);
    Ok(())
}

#[tokio::test]
async fn it_waits_in_the_quiet_hours() -> Result<()> {
    let (team, _) = started().await?;
    let quiet = Quiet {
        from: "00:00".to_owned(),
        to: "23:59".to_owned(),
        zone: TimeZone::system().iana_name().unwrap_or("UTC").to_owned(),
        days: (1..=7).collect(),
    };
    team.core.set_quiet(PersonId::owner(), quiet).await?;
    looking_for(&team, &offers()).await?;

    let at = noon()?;
    team.core.run_due_routines(at).await?;

    let routine = kept(&team).await?;
    assert_eq!(routine.runs.len(), 0);
    assert!(routine.next.context("never")? > at);
    Ok(())
}

#[tokio::test]
async fn the_numbers_of_a_week_say_when_they_cannot_be_counted_yet() -> Result<()> {
    let (team, new) = started().await?;
    let numbers = json!({"numbers": [
        {"label": "Treinos", "count": "habit", "of": "Academia"},
        {"label": "Gasto fora de casa", "count": "spending", "of": "Fora",
         "currency": "BRL", "target": 25000},
    ]});
    said(&team, &new, &tool("good_week", &numbers)).await?;

    let week = home(&team).await?.week;
    let told: Vec<_> = week.iter().map(|one| (one.done, one.of)).collect();
    assert_eq!(told, [(None, 0), (Some(0), 25000)]);
    Ok(())
}

#[tokio::test]
async fn a_date_that_passed_is_not_offered() -> Result<()> {
    let (team, new) = started().await?;
    turned(&team, true).await?;
    let yesterday = Timestamp::now()
        .to_zoned_datetime(TimeZone::system())
        .date()
        .checked_sub(1.day())?;
    let input = json!({
        "date": yesterday.to_string(), "subject": "relatorio", "title": "Relatório",
        "detail": "Preparo?", "button": "Preparar",
    });
    said(&team, &new, &tool("offer_later", &input)).await?;

    let said = last_text(&team, &new.conversation_id).await?;
    assert!(said.contains("passed"), "{said}");
    assert_eq!(home(&team).await?.help, None);
    Ok(())
}
