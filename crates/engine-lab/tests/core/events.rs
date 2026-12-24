//! The newer ways an automation begins: a watched page or price, spending over an amount, a place,
//! a day by which nothing came and many events that make one run.

use anarchy_store::{AutomationId, Gather, Missing, Period, PersonId, WatchKind};
use anyhow::Context;
use jiff::ZonedDateTime;
use rusqlite::Connection;
use serde_json::{Value, json};

use super::{
    automations::{done, note, plan, save, task, until_automation, with},
    flows::step,
    routines,
    waits::watching,
    watches::{look, price_watch, ticket, watched_ticket},
    *,
};

const MINUTE: i64 = 60_000;
const DAY: i64 = 24 * 60 * MINUTE;

/// The events noted for an automation, run or not. Each is noted in the change that causes it, so
/// that none is still on its way.
fn noted(team: &Team, id: &AutomationId) -> Result<i64> {
    let sql = "SELECT count(*) FROM automation_runs WHERE automation = ?1";
    let database = Connection::open(team.database())?;
    Ok(database.query_row(sql, [id.as_str()], |row| row.get(0))?)
}

/// Does as if time had passed, by moving a moment the database holds back.
fn earlier(team: &Team, table: &str, column: &str, by: i64) -> Result<()> {
    let database = Connection::open(team.database())?;
    database.execute(
        &format!("UPDATE {table} SET {column} = {column} - ?1"),
        [by],
    )?;
    Ok(())
}

/// Waits for the one run of an automation, and returns what the bot was told and answered.
async fn told(team: &Team, id: &AutomationId) -> Result<String> {
    let mut events = team.core.watch();
    let run = done(team, &mut events, id).await?;
    last_text(team, &run).await
}

#[tokio::test]
async fn a_price_that_falls_under_the_amount_sets_it_off_from_the_look_of_the_watch() -> Result<()>
{
    let (team, page) = watched_ticket().await?;
    let watched = routines::kept(&team).await?.plan;
    let under = |amount: &str| {
        let steps = vec![step(&watched.agent_id, "recite")];
        let plan = with(plan("price_under", steps), "watch", watched.id.as_str());
        with(plan, "under", amount)
    };
    let (near, far) = (under("800"), under("500,00"));
    save(&team, &near).await?;
    save(&team, &far).await?;

    look(&team, 1).await?;
    assert_eq!(noted(&team, &near.id)?, 0);
    page.show(200, &ticket(790))?;
    look(&team, 2).await?;
    look(&team, 3).await?;

    let said = told(&team, &near.id).await?;
    assert!(said.contains("price: 790"), "{said}");
    assert_eq!((noted(&team, &near.id)?, noted(&team, &far.id)?), (1, 0));
    Ok(())
}

#[tokio::test]
async fn a_watched_page_that_changes_sets_it_off() -> Result<()> {
    let (team, nina, page) = watching().await?;
    page.show(200, "<main><p>Matrículas fechadas</p></main>")?;
    let mut watch = price_watch(&nina, page.origin());
    if let Some(watch) = watch.rules.watch.as_mut() {
        watch.kind = WatchKind::Page;
    }
    routines::save(&team, &watch).await?;
    let changed = plan("page_changed", vec![step(&nina, "echo mudou")]);
    save(&team, &changed).await?;

    look(&team, 1).await?;
    assert_eq!(noted(&team, &changed.id)?, 0);
    page.show(200, "<main><p>Matrículas abertas</p></main>")?;
    look(&team, 2).await?;

    assert_eq!(told(&team, &changed.id).await?, "mudou");
    assert_eq!(noted(&team, &changed.id)?, 1);
    Ok(())
}

fn expense(cents: i64) -> Value {
    let today = ZonedDateTime::now().date().to_string();
    let amount = json!({"cents": cents, "currency": "BRL"});
    json!({"kind": "expense", "title": "Mercado", "date": today, "data": {"amount": amount}})
}

