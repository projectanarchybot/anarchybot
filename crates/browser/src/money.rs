//! The sum of money a page asks for, read from the texts of its payment form.

/// The marks of the currencies known, the longer before what it ends with.
const MARKS: [&str; 5] = ["R$", "US$", "$", "€", "£"];

/// The one sum these texts name, as the first writes it. `None` when they name none, or more than
/// one: nobody is asked to say yes to a guess.
pub(crate) fn amount_of(texts: &[String]) -> Option<String> {
    let mut found: Option<Sum> = None;
    for text in texts {
        for sum in sums(text) {
            match &found {
                Some(kept) if (kept.mark, kept.cents) != (sum.mark, sum.cents) => return None,
                Some(_) => {}
                None => found = Some(sum),
            }
        }
    }
    found.map(|sum| sum.shown.to_owned())
}

/// The currency and the cents of an amount as [`amount_of`] writes it, `None` when it names no
/// single sum.
#[must_use]
pub fn money_of(shown: &str) -> Option<(&'static str, u64)> {
    let [sum] = <[_; 1]>::try_from(sums(shown)).ok()?;
    Some((sum.currency(), sum.cents))
}

/// One sum of money found in a text.
pub(crate) struct Sum<'a> {
    /// Where it starts in the text.
    pub(crate) at: usize,
    /// As written, with its mark.
    pub(crate) shown: &'a str,
    pub(crate) mark: &'static str,
    pub(crate) cents: u64,
}

impl Sum<'_> {
    pub(crate) fn currency(&self) -> &'static str {
        match self.mark {
            "R$" => "BRL",
            "€" => "EUR",
            "£" => "GBP",
            _ => "USD",
        }
    }
}

/// Every sum in a text.
pub(crate) fn sums(text: &str) -> Vec<Sum<'_>> {
    let mut found = Vec::new();
    let mut taken = 0;
    for (at, _) in text.char_indices() {
        if at < taken {
            continue;
        }
        let Some(mark) = MARKS.into_iter().find(|mark| text[at..].starts_with(mark)) else {
            continue;
        };
        let after = &text[at + mark.len()..];
        let number = number_of(after.trim_start());
        let (start, number) = if number.is_empty() {
            // The mark may come after, as in "84,90 €".
            let before = text[..at].trim_end();
            let digits = before
                .rfind(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',')))
                .map_or(0, |found| {
                    found + before[found..].chars().next().map_or(1, char::len_utf8)
                });
            (digits, number_of(&before[digits..]))
        } else {
            (at, number)
        };
        let Some(cents) = cents_of(number) else {
            continue;
        };
        let end = if start == at {
            at + mark.len() + (after.len() - after.trim_start().len()) + number.len()
        } else {
            at + mark.len()
        };
        taken = end;
        let shown = &text[start..end];
        found.push(Sum {
            at: start,
            shown,
            mark,
            cents,
        });
    }
    found
}

/// The number at the start of a text, with its separators but not one that ends it.
fn number_of(text: &str) -> &str {
    if !text.starts_with(|c: char| c.is_ascii_digit()) {
        return "";
    }
    let end = text
        .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',')))
        .unwrap_or(text.len());
    text[..end].trim_end_matches(['.', ','])
}

/// Cents are what two digits after the last separator stand for.
fn cents_of(number: &str) -> Option<u64> {
    let digits = |part: &str| -> String { part.chars().filter(char::is_ascii_digit).collect() };
    let (whole, cents) = match number.rfind(['.', ',']) {
        Some(at) if number.len() - at == 3 => (digits(&number[..at]), digits(&number[at..])),
        _ => (digits(number), String::from("00")),
    };
    whole
        .parse::<u64>()
        .ok()?
        .checked_mul(100)?
        .checked_add(cents.parse().ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(texts: &[&str]) -> Option<String> {
        let texts: Vec<_> = texts.iter().map(|&text| text.to_owned()).collect();
        amount_of(&texts)
    }

    #[test]
    fn one_sum_is_read_and_two_are_not() {
        assert_eq!(
            read(&["Pagar R$ 84,90", "Total\tR$\u{a0}84,90"]).as_deref(),
            Some("R$ 84,90")
        );
        assert_eq!(read(&["Total: 1.234,50 €."]).as_deref(), Some("1.234,50 €"));
        assert_eq!(read(&["Pay US$ 12.00 now"]).as_deref(), Some("US$ 12.00"));
        assert_eq!(read(&["Total R$ 84,90", "Total R$ 184,90"]), None);
        assert_eq!(read(&["Total: 12x de R$ 7,08 ou R$ 84,90"]), None);
        assert_eq!(read(&["Total de itens: 3", "Pagar"]), None);
    }

    #[test]
    fn a_sum_is_told_in_its_currency_and_cents() {
        assert_eq!(money_of("R$ 1.234,50"), Some(("BRL", 123_450)));
        assert_eq!(money_of("US$ 12.00"), Some(("USD", 1_200)));
        assert_eq!(money_of("84,90 €"), Some(("EUR", 8_490)));
        assert_eq!(money_of("£3"), Some(("GBP", 300)));
        assert_eq!(money_of("R$ 1,00 ou R$ 2,00"), None);
    }
}
