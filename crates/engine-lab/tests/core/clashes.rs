//! Plans that clash: offered once, by the way help is offered, and never for what takes no time
//! of the person.

use std::{io::Write as _, time::Instant};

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

/// Keeps an event as the reading of a calendar would, with the span it takes.
fn keep(database: &Connection, source: &str, number: i32, text: &str) -> Result<()> {
    let sql = "INSERT INTO calendar_objects (source_id, href, etag, text, first_at, last_at)
        VALUES (?1, ?2, '', ?3, ?4, ?5)";
    let (hour, day) = (60 * 60 * 1000, 24 * 60 * 60 * 1000);
    // Noon of tomorrow is a day and a half past the midnight today began at.
    let midnight = noon()? - 36 * hour;
    let start = midnight + i64::from(number % 250 - 100) * day + i64::from(number / 250) * hour;
    database.prepare_cached(sql)?.execute((
        source,
        format!("m{number}"),
        text,
        start,
        start + hour / 2,
    ))?;
    Ok(())
}

#[tokio::test]
async fn measure_looking_for_clashes_in_five_thousand_events() -> Result<()> {
    let (team, _server) = with_agenda(&[]).await?;
    let database = Connection::open(team.database())?;
    let source: String =
        database.query_row("SELECT id FROM calendar_sources LIMIT 1", [], |row| {
            row.get(0)
        })?;
    // Spread over the year around today, none at the time of another of the same day.
    for number in 0..5_000_i32 {
        let date = compact(number % 250 - 100)?;
        let hour = number / 250;
        let text = format!(
            "BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:m{number}\nSUMMARY:Item {number}\n\
             DTSTART:{date}T{hour:02}0000Z\nDTEND:{date}T{hour:02}3000Z\nEND:VEVENT\nEND:VCALENDAR"
        );
        keep(&database, &source, number, &text)?;
    }
    database.execute("DELETE FROM clash_looks", [])?;
    let mut took = Vec::new();
    for round in 0..100_i32 {
        database.execute(
            "INSERT OR REPLACE INTO clash_looks (ref, person_id)
                SELECT 'e' || o.seq, 'owner' FROM calendar_objects o
                WHERE o.href = ?1",
            // One of the days that are looked ahead at, at one of its hours.
            [format!("m{}", 250 * (round % 20) + 101 + round % 55)],
        )?;
        let from = Instant::now();
        team.core.look_for_clashes(noon()?).await?;
        took.push(from.elapsed());
    }
    took.sort();
    let p99 = took[took.len() - 2];
    writeln!(
        std::io::stderr(),
        "MEASURE clash look in 5000 events: p99 {p99:?}"
    )?;
    assert!(p99.as_millis() < 50, "{p99:?}");
    assert_eq!(offered(&team)?, Vec::<String>::new());
    Ok(())
}
