//! An answer as it arrives, parted into the sentences to say, one by one, and what is for
//! reading: everything from the first list, table or code on, and the lines with addresses or
//! pictures.

use anarchy_voice::spoken::{is_item, plain};

const FENCES: [&str; 2] = ["```", "~~~"];

#[derive(Debug, Default)]
pub(super) struct Splitter {
    /// Arrived and not yet parted.
    pending: String,
    /// The pending text continues a line.
    mid_line: bool,
    /// From here on everything is shown.
    showing: bool,
    pub(super) shown: String,
}

impl Splitter {
    /// What is now whole of what there is to say.
    pub(super) fn push(&mut self, text: &str) -> Vec<String> {
        self.pending.push_str(text);
        let mut sentences = Vec::new();
        loop {
            if self.showing {
                self.shown.push_str(&self.pending);
                self.pending.clear();
                break;
            }
            if !self.mid_line {
                match begins(&self.pending) {
                    Begins::Shown => {
                        self.showing = true;
                        continue;
                    }
                    Begins::Unknown => break,
                    Begins::Said => {}
                }
            }
            let Some((end, line_ends)) = boundary(&self.pending) else {
                break;
            };
            let segment: String = self.pending.drain(..end).collect();
            self.take(&segment, &mut sentences);
            self.mid_line = !line_ends;
        }
        sentences
    }

    /// The answer ended: what was left is whole.
    pub(super) fn end(&mut self) -> Vec<String> {
        let mut sentences = Vec::new();
        let last = std::mem::take(&mut self.pending);
        match !self.mid_line && !matches!(begins(&format!("{last}\n")), Begins::Said) {
            true => self.shown.push_str(&last),
            false => self.take(&last, &mut sentences),
        }
        sentences
    }

    fn take(&mut self, segment: &str, sentences: &mut Vec<String>) {
        let segment = segment.trim().trim_start_matches(['#', '>', ' ']);
        if ["http://", "https://", "!["]
            .iter()
            .any(|mark| segment.contains(mark))
        {
            self.shown.push_str(segment);
            self.shown.push('\n');
        }
        let said = plain(segment);
        if said.chars().any(char::is_alphanumeric) {
            sentences.push(said.trim().to_owned());
        }
    }
}

enum Begins {
    Said,
    Shown,
    /// Too little has arrived to tell.
    Unknown,
}

fn begins(line: &str) -> Begins {
    let line = line.trim_start_matches([' ', '\t']);
    if line.starts_with('|') || FENCES.iter().any(|fence| line.starts_with(fence)) || is_item(line)
    {
        return Begins::Shown;
    }
    let digits = line.trim_start_matches(|letter: char| letter.is_ascii_digit());
    let may_be_mark = !line.contains('\n')
        && (FENCES.iter().any(|fence| fence.starts_with(line))
            || ["-", "*", "+", "•"].contains(&line)
            || line.len() - digits.len() <= 3 && ["", ".", ")"].contains(&digits));
    match may_be_mark {
        true => Begins::Unknown,
        false => Begins::Said,
    }
}

/// Where the first sentence or line ends, and whether the line does.
fn boundary(text: &str) -> Option<(usize, bool)> {
    let mut letters = text.char_indices().peekable();
    while let Some((at, letter)) = letters.next() {
        if letter == '\n' {
            return Some((at + 1, true));
        }
        if matches!(letter, '.' | '!' | '?' | '…')
            && let Some(&(next, after)) = letters.peek()
            && after.is_whitespace()
            && after != '\n'
        {
            return Some((next + after.len_utf8(), false));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parted(pieces: &[&str]) -> (Vec<String>, String) {
        let mut splitter = Splitter::default();
        let mut said: Vec<String> = pieces
            .iter()
            .flat_map(|piece| splitter.push(piece))
            .collect();
        said.extend(splitter.end());
        (said, splitter.shown)
    }

    #[test]
    fn says_sentence_by_sentence_until_the_first_list() {
        let (said, shown) = parted(&[
            "São 3.",
            "5 reais. Posso ",
            "**pagar** hoje?\n\n1",
            ". água\n2. luz\nDepois conto.",
        ]);
        assert_eq!(said, ["São 3.5 reais.", "Posso pagar hoje?"]);
        assert_eq!(shown, "1. água\n2. luz\nDepois conto.");
    }

    #[test]
    fn tables_code_and_addresses_are_shown() {
        let (said, shown) = parted(&["Veja:\n| a |\n|---|"]);
        assert_eq!(
            (said, shown.as_str()),
            (vec!["Veja:".to_owned()], "| a |\n|---|")
        );
        let (said, shown) = parted(&["Está em https://exemplo.test/conta. Até.\n``", "`\nx\n```"]);
        assert_eq!(said.last().map(String::as_str), Some("Até."));
        assert!(
            shown.starts_with("Está em https://exemplo.test/conta.\n"),
            "{shown}"
        );
        assert!(shown.ends_with("```\nx\n```"), "{shown}");
    }
}
