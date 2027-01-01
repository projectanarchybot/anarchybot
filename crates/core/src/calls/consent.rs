//! What a spoken yes may allow, in a call or in the car. Only what reads or looks: whatever sends, changes, spends or
//! comes from outside asks for a touch.

use anarchy_engine::{Action, Needs, ToolCall};
use anarchy_voice::Language;

use crate::toolbox;

/// Whether a request for this may be answered by voice.
pub(super) fn may_be_spoken(call: &ToolCall) -> bool {
    match &call.action {
        Action::Read { .. }
        | Action::Search { .. }
        | Action::Ask { .. }
        | Action::WebSearch { .. }
        | Action::Lookup { .. } => true,
        Action::Own { .. } => toolbox::only_reads(&call.tool),
        Action::Browser { deed, needs, .. } => !deed.changes() && matches!(needs, Needs::Nothing),
        Action::Write { .. }
        | Action::Command { .. }
        | Action::Fetch { .. }
        | Action::Connector { .. }
        | Action::SecretRequest { .. }
        | Action::Outside { .. }
        | Action::Site { .. }
        | Action::Other => false,
    }
}

/// Whether what was said is a yes, and nothing besides.
pub(super) fn is_yes(said: &str, language: Language) -> bool {
    let yes: &[&str] = match language {
        Language::Pt => &["pode", "sim", "pode sim"],
        Language::Es => &["sí", "si", "adelante", "puedes"],
        Language::En => &["yes", "go ahead"],
    };
    yes.contains(&spoken_alone(said).as_str())
}

/// Whether what was said is a no, and nothing besides.
pub(super) fn is_no(said: &str, language: Language) -> bool {
    let no: &[&str] = match language {
        Language::Pt => &["não", "nao", "não pode"],
        Language::Es => &["no", "no puedes"],
        Language::En => &["no", "don t"],
    };
    no.contains(&spoken_alone(said).as_str())
}

/// Whether what was said in a meeting only gives the floor to the next.
pub(super) fn is_pass(said: &str, language: Language) -> bool {
    let pass: &[&str] = match language {
        Language::Pt => &["passa", "passa a vez", "passar a vez", "próximo", "próxima"],
        Language::Es => &["paso", "pasa", "siguiente"],
        Language::En => &["pass", "next"],
    };
    pass.contains(&spoken_alone(said).as_str())
}

/// Whether what was said only takes back what was just asked.
pub(super) fn is_drop(said: &str, language: Language) -> bool {
    let drop: &[&str] = match language {
        Language::Pt => &[
            "deixa pra lá",
            "deixa para lá",
            "deixa pra la",
            "deixa para la",
        ],
        Language::Es => &["déjalo", "dejalo", "olvídalo", "olvidalo"],
        Language::En => &["never mind", "nevermind", "forget it"],
    };
    drop.contains(&spoken_alone(said).as_str())
}

/// Which of these bots what was said asks to bring into the call, as "chama a Lia" or "call Lia":
/// only an order to call, and only by the name, so that no request to the bot is taken for it.
pub(super) fn invited(said: &str, language: Language, names: &[&str]) -> Option<usize> {
    let (verbs, articles): (&[&str], &[&str]) = match language {
        Language::Pt => (&["chama", "chame", "chamar"], &["a", "o"]),
        Language::Es => (&["llama", "llamar", "invita"], &["a"]),
        Language::En => (&["call", "invite"], &["in"]),
    };
    let said = spoken_alone(said);
    let rest = verbs.iter().find_map(|verb| said.strip_prefix(verb))?;
    let mut rest = rest.strip_prefix(' ')?;
    for article in articles {
        if let Some(after) = rest
            .strip_prefix(article)
            .and_then(|one| one.strip_prefix(' '))
        {
            rest = after;
            break;
        }
    }
    names
        .iter()
        .position(|name| rest == spoken_alone(name).as_str())
}

/// The first of these names that what was said speaks of.
pub(super) fn named(said: &str, names: &[&str]) -> Option<usize> {
    let said = format!(" {} ", spoken_alone(said));
    names
        .iter()
        .position(|name| said.contains(&format!(" {} ", spoken_alone(name))))
}

/// The words of what was said, without what the hearing puts around them.
fn spoken_alone(said: &str) -> String {
    let words: Vec<_> = said
        .split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    words.join(" ")
}

#[cfg(test)]
mod tests {
    use anarchy_engine::Deed;

    use super::*;

    #[test]
    fn only_an_order_to_call_brings_a_bot_in() {
        let names = ["Lia", "Nina"];
        let of = |said, language| invited(said, language, &names);

        assert_eq!(of("Chama a Nina.", Language::Pt), Some(1));
        assert_eq!(of("chame Lia", Language::Pt), Some(0));
        assert_eq!(of("Llama a Nina", Language::Es), Some(1));
        assert_eq!(of("Call in Lia", Language::En), Some(0));
        for said in [
            "Chama um táxi",
            "Chama a Nina amanhã às nove",
            "A Nina já chamou?",
            "Chama a Bia",
        ] {
            assert_eq!(of(said, Language::Pt), None, "{said}");
        }
    }

    #[test]
    fn a_name_is_found_as_a_whole_word() {
        assert_eq!(named("E você, Lia?", &["Ivo", "Lia"]), Some(1));
        assert_eq!(named("o livro é bom", &["Lia", "Ivo"]), None);
    }

    #[test]
    fn a_voice_allows_only_what_reads_or_looks() {
        let text = String::new;
        let browser = |deed, needs| Action::Browser {
            deed,
            on: text(),
            at: text(),
            needs,
            last: None,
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
        let spoken = |tool: &str, action| {
            may_be_spoken(&ToolCall {
                id: text(),
                tool: tool.to_owned(),
                input: serde_json::Value::Null,
                action,
                reason: None,
            })
        };
        for (action, may) in cases {
            let named = format!("{action:?}");
            assert_eq!(spoken("search_memory", action), may, "{named}");
        }
        assert!(!spoken("things_remove", Action::Own { about: text() }));
    }

    #[test]
    fn taking_back_is_the_whole_of_what_was_said() {
        for (said, language, drop) in [
            ("Deixa pra lá.", Language::Pt, true),
            ("Deixa para lá!", Language::Pt, true),
            ("Olvídalo.", Language::Es, true),
            ("Déjalo para mañana.", Language::Es, false),
            ("Never mind.", Language::En, true),
            ("Forget it", Language::En, true),
            ("Deixa pra lá, amanhã eu vejo.", Language::Pt, false),
            ("Deixa a luz acesa", Language::Pt, false),
            ("Don't forget it", Language::En, false),
        ] {
            assert_eq!(is_drop(said, language), drop, "{said}");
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
        assert!(is_no("Não.", Language::Pt) && is_no("No!", Language::En));
        assert!(!is_no("Não sei", Language::Pt));
    }
}
