//! A number as a person writes it: "1.500", "1,500.75", "R$ 1,5", "-12".
//!
//! With both marks, the last one holds the decimals and the other groups the thousands; a mark
//! written twice groups. A lone mark before exactly three digits cannot be told apart: in money it
//! groups, for no money is written with thousandths, and in any other number it is what the mark is
//! in the language the person reads in. Every other lone mark holds the decimals.

use anarchy_store::Language;

/// The symbols a sum may be written with, the longer before what it holds.
const SYMBOLS: [&str; 5] = ["R$", "US$", "$", "€", "£"];

/// An amount of money.
pub(crate) fn read_amount(written: &str) -> Option<f64> {
    read(written, |_| true)
}

/// A number that is not money.
pub(crate) fn read_number(written: &str, language: Language) -> Option<f64> {
    let thousands = match language {
        Language::En => ',',
        Language::Pt | Language::Es => '.',
    };
    read(written, |mark| mark == thousands)
}

/// `groups` says whether a lone mark before three digits groups the thousands.
fn read(written: &str, groups: impl Fn(char) -> bool) -> Option<f64> {
    let tight: String = written.chars().filter(|one| !one.is_whitespace()).collect();
    let (negative, digits) = unsigned(&tight);
    let is_mark = |one: char| matches!(one, '.' | ',');
    if !digits
        .chars()
        .all(|one| one.is_ascii_digit() || is_mark(one))
    {
        return None;
    }
    let (whole, part) = match digits.rfind(is_mark) {
        None => (digits.to_owned(), ""),
        Some(at) => {
            let mark = if digits[at..].starts_with('.') {
                '.'
            } else {
                ','
            };
            let (before, after) = (&digits[..at], &digits[at + 1..]);
            let lone_three = after.len() == 3
                && (1..=3).contains(&before.len())
                && !before.starts_with('0')
                && groups(mark);
            if before.contains(mark) || (lone_three && !before.contains(is_mark)) {
                (grouped(digits, mark)?, "")
            } else {
                match before.chars().find(|one| is_mark(*one)) {
                    Some(thousands) => (grouped(before, thousands)?, after),
                    None => (before.to_owned(), after),
                }
            }
        }
    };
    let number: f64 = format!("{whole}.{part}").parse().ok()?;
    number
        .is_finite()
        .then_some(if negative { -number } else { number })
}

/// What is left without the minus and the symbol, in whichever order they were written.
fn unsigned(text: &str) -> (bool, &str) {
    match text.strip_prefix(['-', '−']) {
        Some(rest) => (true, without_symbol(rest)),
        None => {
            let rest = without_symbol(text);
            match rest.strip_prefix(['-', '−']) {
                Some(rest) => (true, rest),
                None => (false, rest),
            }
        }
    }
}

fn without_symbol(text: &str) -> &str {
    let found = SYMBOLS.iter().find_map(|symbol| {
        let before = text.strip_prefix(symbol);
        before.or_else(|| text.strip_suffix(symbol))
    });
    found.unwrap_or(text)
}

/// The digits of a whole number grouped by `mark`, in threes.
fn grouped(text: &str, mark: char) -> Option<String> {
    let mut groups = text.split(mark);
    let digits = |group: &str| group.bytes().all(|byte| byte.is_ascii_digit());
    let first = groups
        .next()
        .filter(|first| (1..=3).contains(&first.len()) && digits(first))?;
    let mut plain = first.to_owned();
    for group in groups {
        if group.len() != 3 || !digits(group) {
            return None;
        }
        plain.push_str(group);
    }
    Some(plain)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_marks_of_a_number_are_read_as_the_person_writes_them() {
        for (written, pt, en) in [
            ("1.500", 1500.0, 1.5),
            ("1,500", 1.5, 1500.0),
            ("1.500,75", 1500.75, 1500.75),
            ("1,500.75", 1500.75, 1500.75),
            ("1.5", 1.5, 1.5),
            ("1,5", 1.5, 1.5),
            ("1.234.567", 1_234_567.0, 1_234_567.0),
            ("0.500", 0.5, 0.5),
            ("1500.250", 1500.25, 1500.25),
            (".5", 0.5, 0.5),
            (" 1 500 ", 1500.0, 1500.0),
            ("-12", -12.0, -12.0),
            ("R$ -3,50", -3.5, -3.5),
            ("-US$ 3.50", -3.5, -3.5),
            ("12 €", 12.0, 12.0),
        ] {
            assert_eq!(
                read_number(written, Language::Pt),
                Some(pt),
                "{written} in pt"
            );
            assert_eq!(
                read_number(written, Language::En),
                Some(en),
                "{written} in en"
            );
        }
    }

    #[test]
    fn money_has_no_thousandths() {
        for written in ["1.500", "1,500", "R$ 1.500"] {
            assert_eq!(read_amount(written), Some(1500.0), "{written}");
        }
        assert_eq!(read_amount("1,5"), Some(1.5));
    }

    #[test]
    fn what_is_no_number_is_not_guessed() {
        for written in [
            "", "-", ".", "twelve", "12 km", "1.2.3", "1.50,000", "inf", "nan", "1e3",
        ] {
            assert_eq!(read_number(written, Language::Pt), None, "{written}");
        }
    }
}
