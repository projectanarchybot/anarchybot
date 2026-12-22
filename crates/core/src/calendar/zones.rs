//! The time zone a calendar names. Most write the name the system knows; Outlook writes those of
//! Windows, and some put a path before the name.

use jiff::tz::TimeZone;

const OF_WINDOWS: &[(&str, &str)] = &[
    ("AUS Eastern Standard Time", "Australia/Sydney"),
    ("Arabian Standard Time", "Asia/Dubai"),
    ("Argentina Standard Time", "America/Buenos_Aires"),
    ("Atlantic Standard Time", "America/Halifax"),
    ("Azores Standard Time", "Atlantic/Azores"),
    ("Bahia Standard Time", "America/Bahia"),
    ("Central America Standard Time", "America/Guatemala"),
    ("Central Europe Standard Time", "Europe/Budapest"),
    ("Central European Standard Time", "Europe/Warsaw"),
    ("Central Standard Time", "America/Chicago"),
    ("Central Standard Time (Mexico)", "America/Mexico_City"),
    ("China Standard Time", "Asia/Shanghai"),
    ("E. Europe Standard Time", "Europe/Chisinau"),
    ("E. South America Standard Time", "America/Sao_Paulo"),
    ("Eastern Standard Time", "America/New_York"),
    ("FLE Standard Time", "Europe/Helsinki"),
    ("GMT Standard Time", "Europe/London"),
    ("GTB Standard Time", "Europe/Athens"),
    ("Greenwich Standard Time", "Atlantic/Reykjavik"),
    ("India Standard Time", "Asia/Kolkata"),
    ("Israel Standard Time", "Asia/Jerusalem"),
    ("Korea Standard Time", "Asia/Seoul"),
    ("Montevideo Standard Time", "America/Montevideo"),
    ("Mountain Standard Time", "America/Denver"),
    ("New Zealand Standard Time", "Pacific/Auckland"),
    ("Pacific SA Standard Time", "America/Santiago"),
    ("Pacific Standard Time", "America/Los_Angeles"),
    ("Romance Standard Time", "Europe/Paris"),
    ("Russian Standard Time", "Europe/Moscow"),
    ("SA Eastern Standard Time", "America/Cayenne"),
    ("SA Pacific Standard Time", "America/Bogota"),
    ("SE Asia Standard Time", "Asia/Bangkok"),
    ("Singapore Standard Time", "Asia/Singapore"),
    ("South Africa Standard Time", "Africa/Johannesburg"),
    ("Tokyo Standard Time", "Asia/Tokyo"),
    ("Turkey Standard Time", "Europe/Istanbul"),
    ("US Mountain Standard Time", "America/Phoenix"),
    ("Venezuela Standard Time", "America/Caracas"),
    ("W. Europe Standard Time", "Europe/Berlin"),
];

/// The zone of this name, or `fallback` for one nobody knows.
pub(super) fn zone_of(name: &str, fallback: &TimeZone) -> TimeZone {
    let windows = OF_WINDOWS.iter().find(|(windows, _)| *windows == name);
    let name = windows.map_or(name, |(_, known)| known);
    // The whole name, then what is after each `/`, but for a single last word.
    let tails = name.match_indices('/').map(|(at, _)| &name[at + 1..]);
    std::iter::once(name)
        .chain(tails.filter(|tail| tail.contains('/')))
        .find_map(|name| TimeZone::get(name).ok())
        .unwrap_or_else(|| fallback.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zone_is_found_however_it_is_named() {
        for (written, found) in [
            ("America/Sao_Paulo", "America/Sao_Paulo"),
            ("E. South America Standard Time", "America/Sao_Paulo"),
            ("/softwarestudio.org/Tzfile/Europe/Lisbon", "Europe/Lisbon"),
            ("America/Argentina/Salta", "America/Argentina/Salta"),
            ("Somewhere", "UTC"),
        ] {
            let zone = zone_of(written, &TimeZone::UTC);
            assert_eq!(zone.iana_name(), Some(found), "{written}");
        }
    }
}
