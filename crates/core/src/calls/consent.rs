//! What a spoken yes may allow. Only what reads or looks: whatever sends, changes, spends or
//! comes from outside asks for a touch.

use anarchy_engine::{Action, Needs};
use anarchy_voice::Language;

/// Whether a request for this may be answered by voice.
pub(super) fn may_be_spoken(action: &Action) -> bool {
    match action {
        Action::Read { .. }
        | Action::Search { .. }
        | Action::Own { .. }
        | Action::Ask { .. }
        | Action::WebSearch { .. } => true,
        Action::Browser { deed, needs, .. } => !deed.changes() && matches!(needs, Needs::Nothing),
        Action::Write { .. }
        | Action::Command { .. }
        | Action::Fetch { .. }
        | Action::Connector { .. }
        | Action::SecretRequest { .. }
        | Action::Outside { .. }
        | Action::Other => false,
    }
}

/// Whether what was said is a yes, and nothing besides.
pub(super) fn is_yes(said: &str, language: Language) -> bool {
    let words: Vec<_> = said
        .split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    let yes: &[&str] = match language {
        Language::Pt => &["pode", "sim", "pode sim"],
        Language::En => &["yes", "go ahead"],
    };
    yes.contains(&words.join(" ").as_str())
}

#[cfg(test)]
mod tests {
    use anarchy_engine::Deed;

    use super::*;

    #[test]
    fn a_voice_allows_only_what_reads_or_looks() {
        let text = String::new;
        let browser = |deed, needs| Action::Browser {
            deed,
            on: text(),
            at: text(),
            needs,
        };
        let cases = [
            (Action::Read { path: text() }, true),
            (
                Action::Search {
                    path: text(),
                    pattern: None,
                },
                true,
            ),
            (Action::Own { about: text() }, true),
            (Action::Ask { name: text() }, true),
            (Action::WebSearch { query: text() }, true),
            (browser(Deed::Look, Needs::Nothing), true),
            (browser(Deed::Look, Needs::NewSite), false),
            (browser(Deed::Click, Needs::Nothing), false),
            (Action::Write { paths: Vec::new() }, false),
            (
                Action::Command {
                    command: text(),
                    cwd: None,
                    escalated: false,
                },
                false,
            ),
            (Action::Fetch { url: text() }, false),
            (
                Action::Connector {
                    connector: text(),
                    tool: text(),
                },
                false,
            ),
            (
                Action::SecretRequest {
                    line: text(),
                    written: text(),
                },
                false,
            ),
            (Action::Outside { shown: text() }, false),
            (Action::Other, false),
        ];
        for (action, may) in cases {
            assert_eq!(may_be_spoken(&action), may, "{action:?}");
        }
    }

    #[test]
    fn a_yes_is_the_whole_of_what_was_said() {
        for (said, language, yes) in [
            ("Pode.", Language::Pt, true),
            ("Sim!", Language::Pt, true),
            ("Pode, sim.", Language::Pt, true),
            ("Pode mandar para todo mundo?", Language::Pt, false),
            ("Sim, mas só amanhã", Language::Pt, false),
            ("Go ahead.", Language::En, true),
            ("Yes", Language::En, true),
            ("Yes, and delete the rest", Language::En, false),
        ] {
            assert_eq!(is_yes(said, language), yes, "{said}");
        }
    }
}
