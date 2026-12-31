//! How to use the program, told to whoever asks a bot: the short answers of its Help, read from
//! the same files the screen shows. They go only when asked for, never with every request.

use std::{collections::BTreeMap, fmt::Write as _};

use anarchy_engine::OfferedTool;
use anarchy_store::Language;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::toolbox::own_use;

pub(crate) const PROGRAM_HELP: &str = "program_help";

#[derive(Debug, Deserialize)]
pub(crate) struct Asked {
    language: Option<Language>,
}

#[derive(Debug, Deserialize)]
pub(crate) enum HelpRequest {
    #[serde(rename = "program_help")]
    Help(Asked),
}

impl HelpRequest {
    /// `None` for another tool.
    pub(crate) fn parse(tool: &str, input: &Value) -> Option<Result<Self, String>> {
        own_use(&[PROGRAM_HELP], tool, input)
    }

    pub(crate) fn answers(self) -> String {
        let Self::Help(asked) = self;
        let file = asked.language.unwrap_or(Language::Pt).pick(
            include_str!("../../../web/src/lib/words/pages/help-pt.json"),
            include_str!("../../../web/src/lib/words/pages/help-es.json"),
            include_str!("../../../web/src/lib/words/pages/help-en.json"),
        );
        // Ours, and held to its shape by a test.
        let answers: BTreeMap<String, Answer> = serde_json::from_str(file).unwrap_or_default();
        answers.values().fold(String::new(), |mut told, one| {
            // Writing to a text does not fail.
            let _ = writeln!(told, "{}\n{}\n", one.name, one.text);
            told
        })
    }
}

#[derive(Debug, Deserialize)]
struct Answer {
    name: String,
    text: String,
}

pub(crate) fn program_help_tool() -> OfferedTool {
    OfferedTool::new(
        PROGRAM_HELP,
        "When the person asks how to do something in this program (anarchy): the short answers \
         of its Help, in the language given.",
        &[(
            "language",
            json!({"type": "string", "enum": ["pt", "en", "es"]}),
        )],
        &[],
    )
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;
    use crate::toolbox::told_size;

    fn answers(language: &str) -> Result<String> {
        let input = json!({"language": language});
        let request = HelpRequest::parse(PROGRAM_HELP, &input).context("not ours")?;
        Ok(request.map_err(anyhow::Error::msg)?.answers())
    }

    /// Catches a file of answers that stopped being read, which would answer with nothing.
    #[test]
    fn each_language_answers_its_twelve_questions() -> Result<()> {
        for (language, question) in [
            ("pt", "Como crio um bot?"),
            ("en", "How do I create a bot?"),
            ("es", "¿Cómo creo un bot?"),
        ] {
            let told = answers(language)?;

            assert!(told.contains(question), "{told}");
            assert_eq!(told.split_terminator("\n\n").count(), 12, "{told}");
        }
        Ok(())
    }

    /// Every turn carries it.
    #[test]
    fn what_it_adds_to_a_turn_stays_small() {
        assert!(told_size(&[program_help_tool()]) < 900);
    }
}
