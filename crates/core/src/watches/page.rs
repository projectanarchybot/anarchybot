//! What code reads of a watched page: the words it shows, without its menus and adverts, the price
//! it asks and the lines about what is looked for. No model is asked.

use anarchy_store::Price;
use serde_json::Value;

/// Characters of the lines that are kept and told.
const LONGEST_EXCERPT: usize = 2_000;
/// Lines after one that has what is looked for, which still speak of it.
const AFTER: usize = 3;

/// Parts of a page that are not about its subject.
const SKIPPED: [&str; 10] = [
    "script", "style", "noscript", "template", "svg", "nav", "aside", "footer", "header", "iframe",
];
/// Words of a class or of an id that mark an advert.
const ADVERTS: [&str; 9] = [
    "ad",
    "ads",
    "advert",
    "advertisement",
    "anuncio",
    "banner",
    "promo",
    "publicidade",
    "sponsored",
];
/// Elements that close themselves.
const VOID: [&str; 12] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "wbr",
];
/// Elements that begin a line of their own.
const BLOCKS: [&str; 17] = [
    "address", "article", "br", "dd", "div", "dt", "h1", "h2", "h3", "h4", "li", "main", "p",
    "section", "table", "tr", "ul",
];

/// What a page shows.
#[derive(Debug, Default)]
pub(crate) struct Shown {
    lines: Vec<String>,
    /// The price the page declares for machines, which is surer than one in its words.
    declared: Option<Price>,
}

impl Shown {
    pub(crate) fn of(html: &str) -> Self {
        let mut shown = Self::default();
        // The names of the elements that are open, and whether each hides what is inside.
        let mut open: Vec<(String, bool)> = Vec::new();
        let mut line = String::new();
        let mut rest = html;
        while let Some(at) = rest.find('<') {
            if !open.iter().any(|(_, hidden)| *hidden) {
                line.push_str(&rest[..at]);
            }
            rest = &rest[at..];
            if let Some(comment) = rest.strip_prefix("<!--") {
                rest = comment.split_once("-->").map_or("", |(_, after)| after);
                continue;
            }
            let Some(end) = end_of_tag(rest) else {
                break;
            };
            let tag = &rest[1..end];
            rest = &rest[end + 1..];
            let closing = tag.starts_with('/');
            let name: String = tag
                .trim_start_matches('/')
                .chars()
                .take_while(char::is_ascii_alphanumeric)
                .collect::<String>()
                .to_ascii_lowercase();
            if BLOCKS.contains(&name.as_str()) {
                shown.end_line(&mut line);
            }
            if closing {
                if let Some(at) = open.iter().rposition(|(one, _)| *one == name) {
                    open.truncate(at);
                }
                continue;
            }
            // What is inside of these is not markup.
            if matches!(name.as_str(), "script" | "style") {
                let close = format!("</{name}");
                let inside = rest.find(&close).unwrap_or(rest.len());
                if tag.contains("ld+json") {
                    shown.declare(&rest[..inside]);
                }
                rest = &rest[inside..];
                open.push((name, true));
                continue;
            }
            if name.is_empty() || tag.ends_with('/') || VOID.contains(&name.as_str()) {
                line.push(' ');
                continue;
            }
            let hidden = SKIPPED.contains(&name.as_str()) || is_advert(tag);
            open.push((name, hidden));
            line.push(' ');
        }
        if !open.iter().any(|(_, hidden)| *hidden) {
            line.push_str(rest);
        }
        shown.end_line(&mut line);
        shown
    }

    fn end_line(&mut self, line: &mut String) {
        let text = decoded(line);
        let words: Vec<_> = text.split_whitespace().collect();
        if !words.is_empty() {
            self.lines.push(words.join(" "));
        }
        line.clear();
    }

    /// Takes the price of what a page declares, in the words of the search engines.
    fn declare(&mut self, json: &str) {
        if self.declared.is_none() {
            self.declared = serde_json::from_str::<Value>(json)
                .ok()
                .and_then(|value| offer(&value));
        }
    }

    /// The lines about `look_for`, or all of them when nothing is looked for. Empty when what is
    /// looked for is not there.
    fn about(&self, look_for: Option<&str>) -> Vec<&str> {
        let Some(look_for) = look_for.map(str::to_lowercase) else {
            return self.lines.iter().map(String::as_str).collect();
        };
        let mut about = Vec::new();
        let mut until = 0;
        let words: Vec<_> = look_for.split_whitespace().collect();
        for (at, line) in self.lines.iter().enumerate() {
            let lower = line.to_lowercase();
            if words.iter().all(|word| lower.contains(word)) {
                until = at + AFTER + 1;
            }
            if at < until {
                about.push(line.as_str());
            }
        }
        about
    }

