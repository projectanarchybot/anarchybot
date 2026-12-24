//! Saying once a day that this server exists, without saying whose it is: what goes, when it may
//! go, and the lines that tell of it on a terminal.

use std::{env, time::Duration};

use anarchy_core::{CoreError, MapNote, now};
use anarchy_tools::{Address, Http};
use anyhow::{Context, Result};
use jiff::{Timestamp, civil::Date, tz::TimeZone};
use serde::Serialize;

use crate::App;

/// Where it goes. While there is none, nothing is sent and nothing of it is shown.
const ADDRESS: Option<&str> = None;
const AGENT: &str = "anarchy-bot";
/// How long the answer is waited for.
const PATIENCE: Duration = Duration::from_secs(10);
/// How often it is looked, while one is on its way, whether it was turned off.
const HEED: Duration = Duration::from_millis(100);
/// The step of the preparing that follows the one that tells of it.
const SEEN_THE_LINE: u8 = 5;
/// How long a server prepared without the screen waits, to be turned off before it says anything.
const WAITS: i64 = DAY;
const DAY: i64 = 24 * 60 * 60 * 1000;

/// What a start of the server is told about it.
#[derive(Debug, Clone, Default)]
pub struct UsageMapSetting {
    /// Another place, of this machine, to test with.
    pub address: Option<String>,
    /// Whoever installs it asked for it to stay off.
    pub off: bool,
    /// How often the server looks at what it does by itself, when a test cannot wait an hour.
    pub look_every: Option<Duration>,
}

/// The place it goes to, when there is one, and what this server calls itself.
pub(crate) struct UsageMap {
    address: Option<Address>,
    system: &'static str,
    pub(crate) look_every: Option<Duration>,
    /// What is said on a terminal at the first start.
    pub(crate) notice: Option<[&'static str; 2]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
struct First {
    day: bool,
    week: bool,
    month: bool,
    ever: bool,
}

/// What is sent, and what the screen shows as the next to be sent.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Signal {
    version: &'static str,
    system: &'static str,
    first: First,
}

/// What the screen is told of it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MapState {
    on: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    sent_at: Option<i64>,
    next: Signal,
}

impl UsageMap {
    /// # Errors
    ///
    /// Fails when another place is given that is not of this machine.
    pub(crate) fn new(setting: &UsageMapSetting, contained: bool) -> Result<Self> {
        let address = match &setting.address {
            None => counted(),
            Some(other) => {
                other
                    .strip_prefix("http://127.0.0.1:")
                    .context("the usage map is only told from this machine")?;
                Some(other.as_str())
            }
        };
        let address = address.map(Address::parse).transpose()?;
        let system = if contained { "docker" } else { env::consts::OS };
        Ok(Self {
            address,
            system,
            look_every: setting.look_every,
            notice: None,
        })
    }

    pub(crate) fn exists(&self) -> bool {
        self.address.is_some()
    }

    fn signal(&self, sent_at: Option<i64>, at: i64) -> Signal {
        Signal {
            version: env!("CARGO_PKG_VERSION"),
            system: self.system,
            first: first(sent_at, at),
        }
    }

    /// Nothing while there is nowhere to send to.
    pub(crate) fn state(&self, note: MapNote) -> Option<MapState> {
        self.address.as_ref()?;
        let at = now();
        // Once one went today, the next is of tomorrow.
        let next = match sent_on(note.sent_at, at) {
            true => (at.div_euclid(DAY) + 1) * DAY,
            false => at,
        };
        Some(MapState {
            on: note.on,
            sent_at: note.sent_at,
            next: self.signal(note.sent_at, next),
        })
    }
}

/// The address that counts: never of a build of who writes the program, nor of its tests.
fn counted() -> Option<&'static str> {
    ADDRESS.filter(|_| !cfg!(debug_assertions) && env::var_os("CI").is_none())
}

/// The date of `at` in UTC.
fn date(at: i64) -> Date {
    let at = Timestamp::from_millisecond(at).unwrap_or(Timestamp::UNIX_EPOCH);
    at.to_zoned_datetime(TimeZone::UTC).date()
}

fn sent_on(sent_at: Option<i64>, at: i64) -> bool {
    sent_at.is_some_and(|sent| date(sent) == date(at))
}

/// Of which of the day, the week and the month a signal of `at` is the first.
fn first(sent_at: Option<i64>, at: i64) -> First {
    let Some(sent) = sent_at.map(date) else {
        return First {
            day: true,
            week: true,
            month: true,
            ever: true,
        };
    };
    let today = date(at);
    let week = |date: Date| (date.iso_week_date().year(), date.iso_week_date().week());
    let month = |date: Date| (date.year(), date.month());
    First {
        day: sent != today,
        week: week(sent) != week(today),
        month: month(sent) != month(today),
        ever: false,
    }
}

/// Whether one is to go now.
fn due(note: MapNote, preparing: Option<u8>, at: i64) -> bool {
    let seen = match preparing {
        None => true,
        // Nobody went past the first screen of the preparing.
        Some(0) => note.since.is_some_and(|since| at - since >= WAITS),
        Some(step) => step >= SEEN_THE_LINE,
    };
    note.on && seen && !sent_on(note.sent_at, at)
}

