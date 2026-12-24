use anyhow::{Context, Result, ensure};
use jiff::Timestamp;

use super::*;

fn busy(title: &str, place: &str, from: i64, to: i64) -> Busy {
    Busy {
        reference: title.to_owned(),
        title: title.to_owned(),
        place: place.to_owned(),
        start: from * MINUTE,
        end: to * MINUTE,
    }
}

#[test]
fn only_times_that_meet_clash_and_the_road_counts_between_two_places() {
    let dentist = busy("Dentist", "Clinic", 600, 660);
    let cases = [
        (busy("Call", "", 630, 690), None, Some(Kind::SameTime)),
        (busy("Call", "", 660, 690), None, None),
        (busy("Call", "", 600, 600), None, Some(Kind::SameTime)),
        (busy("Lunch", "Cafe", 690, 720), None, None),
        (
            busy("Lunch", "Cafe", 690, 720),
            Some(40),
            Some(Kind::NoRoad(40)),
        ),
        (busy("Lunch", "Cafe", 700, 720), Some(40), None),
        (
            busy("Lunch", "Cafe", 540, 580),
            Some(40),
            Some(Kind::NoRoad(40)),
        ),
        (busy("Lunch", " clinic ", 661, 700), Some(40), None),
        (busy("Lunch", "", 661, 700), Some(40), None),
        (busy("dentist", "Clinic", 600, 660), None, None),
    ];
    for (other, road, expected) in cases {
        assert_eq!(between(&dentist, &other, road), expected, "{other:?}");
        assert_eq!(between(&other, &dentist, road), expected, "{other:?}");
    }
}

#[test]
fn what_is_offered_quotes_the_titles_and_carries_no_address() -> Result<()> {
    let zone = TimeZone::get("America/Sao_Paulo")?;
    let at = |text: &str| -> Result<i64> { Ok(text.parse::<Timestamp>()?.as_millisecond()) };
    let mut first = busy("See http://bad.example \"now\"", "", 0, 0);
    let mut second = busy("Dentista", "", 0, 0);
    first.start = at("2026-12-28T13:00:00Z")?;
    second.start = at("2026-12-28T13:30:00Z")?;
    let clash = Clash {
        first,
        second,
        kind: Kind::SameTime,
    };

    let told = said(&zone, Language::Pt, &clash);

    ensure!(told.title == "Dois compromissos no mesmo horário");
    ensure!(
        told.detail.contains("“um compromisso” (28/12 10:00)"),
        "{}",
        told.detail
    );
    ensure!(told.detail.contains("“Dentista” (28/12 10:30)"));
    let button = Some(told.button.len()).filter(|length| *length <= 20);
    button.context("a long button")?;
    Ok(())
}
