//! Plans that clash: offered once, by the way help is offered, and never for what takes no time
//! of the person.

use anarchy_store::PersonId;
use engine_lab::FakeCalendar;
use rusqlite::Connection;
use serde_json::json;

use super::{
    assistant::started,
    calendar::{compact, day, feed, meeting},
    offering::{noon, turned},
    *,
};

/// What was offered about plans that clash.
fn offered(team: &Team) -> Result<Vec<String>> {
    let database = Connection::open(team.database())?;
    let sql = "SELECT detail FROM offers WHERE subject LIKE 'clash:%' ORDER BY made_at";
    let mut statement = database.prepare(sql)?;
    let found = statement.query_map([], |row| row.get(0))?;
    Ok(found.collect::<Result<_, _>>()?)
}

/// What the one offer about plans that clash says.
fn only_offer(team: &Team) -> Result<String> {
    let mut found = offered(team)?;
    assert_eq!(found.len(), 1, "{found:?}");
    found.pop().context("nothing was offered")
}

/// A team whose owner asked to be offered help, and a calendar of theirs.
async fn with_agenda(events: &[String]) -> Result<(Team, FakeCalendar)> {
    let (team, _) = started().await?;
    turned(&team, true).await?;
    let server = FakeCalendar::start().await?;
    server.serve(events);
    team.core
        .add_calendar(PersonId::owner(), feed(&server))
        .await?;
    Ok((team, server))
}

async fn appointment(team: &Team, title: &str, at: &str, place: &str) -> Result<()> {
    let input = json!({
        "kind": "appointment", "title": title, "date": format!("{}T{at}", day(3)?),
        "data": {"where": place},
    });
    let input = serde_json::from_value(input)?;
    team.core.save_item(PersonId::owner(), input).await?;
    Ok(())
}

#[tokio::test]
async fn two_at_the_same_time_are_offered_once_and_a_no_is_not_asked_again() -> Result<()> {
    let events = [meeting("a", "Dentista", 3)?, meeting("b", "Banco", 3)?];
    let (team, _server) = with_agenda(&events).await?;

    team.core.look_for_clashes(noon()?).await?;

    let detail = only_offer(&team)?;
    assert!(
        detail.contains("Dentista") && detail.contains("Banco"),
        "{detail}"
    );
    team.core.look_for_clashes(noon()?).await?;
    only_offer(&team)?;
    Ok(())
}

#[tokio::test]
async fn whole_days_free_time_declined_and_what_is_another_persons_never_clash() -> Result<()> {
    let date = compact(3)?;
    let whole = format!("UID:w\nSUMMARY:Viagem\nDTSTART;VALUE=DATE:{date}");
    let free = format!("{}\nTRANSP:TRANSPARENT", meeting("f", "Lembrete", 3)?);
    let cancelled = format!("{}\nSTATUS:CANCELLED", meeting("c", "Cancelada", 3)?);
    let events = [meeting("a", "Dentista", 3)?, whole, free, cancelled];
    let (team, _server) = with_agenda(&events).await?;
    let bia = joined(&team, "Bia").await?;
    let hers =
        json!({"kind": "appointment", "title": "Da Bia", "date": format!("{}T10:30", day(3)?)});
    team.core
        .save_item(bia, serde_json::from_value(hers)?)
        .await?;

    team.core.look_for_clashes(noon()?).await?;

    assert_eq!(offered(&team)?, Vec::<String>::new());
    Ok(())
}

#[tokio::test]
async fn the_road_counts_only_by_the_time_the_person_gave() -> Result<()> {
    let (team, _) = started().await?;
    turned(&team, true).await?;
    appointment(&team, "Consulta", "10:00", "Clínica").await?;
    // An appointment takes an hour: twenty minutes are left for the road.
    appointment(&team, "Almoço", "11:20", "Centro").await?;
    team.core.look_for_clashes(noon()?).await?;
    assert_eq!(offered(&team)?, Vec::<String>::new());

    let database = Connection::open(team.database())?;
    database.execute("UPDATE people SET road_minutes = 30", [])?;
    // Changed again, it is looked at again.
    appointment(&team, "Mercado", "14:00", "Centro").await?;
    database.execute(
        "UPDATE items SET due_at = due_at + 60000 WHERE title = 'Almoço'",
        [],
    )?;
    team.core.look_for_clashes(noon()?).await?;

    let detail = only_offer(&team)?;
    assert!(detail.contains("30 min"), "{detail}");
    Ok(())
}

#[tokio::test]
async fn who_did_not_ask_to_be_offered_is_told_nothing_later() -> Result<()> {
    let events = [meeting("a", "Dentista", 3)?, meeting("b", "Banco", 3)?];
    let (team, _) = started().await?;
    let server = FakeCalendar::start().await?;
    server.serve(&events);
    team.core
        .add_calendar(PersonId::owner(), feed(&server))
        .await?;
    team.core.look_for_clashes(noon()?).await?;
    turned(&team, true).await?;

    team.core.look_for_clashes(noon()?).await?;

    assert_eq!(offered(&team)?, Vec::<String>::new());
    Ok(())
}