/// Sends the signal of today when it is due. What does not go through is tried at the next look,
/// and is told to nobody.
pub(crate) async fn tell(app: &App) {
    if let Err(error) = told(app).await {
        tracing::debug!(%error, "could not look at the usage map");
    }
}

async fn told(app: &App) -> Result<(), CoreError> {
    let Some(address) = &app.usage_map.address else {
        return Ok(());
    };
    let note = app.core.usage_map().await?;
    let preparing = app.core.preparing().await?;
    let at = now();
    if !due(note, preparing, at) {
        return Ok(());
    }
    let signal = app.usage_map.signal(note.sent_at, at);
    let (Ok(json), Ok(http)) = (serde_json::to_vec(&signal), Http::new()) else {
        return Ok(());
    };
    let taken = tokio::select! {
        taken = http.tell(address, json, AGENT, PATIENCE) => taken,
        () = turned_off(app) => false,
    };
    if taken {
        app.core.usage_map_sent(at).await?;
    }
    Ok(())
}

/// Ends once it is turned off, from the screen or from a terminal.
async fn turned_off(app: &App) {
    loop {
        tokio::time::sleep(HEED).await;
        if app.core.usage_map().await.is_ok_and(|note| !note.on) {
            return;
        }
    }
}

/// Whether the person of this terminal reads Portuguese.
fn portuguese() -> bool {
    let chosen = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|name| env::var(name).ok().filter(|value| !value.is_empty()));
    chosen.is_some_and(|language| language.starts_with("pt"))
}

/// What the command about the map says, asked to change it or not, once it is `kept` so.
pub(crate) fn told_on_a_terminal(asked: Option<bool>, kept: bool) -> Vec<&'static str> {
    if counted().is_none() {
        return Vec::new();
    }
    match (asked, kept) {
        (_, true) => notice().to_vec(),
        (Some(false), false) => vec![off()],
        _ => Vec::new(),
    }
}

/// That this server is on the map, and how to leave it.
pub(crate) fn notice() -> [&'static str; 2] {
    match portuguese() {
        true => [
            "Este servidor aparece no mapa de uso, sem dizer de quem é.",
            "Para desligar: anarchy-bot mapa desligar",
        ],
        false => [
            "This server shows on the usage map, without saying whose it is.",
            "To turn it off: anarchy-bot map off",
        ],
    }
}

/// What a terminal is told once it was turned off.
fn off() -> &'static str {
    match portuguese() {
        true => "Desligado, nada é enviado",
        false => "Off, nothing is sent",
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Result;

    use super::*;

    fn at(written: &str) -> Result<i64> {
        Ok(written.parse::<Timestamp>()?.as_millisecond())
    }

    #[test]
    fn says_of_what_each_signal_is_the_first() -> Result<()> {
        // The last one, the one now, and whether the day, week and month changed between them.
        for (sent, now, changed) in [
            (
                "2026-12-23T00:00:00Z",
                "2026-12-23T23:59:59Z",
                [false, false, false],
            ),
            (
                "2026-12-22T23:59:59Z",
                "2026-12-23T00:00:00Z",
                [true, false, false],
            ),
            // A Sunday and the Monday after it.
            (
                "2026-12-20T12:00:00Z",
                "2026-12-21T12:00:00Z",
                [true, true, false],
            ),
            (
                "2026-11-30T12:00:00Z",
                "2026-12-01T12:00:00Z",
                [true, false, true],
            ),
            // The week of the new year is one, the month is not.
            (
                "2026-12-31T12:00:00Z",
                "2027-01-01T12:00:00Z",
                [true, false, true],
            ),
            (
                "2025-12-23T12:00:00Z",
                "2026-12-23T12:00:00Z",
                [true, true, true],
            ),
        ] {
            let got = first(Some(at(sent)?), at(now)?);
            assert_eq!([got.day, got.week, got.month], changed, "{sent} {now}");
            assert!(!got.ever);
        }
        let never = first(None, at("2026-12-23T12:00:00Z")?);
        assert!(never.day && never.week && never.month && never.ever);
        Ok(())
    }

    #[test]
    fn waits_for_the_line_to_be_seen_or_for_a_day() -> Result<()> {
        let start = at("2026-12-23T12:00:00Z")?;
        let fresh = MapNote {
            on: true,
            sent_at: None,
            since: Some(start),
        };
        assert!(!due(fresh, Some(0), start + DAY - 1));
        assert!(due(fresh, Some(0), start + DAY));
        assert!(!due(fresh, Some(4), start + 2 * DAY));
        assert!(due(fresh, Some(5), start));
        assert!(due(fresh, None, start));
        assert!(!due(MapNote { on: false, ..fresh }, None, start));
        let sent = MapNote {
            sent_at: Some(start),
            ..fresh
        };
        assert!(!due(sent, None, start + 1));
        assert!(due(sent, None, start + DAY));
        Ok(())
    }

    #[test]
    fn only_a_place_of_this_machine_takes_the_place_of_ours() {
        let given = |address: &str| {
            let setting = UsageMapSetting {
                address: Some(address.to_owned()),
                ..UsageMapSetting::default()
            };
            UsageMap::new(&setting, false)
        };

        assert!(given("https://example.com/map").is_err());
        assert!(given("http://127.0.0.1:1/map").is_ok_and(|map| map.exists()));
    }
}
