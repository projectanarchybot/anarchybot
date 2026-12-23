//! The next thing to ask that an answer may suggest: its last line, between two marks, which
//! costs a few words of the answer and no call of its own. It is taken out as the answer comes,
//! and never shows as text.

const OPEN: &str = "<next>";
const CLOSE: &str = "</next>";
const LONGEST: usize = 80;

/// What a session is told, after who it is.
pub(crate) const HOW_TO_SUGGEST: &str = "When what the person may want next is plain, end your \
    answer with one line `<next>that request, as they would write it, short</next>`. Otherwise \
    write no such line.";

/// Lets an answer through, holding back what may be the start of the mark and all after it.
/// Only a mark that begins a line is one, so that an answer that speaks of it loses nothing.
#[derive(Debug, Default)]
pub(crate) struct NextAsk {
    held: String,
    /// Whether what was let through ends in the middle of a line.
    midline: bool,
}

impl NextAsk {
    /// What of the answer so far may be shown.
    pub(crate) fn pass(&mut self, piece: &str) -> String {
        self.held.push_str(piece);
        let held = &self.held;
        let starts_line = |at: usize| match at {
            0 => !self.midline,
            _ => held.as_bytes()[at - 1] == b'\n',
        };
        let mark = held
            .match_indices(OPEN)
            .map(|(at, _)| at)
            .find(|at| starts_line(*at));
        let keep = mark.unwrap_or_else(|| {
            let started = (1..OPEN.len())
                .rev()
                .find(|size| held.ends_with(&OPEN[..*size]) && starts_line(held.len() - size));
            held.len() - started.unwrap_or(0)
        });
        let shown: String = self.held.drain(..keep).collect();
        if !shown.is_empty() {
            self.midline = !shown.ends_with('\n');
        }
        shown
    }

    /// At the end: what was held that is text after all, and the suggestion, when the answer
    /// closes the mark and ends there.
    pub(crate) fn end(&mut self) -> (String, Option<String>) {
        let held = std::mem::take(&mut self.held);
        let marked = held
            .strip_prefix(OPEN)
            .and_then(|rest| rest.split_once(CLOSE))
            .filter(|(_, after)| after.trim().is_empty());
        let Some((inside, _)) = marked else {
            return (held, None);
        };
        let next: String = inside
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(LONGEST)
            .collect();
        (String::new(), Some(next).filter(|next| !next.is_empty()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mark_never_shows_however_it_is_cut() {
        let answer = "Comparei os dois.\n<next>Reserve o mais barato</next>";
        for size in 1..answer.len() {
            let mut next = NextAsk::default();
            let mut shown = String::new();
            let mut rest = answer;
            while !rest.is_empty() {
                let at = rest.floor_char_boundary(size).max(1);
                shown.push_str(&next.pass(&rest[..at]));
                rest = &rest[at..];
            }
            let (left, asked) = next.end();
            assert_eq!(shown + &left, "Comparei os dois.\n", "{size}");
            assert_eq!(asked.as_deref(), Some("Reserve o mais barato"), "{size}");
        }
    }

    #[test]
    fn what_only_looks_like_the_mark_is_text() {
        let mut next = NextAsk::default();
        let shown = next.pass("a <ne");
        let (left, asked) = next.end();
        assert_eq!((shown + &left, asked), ("a <ne".to_owned(), None));
        for told in [
            "Escreva `<next>` no fim.",
            "<next>sem fim",
            "<next>a</next>\nmais",
        ] {
            let mut next = NextAsk::default();
            let shown = next.pass(told);
            let (left, asked) = next.end();
            assert_eq!((shown + &left, asked), (told.to_owned(), None));
        }
    }
}