    /// The words it shows, a line each.
    pub(crate) fn text(&self) -> String {
        self.lines.join("\n")
    }

    /// The price of what is looked for.
    pub(crate) fn price(&self, look_for: Option<&str>) -> Option<Price> {
        let declared = self.declared.clone().filter(|_| look_for.is_none());
        declared.or_else(|| self.about(look_for).into_iter().find_map(price_in))
    }

    /// The lines about it without their dates and hours, which change by themselves.
    pub(crate) fn lasting(&self, look_for: Option<&str>) -> String {
        let lasting = self.about(look_for).into_iter().map(without_times);
        let lines: Vec<_> = lasting.filter(|line| !line.is_empty()).collect();
        lines.join("\n").chars().take(LONGEST_EXCERPT).collect()
    }
}

/// Where the tag that begins `text` ends, past what is between quotes.
fn end_of_tag(text: &str) -> Option<usize> {
    let mut quote = None;
    text.char_indices().skip(1).find_map(|(at, one)| {
        match quote {
            Some(open) if one == open => quote = None,
            Some(_) => {}
            None if matches!(one, '"' | '\'') => quote = Some(one),
            None if one == '>' => return Some(at),
            None => {}
        }
        None
    })
}

fn is_advert(tag: &str) -> bool {
    let lower = tag.to_ascii_lowercase();
    ["class=", "id="].iter().any(|attribute| {
        lower.match_indices(attribute).any(|(at, _)| {
            let value = &lower[at + attribute.len()..];
            let value = match value.chars().next() {
                Some(quote @ ('"' | '\'')) => value[1..].split(quote).next(),
                _ => value.split_whitespace().next(),
            };
            value
                .unwrap_or_default()
                .split(|one: char| !one.is_ascii_alphanumeric())
                .any(|word| ADVERTS.contains(&word))
        })
    })
}

fn decoded(text: &str) -> String {
    text.replace("&nbsp;", " ")
        .replace("&#160;", " ")
        .replace('\u{a0}', " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&euro;", "€")
        .replace("&pound;", "£")
        .replace("&amp;", "&")
}

/// The first price of a declared offer, wherever it is in what was declared.
fn offer(value: &Value) -> Option<Price> {
    match value {
        Value::Array(many) => many.iter().find_map(offer),
        Value::Object(fields) => {
            let price = ["price", "lowPrice"]
                .iter()
                .find_map(|name| fields.get(*name));
            let currency = fields.get("priceCurrency").and_then(Value::as_str);
            if let (Some(price), Some(currency)) = (price, currency) {
                let written = price
                    .as_str()
                    .map_or_else(|| price.to_string(), str::to_owned);
                return Some(Price {
                    cents: cents(&written)?,
                    currency: currency.to_ascii_uppercase(),
                });
            }
            fields.values().find_map(offer)
        }
        _ => None,
    }
}

/// How each currency is written beside a number. The longer marks come first.
const MARKS: [(&str, &str); 6] = [
    ("US$", "USD"),
    ("R$", "BRL"),
    ("€", "EUR"),
    ("£", "GBP"),
    ("USD", "USD"),
    ("$", "USD"),
];

/// The first price written in a line.
fn price_in(line: &str) -> Option<Price> {
    price_at(line).map(|(_, price)| price)
}

/// The same, with where in the line it ends.
pub(crate) fn price_at(line: &str) -> Option<(usize, Price)> {
    let found = MARKS.iter().filter_map(|(mark, currency)| {
        line.match_indices(mark).find_map(|(at, _)| {
            let marked = at + mark.len();
            let after = line[marked..].trim_start();
            let (end, number) = match leading_number(after) {
                Some(number) => (line.len() - after.len() + number.len(), number),
                None => (marked, trailing_number(line[..at].trim_end())?),
            };
            Some((at, mark.len(), end, cents(number)?, *currency))
        })
    });
    // The first in the line, and of the marks that begin there the longest.
    let (_, _, end, cents, currency) =
        found.min_by_key(|(at, length, ..)| (*at, usize::MAX - length))?;
    let price = Price {
        cents,
        currency: currency.to_owned(),
    };
    Some((end, price))
}

fn is_of_number(one: char) -> bool {
    one.is_ascii_digit() || matches!(one, '.' | ',')
}

fn leading_number(text: &str) -> Option<&str> {
    let end = text.find(|one| !is_of_number(one)).unwrap_or(text.len());
    let number = text[..end].trim_end_matches(['.', ',']);
    number
        .starts_with(|one: char| one.is_ascii_digit())
        .then_some(number)
}

fn trailing_number(text: &str) -> Option<&str> {
    let start = text.rfind(|one| !is_of_number(one));
    let start = start.map_or(0, |at| {
        at + text[at..].chars().next().map_or(1, char::len_utf8)
    });
    let number = text[start..].trim_start_matches(['.', ',']);
    number
        .ends_with(|one: char| one.is_ascii_digit())
        .then_some(number)
}

