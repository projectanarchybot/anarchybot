//! How long looking for a clash takes in an agenda of five thousand events.

use std::time::{Duration, Instant};

use anarchy_core::{NewCalendar, Secret};
use anarchy_store::{CalendarKind, Engine, Often, PersonId};
use anyhow::{Context, Result, ensure};
use engine_lab::{FakeCalendar, Team, percentile, unix_nanos};
use rusqlite::Connection;

use super::{fake_cli, report};

const EVENTS: i64 = 5_000;
/// The days the events are spread over, a hundred of them before today.
const DAYS: i64 = 250;
const TIMES: i64 = 100;
const HOUR: i64 = 60 * 60 * 1000;
const DAY: i64 = 24 * HOUR;

pub(crate) async fn run(limit: Option<Duration>) -> Result<()> {
    let team = Team::start(&fake_cli()?, 1).await?;
    team.agent("Nina", Engine::Claude).await?;
    let owner = PersonId::owner;
    team.core
        .set_offering(owner(), team.project_id.clone(), true, Often::Normal)
        .await?;
    let server = FakeCalendar::start().await?;
    server.serve(&[]);
    let feed = NewCalendar {
        kind: CalendarKind::Ics,
        address: Secret::new(server.feed_address()),
        name: None,
        user: None,
        password: None,
    };
    team.core.add_calendar(owner(), feed).await?;

    let midnight = i64::try_from(unix_nanos() / 1_000_000)? / DAY * DAY;
    let database = Connection::open(team.database())?;
    fill(&database, midnight)?;
    // Noon of tomorrow, when something may be offered.
    let noon = midnight + DAY + 12 * HOUR;

    let mut times = Vec::new();
    for round in 0..TIMES {
        // One of the days that are looked ahead at, at one of its hours.
        let number = DAYS * (round % (EVENTS / DAYS)) + 101 + round % 55;
        database.execute(
            "INSERT INTO clash_looks (ref, person_id)
                SELECT 'e' || seq, 'owner' FROM calendar_objects WHERE href = ?1",
            [format!("m{number}")],
        )?;
        let started = Instant::now();
        team.core.look_for_clashes(noon).await?;
        times.push(started.elapsed());
        let left: i64 =
            database.query_row("SELECT count(*) FROM clash_looks", [], |row| row.get(0))?;
        ensure!(left == 0, "the event was not looked at");
    }
    times.sort_unstable();
    let p99 = percentile(&times, 99).context("no samples")?;
    report("clashes: one look in 5000 events, p99", p99);
    if let Some(limit) = limit {
        ensure!(p99 <= limit, "p99 of {p99:?} is above {limit:?}");
    }
    Ok(())
}

/// Keeps the events as the reading of a calendar would, none at the time of another.
fn fill(database: &Connection, midnight: i64) -> Result<()> {
    let source: String =
        database.query_row("SELECT id FROM calendar_sources", [], |row| row.get(0))?;
    let sql = "INSERT INTO calendar_objects (source_id, href, etag, text, first_at, last_at)
        VALUES (?1, ?2, '', ?3, ?4, ?5)";
    let all = database.unchecked_transaction()?;
    for number in 0..EVENTS {
        let start = midnight + (number % DAYS - 100) * DAY + number / DAYS * HOUR;
        let written = |at: i64| -> Result<String> {
            let at = jiff::Timestamp::from_millisecond(at)?;
            Ok(at.strftime("%Y%m%dT%H%M%SZ").to_string())
        };
        let (from, to) = (written(start)?, written(start + HOUR / 2)?);
        let text = format!(
            "BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:m{number}\nSUMMARY:Item {number}\n\
             DTSTART:{from}\nDTEND:{to}\nEND:VEVENT\nEND:VCALENDAR"
        );
        all.prepare_cached(sql)?.execute((
            &source,
            format!("m{number}"),
            text,
            start,
            start + HOUR / 2,
        ))?;
    }
    all.execute("DELETE FROM clash_looks", [])?;
    all.commit()?;
    Ok(())
}
