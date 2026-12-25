//! How hard a bot thinks: the names of the levels a model takes, and what stays of a level when
//! the model, or what its tool offers, is another one.

/// The levels known here, from the least. A tool may tell of others, which are then offered by
/// their own names.
const LEVELS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];
/// Ways of working above a level, never turned on by themselves, with the level each works at.
const MODES: [(&str, &str); 3] = [
    ("ultracode", "xhigh"),
    ("ultra", "max"),
    ("persistent", "max"),
];
/// What a call asks for where the tool says no levels: one heard is not thought about for long.
pub(crate) const LOWEST: &str = LEVELS[0];
/// Where Codex goes back to when its model does not say its own level.
pub(crate) const USUAL: &str = LEVELS[1];

/// Every name a level or a mode of the known ones has.
pub(crate) fn is_known(name: &str) -> bool {
    LEVELS.contains(&name) || MODES.iter().any(|(mode, _)| *mode == name)
}

/// The mode that works above a level, by name. It is never the one a bot goes down to.
pub(crate) fn is_mode(name: &str) -> bool {
    MODES.iter().any(|(mode, _)| *mode == name)
}

/// What stays of `kept` where `offered` are the levels of a model: itself, or else the nearest
/// one under it, or nothing. One not known here counts as above all.
pub(crate) fn fitted(kept: &str, offered: &[String]) -> Option<String> {
    let has = |level: &str| offered.iter().any(|one| one == level);
    if has(kept) {
        return Some(kept.to_owned());
    }
    let at = MODES
        .iter()
        .find(|(mode, _)| *mode == kept)
        .map_or(kept, |(_, level)| level);
    let top = LEVELS.iter().position(|level| *level == at);
    LEVELS[..=top.unwrap_or(LEVELS.len() - 1)]
        .iter()
        .rev()
        .find(|level| has(level))
        .map(|level| (*level).to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offered(levels: &[&str]) -> Vec<String> {
        levels.iter().map(|&level| level.to_owned()).collect()
    }

    #[test]
    fn a_level_stays_or_goes_to_the_nearest_under_it() {
        let cases: &[(&str, &[&str], Option<&str>)] = &[
            ("max", &["low", "max"], Some("max")),
            ("max", &["low", "high", "xhigh"], Some("xhigh")),
            ("xhigh", &["low", "medium", "high", "max"], Some("high")),
            ("low", &["medium", "high"], None),
            ("medium", &[], None),
            // A mode goes to the level it works at, and is never turned on in its place.
            (
                "ultracode",
                &["low", "medium", "high", "xhigh"],
                Some("xhigh"),
            ),
            ("ultra", &["low", "high", "max", "persistent"], Some("max")),
            ("persistent", &["low", "medium", "ultra"], Some("medium")),
            ("high", &["low", "ultra"], Some("low")),
            // One a tool added later is offered by its name, and is above all when it goes.
            ("galactic", &["low", "galactic"], Some("galactic")),
            ("galactic", &["low", "high", "comet"], Some("high")),
        ];

        for &(kept, levels, stays) in cases {
            let found = fitted(kept, &offered(levels));
            assert_eq!(found.as_deref(), stays, "{kept} among {levels:?}");
        }
    }
}
