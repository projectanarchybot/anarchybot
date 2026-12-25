//! `anarchy-bot use`: the use of a server in numbers, and nothing that can be read about anyone.

use std::{collections::BTreeMap, path::Path};

use anarchy_core::now;
use anarchy_store::{SentMoments, sent_by_people};
use anyhow::{Context, Result, ensure};
use jiff::{Timestamp, ToSpan, ZonedDateTime, tz::TimeZone};
use serde_json::{Value, json};

use crate::DATABASE;

/// Today and the days before it.
const DAYS: i32 = 35;
/// Longer than those days are anywhere on the clock.
const READ_BACK: i64 = (DAYS as i64 + 2) * 24 * 60 * 60 * 1000;

/// The messages the people sent in each of the last 35 days and the hour of the latest one, as
/// JSON, with the server running or not. The days are those of the zone of the owner.
///
/// # Errors
///
/// Fails when there is no database at `data` or it cannot be read.
pub fn use_numbers(data: &Path) -> Result<String> {
    let database = data.join(DATABASE);
    ensure!(database.is_file(), "there is no data at {}", data.display());
    let at = now();
    let sent = sent_by_people(&database, at - READ_BACK).context("could not read the data")?;
    Ok(report(&sent, at)?.to_string())
}

fn report(sent: &SentMoments, now: i64) -> Result<Value> {
    let known = sent.zone.as_deref().and_then(|zone| {
        let found = TimeZone::get(zone).ok()?;
        Some((zone, found))
    });
    let (name, zone) = known.unwrap_or(("UTC", TimeZone::UTC));
    let local = |at: i64| -> Result<ZonedDateTime> {
        Ok(Timestamp::from_millisecond(at)?.to_zoned_datetime(zone.clone()))
    };
    let today = local(now)?.date();
    let mut days = BTreeMap::new();
    for back in 0..DAYS {
        days.insert(today.checked_sub(back.days())?, 0_u32);
    }
    for at in &sent.at {
        if let Some(count) = days.get_mut(&local(*at)?.date()) {
            *count += 1;
        }
    }
    let days: Vec<Value> = days
        .into_iter()
        .map(|(day, messages)| json!({"day": day.to_string(), "messages": messages}))
        .collect();
    let last_hour = sent.last.map(local).transpose()?;
    let last_hour = last_hour.map(|last| last.strftime("%Y-%m-%dT%H:00%:z").to_string());
    Ok(json!({"zone": name, "days": days, "lastHour": last_hour}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(written: &str) -> Result<i64> {
        Ok(written.parse::<Timestamp>()?.as_millisecond())
    }

    fn counted(report: &Value, day: &str) -> Option<u64> {
        let days = report["days"].as_array()?;
        days.iter().find(|one| one["day"] == day)?["messages"].as_u64()
    }

    #[test]
    fn a_day_is_that_of_the_zone_of_the_owner() -> Result<()> {
        let now = at("2026-03-10T12:00:00Z")?;
        let sent = |zone: &str| -> Result<SentMoments> {
            Ok(SentMoments {
                zone: Some(zone.to_owned()),
                // A minute before and after midnight of São Paulo.
                at: vec![at("2026-03-10T02:59:00Z")?, at("2026-03-10T03:01:00Z")?],
                last: Some(at("2026-03-10T03:01:00Z")?),
            })
        };
        let there = report(&sent("America/Sao_Paulo")?, now)?;
        assert_eq!(counted(&there, "2026-03-09"), Some(1));
        assert_eq!(counted(&there, "2026-03-10"), Some(1));
        assert_eq!(there["lastHour"], "2026-03-10T00:00-03:00");
        let tokyo = report(&sent("Asia/Tokyo")?, now)?;
        assert_eq!(counted(&tokyo, "2026-03-10"), Some(2));
        assert_eq!(tokyo["lastHour"], "2026-03-10T12:00+09:00");
        Ok(())
    }

    #[test]
    fn thirty_five_days_are_told_and_the_zone_unknown_is_utc() -> Result<()> {
        let now = at("2026-03-10T12:00:00Z")?;
        let sent = SentMoments {
            zone: Some("Nowhere/Never".to_owned()),
            at: vec![at("2026-02-04T00:00:00Z")?, at("2026-02-03T23:59:00Z")?],
            last: None,
        };
        let told = report(&sent, now)?;
        assert_eq!(told["zone"], "UTC");
        assert_eq!(told["days"].as_array().map(Vec::len), Some(35));
        assert_eq!(told["days"][0], json!({"day": "2026-02-04", "messages": 1}));
        assert_eq!(told["days"][34]["day"], "2026-03-10");
        assert_eq!(told["lastHour"], Value::Null);
        Ok(())
    }
}