#[tokio::test]
async fn the_spending_of_a_month_is_told_once_when_it_goes_over() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let over = with(
        plan("spent_over", vec![step(&nina, "recite")]),
        "over",
        "100",
    );
    save(&team, &over).await?;

    note(&team, expense(6_000)).await?;
    assert_eq!(noted(&team, &over.id)?, 0);
    note(&team, expense(5_000)).await?;
    note(&team, expense(1_000)).await?;

    let said = told(&team, &over.id).await?;
    assert!(said.contains("amount: 110"), "{said}");
    assert_eq!(noted(&team, &over.id)?, 1);
    Ok(())
}

#[tokio::test]
async fn arriving_at_a_marked_place_counts_after_ten_minutes_there() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let owner = PersonId::owner();
    team.core
        .mark_place(owner.clone(), "Casa", -8.05, -34.9)
        .await?;
    let arrived = with(plan("place", vec![step(&nina, "recite")]), "place", "Casa");
    let arrived = with(arrived, "moved", "arrived");
    save(&team, &arrived).await?;
    let says = |latitude: f64, accuracy: f64| {
        team.core
            .report_position(owner.clone(), latitude, -34.9, accuracy)
    };

    // Away, then home: one too unsure says nothing.
    says(-8.10, 10.0).await?;
    says(-8.05, 900.0).await?;
    says(-8.05, 10.0).await?;
    assert_eq!(noted(&team, &arrived.id)?, 0);
    earlier(&team, "places", "crossing_since", 11 * MINUTE)?;
    says(-8.05, 10.0).await?;

    let said = told(&team, &arrived.id).await?;
    assert!(said.contains("moved: arrived"), "{said}");
    Ok(())
}

#[tokio::test]
async fn what_did_not_come_by_its_day_is_told_once_for_each_period() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let yesterday = ZonedDateTime::now()
        .yesterday()?
        .weekday()
        .to_monday_one_offset();
    let waited = |event: &str| {
        let mut plan = plan(event, vec![step(&nina, "recite")]);
        plan.missing = Some(Missing {
            every: Period::Week,
            day: u8::try_from(yesterday).unwrap_or(1),
            hour: None,
        });
        plan
    };
    note(&team, task("chegou a tempo")).await?;
    earlier(&team, "items", "created_at", 36 * 60 * MINUTE)?;
    let (made, finished) = (waited("item_made"), waited("item_done"));
    save(&team, &made).await?;
    save(&team, &finished).await?;
    // Turned on before the day that just ended.
    earlier(&team, "automations", "since", 10 * DAY)?;
    let team = team.restart().await?;

    let said = told(&team, &finished.id).await?;
    assert!(said.contains("nothing_happened_of: item_done"), "{said}");
    let team = team.restart().await?;
    note(&team, task("outra")).await?;
    let mut events = team.core.watch();
    until_automation(&team, &mut events, &finished.id, |one| one.times == 1).await?;
    assert_eq!(
        (noted(&team, &finished.id)?, noted(&team, &made.id)?),
        (1, 0)
    );
    Ok(())
}

#[tokio::test]
async fn many_events_become_one_run_after_the_wait_even_across_a_restart() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let mut joined = plan("item_made", vec![step(&nina, "recite")]);
    joined.gather = Some(Gather::TenMinutes);
    save(&team, &joined).await?;
    for number in 1..=52 {
        note(&team, task(&format!("coisa {number}"))).await?;
    }
    assert_eq!(noted(&team, &joined.id)?, 52);
    let automations = team.core.automations(Some(PersonId::owner())).await?;
    let times = automations.first().context("no automation")?.times;
    assert_eq!(times, 0);

    earlier(&team, "automation_runs", "at", 11 * MINUTE)?;
    let team = team.restart().await?;

    let said = told(&team, &joined.id).await?;
    assert!(
        said.contains("1. ") && said.contains("title: coisa 50"),
        "{said}"
    );
    assert!(!said.contains("title: coisa 51"), "{said}");
    assert!(said.contains("+ 2"), "{said}");
    let mut events = team.core.watch();
    let after = until_automation(&team, &mut events, &joined.id, |one| one.times == 1).await?;
    assert_eq!(after.runs.len(), 1);
    Ok(())
}