/// A number as it is written in either way of putting the comma, in hundredths.
fn cents(written: &str) -> Option<i64> {
    let (whole, part) = match written.rfind(['.', ',']) {
        // Two digits or one after the last mark are cents; three are thousands.
        Some(at) if written.len() - at - 1 < 3 => (&written[..at], &written[at + 1..]),
        _ => (written, ""),
    };
    let whole: String = whole.chars().filter(char::is_ascii_digit).collect();
    let whole: i64 = whole.parse().ok()?;
    let part: i64 = match part.len() {
        0 => 0,
        1 => part.parse::<i64>().ok()? * 10,
        _ => part.parse().ok()?,
    };
    whole.checked_mul(100)?.checked_add(part)
}

const MONTHS: [&str; 24] = [
    "janeiro",
    "fevereiro",
    "março",
    "abril",
    "maio",
    "junho",
    "julho",
    "agosto",
    "setembro",
    "outubro",
    "novembro",
    "dezembro",
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

/// A line without the words that say a day or an hour.
fn without_times(line: &str) -> String {
    let words: Vec<_> = line.split_whitespace().collect();
    let kept = words.iter().enumerate().filter(|(at, word)| {
        let bare = word.trim_matches(|one: char| !one.is_alphanumeric());
        let near_month = [
            at.checked_sub(2),
            at.checked_sub(1),
            Some(at + 1),
            Some(at + 2),
        ]
        .into_iter()
        .flatten()
        .filter_map(|at| words.get(at))
        .any(|word| MONTHS.contains(&word.to_lowercase().as_str()));
        let digits = bare.chars().filter(char::is_ascii_digit).count();
        let marked = bare.contains(['/', ':', 'h']) && digits > 0 && digits + 4 >= bare.len();
        let year = digits == 4 && bare.len() == 4 && bare.starts_with("20");
        let day_of_month = digits > 0 && digits == bare.len() && near_month;
        !(marked || year || day_of_month || MONTHS.contains(&bare.to_lowercase().as_str()))
    });
    kept.map(|(_, word)| *word).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;

    fn money(cents: i64, currency: &str) -> Price {
        Price {
            cents,
            currency: currency.to_owned(),
        }
    }

    const PAGE: &str = "<html><head><style>.a{}</style><script>var x = 'R$ 1';</script></head>
        <body><header>Loja R$ 5</header><div class=\"ad banner\">Só hoje: R$ 9,90</div>
        <aside><p>Anúncio R$ 2</p></aside>
        <main><h1>Passagem para Recife</h1><p>Ida e volta por <b>R$&nbsp;1.842,50</b></p>
        <p>Atualizado em 22/12/2026 às 09:41</p></main></body></html>";

    #[test]
    fn the_price_is_the_one_of_the_subject_and_not_of_an_advert() {
        let shown = Shown::of(PAGE);

        assert_eq!(shown.price(None), Some(money(184_250, "BRL")));
        assert_eq!(shown.price(Some("ida volta")), Some(money(184_250, "BRL")));
        assert_eq!(shown.price(Some("hotel")), None);
    }

    #[test]
    fn a_page_that_changes_only_its_date_or_its_adverts_reads_the_same() {
        let other = PAGE
            .replace("22/12/2026 às 09:41", "03/01/2027 às 18:00")
            .replace("R$ 9,90", "R$ 1,00")
            .replace("Anúncio", "Outro anúncio");
        let changed = PAGE.replace("1.842,50", "1.790");

        let of = |page: &str| Shown::of(page).lasting(Some("passagem"));

        assert_eq!(of(PAGE), of(&other));
        assert_ne!(of(PAGE), of(&changed));
    }

    #[test]
    fn prices_are_read_in_each_way_of_writing() {
        for (line, expected) in [
            ("R$ 612", money(61_200, "BRL")),
            ("por US$ 1,234.56 hoje", money(123_456, "USD")),
            ("$12.5", money(1_250, "USD")),
            ("12,50 €", money(1_250, "EUR")),
            ("De £1.000 por £900.", money(100_000, "GBP")),
        ] {
            assert_eq!(price_in(line), Some(expected), "{line}");
        }
        assert_eq!(price_in("12 vagas"), None);
    }

    #[test]
    fn what_a_page_declares_comes_before_its_words() -> Result<()> {
        let page = r#"<script type="application/ld+json">
            [{"@type":"Product","offers":{"price":"534.00","priceCurrency":"brl"}}]</script>
            <p>Antes R$ 612</p>"#;

        let price = Shown::of(page).price(None).context("no price")?;

        assert_eq!(price, money(53_400, "BRL"));
        Ok(())
    }
}
