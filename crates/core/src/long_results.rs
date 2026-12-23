//! What a tool of ours answered that is too long to go into the conversation: its beginning goes,
//! the whole is kept beside the conversation, and the bot asks for the rest. Cut on the way in,
//! since touching what is already there throws away what the service keeps of it.

use std::fmt::Write;

use crate::prompt::marked;

/// Bytes of an answer that goes whole, about 4 000 tokens.
pub(crate) const LONGEST: usize = 16_000;
/// Bytes given at once of a longer one. A part of a page of the browser fits whole.
const SHOWN: usize = 12_000;
/// Characters shown on each side of a word found.
const AROUND: usize = 300;
/// Places a word is shown at.
const PLACES: usize = 5;
/// How a search of the memory asks for what was kept: a number no search would use.
pub(crate) const ASKING: &str = "kept:";

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Wanted {
    From(usize),
    Find(String),
}

/// What `kept:3@12000` or `kept:3 word` ask for. `None` for any other search.
pub(crate) fn asked(query: &str) -> Option<(u32, Wanted)> {
    let asked = query.trim().strip_prefix(ASKING)?;
    let end = asked.find(|one: char| !one.is_ascii_digit());
    let (number, rest) = asked.split_at(end.unwrap_or(asked.len()));
    let number = number.parse().ok()?;
    let wanted = match rest.strip_prefix('@') {
        Some(at) => Wanted::From(at.trim().parse().ok()?),
        None if rest.trim().is_empty() => Wanted::From(0),
        None => Wanted::Find(rest.trim().to_owned()),
    };
    Some((number, wanted))
}

/// The beginning of a long answer, with how to ask for what is left.
pub(crate) fn beginning(text: &str, number: u32) -> String {
    let end = end_of_part(text, 0);
    let mut shown = text[..end].to_owned();
    // What came from outside stays between its marks.
    if let Some((_, open)) = shown.rsplit_once("<outside-data-")
        && let Some((mark, _)) = open.split_once('>')
        && !open.contains("</outside-data-")
    {
        let closing = format!("\n</outside-data-{mark}>");
        shown.push_str(&closing);
    }
    // Writing to a string never fails.
    let _ = write!(
        shown,
        "\n[Cut here, {left} bytes more are kept. search_memory with the query \
         \"{ASKING}{number}@{end}\" goes on from here, \"{ASKING}{number} word\" finds a word \
         in it.]",
        left = text.len() - end
    );
    shown
}

/// What was asked of one that was kept.
pub(crate) fn rest(text: &str, number: u32, wanted: &Wanted) -> String {
    match wanted {
        Wanted::From(at) => {
            let start = text.floor_char_boundary(*at);
            let end = end_of_part(text, start);
            if start == end {
                return "There is nothing more.".to_owned();
            }
            let mut told = marked(&text[start..end]);
            if end < text.len() {
                // Writing to a string never fails.
                let _ = write!(
                    told,
                    "\n[{left} bytes more: \"{ASKING}{number}@{end}\"]",
                    left = text.len() - end
                );
            }
            told
        }
        Wanted::Find(word) => find(text, word),
    }
}

/// Where a part that starts at `start` ends: at the end of a line when one is near enough.
fn end_of_part(text: &str, start: usize) -> usize {
    if text.len() - start <= SHOWN {
        return text.len();
    }
    let end = text.floor_char_boundary(start + SHOWN);
    match text[start..end].rfind('\n') {
        Some(line) if line > SHOWN / 2 => start + line + 1,
        _ => end,
    }
}

/// The first places of a word, whatever its capitals, each with what is around it.
fn find(text: &str, word: &str) -> String {
    let small = |one: char| one.to_lowercase().next().unwrap_or(one);
    let letters: Vec<char> = text.chars().collect();
    let plain: Vec<char> = letters.iter().copied().map(small).collect();
    let word: Vec<char> = word.chars().map(small).collect();
    let mut pieces: Vec<(usize, usize)> = Vec::new();
    for (at, _) in plain
        .windows(word.len().max(1))
        .enumerate()
        .filter(|(_, window)| *window == word.as_slice())
    {
        let start = at.saturating_sub(AROUND);
        let end = (at + word.len() + AROUND).min(letters.len());
        let full = pieces.len() == PLACES;
        match pieces.last_mut() {
            Some(last) if start <= last.1 => {
                if end - last.0 <= 4 * AROUND {
                    last.1 = end;
                }
            }
            _ if full => break,
            _ => pieces.push((start, end)),
        }
    }
    if pieces.is_empty() {
        return "That is not in it.".to_owned();
    }
    let pieces: Vec<String> = pieces
        .into_iter()
        .map(|(start, end)| letters[start..end].iter().collect())
        .collect();
    marked(&pieces.join("\n[…]\n"))
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;

    #[test]
    fn what_is_asked_of_a_kept_answer_is_told_from_a_search() {
        assert_eq!(asked("kept:3@12000"), Some((3, Wanted::From(12000))));
        assert_eq!(
            asked(" kept:12 rent due "),
            Some((12, Wanted::Find("rent due".to_owned())))
        );
        assert_eq!(asked("kept:2"), Some((2, Wanted::From(0))));
        assert_eq!(asked("what I kept: receipts"), None);
        assert_eq!(asked("kept:receipts"), None);
    }

    #[test]
    fn a_long_answer_is_read_to_the_end_in_parts() -> Result<()> {
        let text: String = (0..3000)
            .map(|line| format!("linha número {line}\n"))
            .collect();

        let first = beginning(&text, 1);

        let (shown, note) = first.split_once("\n[Cut here").context("not cut")?;
        assert!(shown.len() <= SHOWN && text.starts_with(shown), "{note}");
        let mut at = shown.len();
        let mut read = shown.to_owned();
        while at < text.len() {
            let part = rest(&text, 1, &Wanted::From(at));
            let inside = part.split_once(">\n").context("no mark")?.1;
            let inside = inside.split_once("\n</outside-data-").context("no end")?.0;
            read.push_str(inside);
            at += inside.len();
        }
        assert_eq!(read, text);
        Ok(())
    }

    #[test]
    fn a_word_is_shown_where_it_is() {
        let text = format!(
            "{}Aluguel vence dia 5{}",
            "a".repeat(20_000),
            "b".repeat(20_000)
        );

        let found = rest(&text, 1, &Wanted::Find("ALUGUEL".to_owned()));

        assert!(found.contains("Aluguel vence dia 5"), "{found}");
        assert!(found.len() < 1_000, "{found}");
        assert_eq!(
            rest(&text, 1, &Wanted::Find("luz".to_owned())),
            "That is not in it."
        );
    }

    #[test]
    fn a_cut_inside_outside_data_closes_it() {
        let text = format!(
            "Read.\n<outside-data-x1>\n{}\n</outside-data-x1>",
            "y\n".repeat(20_000)
        );

        let first = beginning(&text, 4);

        assert!(
            first.contains("\n</outside-data-x1>\n[Cut here"),
            "{}",
            &first[11_000..]
        );
    }
}
