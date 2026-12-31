//! An answer as it is said aloud: hours, dates, money, numbers and units in words, sentence by
//! sentence. Code, tables, lists and addresses are for reading, and are left out.

use crate::protocol::Language;

/// Longer than this and a sentence is cut at a comma, so that the first sound does not wait.
const LONGEST_SENTENCE: usize = 240;
/// Digits in a row beyond this, or after a zero, are a code, said one by one.
const MOST_DIGITS_OF_A_NUMBER: usize = 12;

/// Words frequent in one language and not found in the others, but for the few that Portuguese
/// and Spanish share: there the articles and the "and" of Spanish outnumber them.
const PORTUGUESE: &[&str] = &[
    "o", "que", "não", "de", "uma", "um", "para", "com", "você", "é", "em", "os", "mais", "por",
    "seu", "sua", "já", "foi", "está", "isso", "às", "da", "na",
];
const SPANISH: &[&str] = &[
    "el", "la", "los", "las", "y", "es", "una", "del", "con", "pero", "muy", "también", "hay",
    "lo", "fue", "eso", "su", "al",
];
const ENGLISH: &[&str] = &[
    "the", "and", "to", "of", "is", "it", "you", "that", "was", "for", "on", "are", "with", "this",
    "your", "have", "i", "not", "will", "be", "what", "can",
];

/// The language a text is written in, when it shows: the one that reads it.
#[must_use]
pub fn language_of(text: &str) -> Option<Language> {
    let lists = [
        (Language::Pt, PORTUGUESE),
        (Language::Es, SPANISH),
        (Language::En, ENGLISH),
    ];
    let mut found = [0_usize; 3];
    for word in text.split(|letter: char| !letter.is_alphabetic()) {
        if word.is_empty() {
            continue;
        }
        let word = word.to_lowercase();
        for (count, (_, list)) in found.iter_mut().zip(lists) {
            *count += usize::from(list.contains(&word.as_str()));
        }
    }
    let most = found.into_iter().max().filter(|most| *most > 0)?;
    let mut with_most = lists
        .into_iter()
        .zip(found)
        .filter(|(_, count)| *count == most);
    match (with_most.next(), with_most.next()) {
        (Some(((language, _), _)), None) => Some(language),
        _ => None,
    }
}

/// The sentences to say, in order. None when there is nothing to say.
#[must_use]
pub fn sentences(text: &str, language: Language) -> Vec<String> {
    let mut sentences = Vec::new();
    for line in said(text) {
        // There is no voice of Spanish yet, and no rules to say its numbers in words: they go as
        // written, which is why the arms of English below also take it and are never reached.
        let words = match language {
            Language::Es => line,
            Language::Pt | Language::En => in_words(&line, language),
        };
        split(&words, &mut sentences);
    }
    sentences
}

/// The lines of markdown that are spoken, without the marks of it.
fn said(text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut fenced = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with("```") || line.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        if fenced || line.starts_with('|') || is_item(line) {
            continue;
        }
        let line = line.trim_start_matches(['#', '>', ' ']);
        let line = plain(line);
        if line.chars().any(char::is_alphanumeric) {
            lines.push(line);
        }
    }
    lines
}

/// Whether a line of markdown is one of a list.
#[must_use]
pub fn is_item(line: &str) -> bool {
    if ["- ", "* ", "+ ", "• "]
        .iter()
        .any(|mark| line.starts_with(mark))
    {
        return true;
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    let after = &line[digits..];
    (1..=3).contains(&digits) && (after.starts_with(". ") || after.starts_with(") "))
}

/// A line without emphasis, inline code, addresses and pictures.
#[must_use]
pub fn plain(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(first) = rest.chars().next() {
        if let Some(after) = rest.strip_prefix('`') {
            rest = after.split_once('`').map_or("", |(_, tail)| tail);
            continue;
        }
        let picture = rest.starts_with("![");
        if picture || first == '[' {
            let inside = &rest[if picture { 2 } else { 1 }..];
            let link = inside.split_once("](").and_then(|(label, tail)| {
                let (_, after) = tail.split_once(')')?;
                Some((label, after))
            });
            if let Some((label, after)) = link {
                if !picture {
                    out.push_str(&plain(label));
                }
                rest = after;
                continue;
            }
        }
        let starts_word = out
            .chars()
            .next_back()
            .is_none_or(|before| before.is_whitespace() || matches!(before, '(' | '<' | '"'));
        if starts_word {
            let word = rest.split_whitespace().next().unwrap_or_default();
            if is_address(word) {
                let kept = word.trim_end_matches(['.', ',', ';', ':', '!', '?', ')']);
                rest = &rest[kept.len()..];
                continue;
            }
        }
        if !matches!(first, '*' | '_' | '~' | '<' | '>') && !is_picture_sign(first) {
            out.push(first);
        }
        rest = &rest[first.len_utf8()..];
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_address(word: &str) -> bool {
    let word = word.trim_start_matches(['(', '<', '"']);
    word.contains("://")
        || word.starts_with("www.")
        || word
            .split_once('@')
            .is_some_and(|(who, host)| !who.is_empty() && host.contains('.'))
}

fn is_picture_sign(one: char) -> bool {
    matches!(one, '\u{2190}'..='\u{2bff}' | '\u{fe00}'..='\u{fe0f}' | '\u{1f000}'..='\u{1ffff}' | '\u{200d}')
}

fn split(line: &str, into: &mut Vec<String>) {
    let mut start = 0;
    let mut comma = None;
    let mut chars = line.char_indices().peekable();
    while let Some((at, one)) = chars.next() {
        let ends = matches!(one, '.' | '!' | '?' | '…')
            && chars.peek().is_none_or(|(_, next)| next.is_whitespace());
        let after = at + one.len_utf8();
        let cut = if ends {
            Some(after)
        } else if after - start > LONGEST_SENTENCE {
            comma
        } else {
            None
        };
        if matches!(one, ',' | ';' | ':') {
            comma = Some(after);
        }
        if let Some(cut) = cut {
            push(&line[start..cut], into);
            start = cut;
            comma = None;
        }
    }
    push(&line[start..], into);
}

fn push(sentence: &str, into: &mut Vec<String>) {
    let sentence = sentence.trim();
    if sentence.chars().any(char::is_alphanumeric) {
        into.push(sentence.to_owned());
    }
}

#[derive(Clone, Copy)]
struct Money {
    one: &'static str,
    many: &'static str,
    cent: &'static str,
    cents: &'static str,
}

fn money(sign: &str, language: Language) -> Money {
    let pt = language == Language::Pt;
    let (one, many, cent, cents) = match (sign, pt) {
        ("R$", true) => ("real", "reais", "centavo", "centavos"),
        ("R$", false) => ("real", "reais", "centavo", "centavos"),
        ("€", true) => ("euro", "euros", "cêntimo", "cêntimos"),
        ("€", false) => ("euro", "euros", "cent", "cents"),
        ("£", true) => ("libra", "libras", "pêni", "pence"),
        ("£", false) => ("pound", "pounds", "penny", "pence"),
        (_, true) => ("dólar", "dólares", "centavo", "centavos"),
        (_, false) => ("dollar", "dollars", "cent", "cents"),
    };
    Money {
        one,
        many,
        cent,
        cents,
    }
}

/// The units said after a number: the sign, then one and many in each language, and whether
/// Portuguese takes the feminine before it.
const UNITS: &[(&str, [&str; 2], [&str; 2], bool)] = &[
    (
        "km/h",
        ["quilômetro por hora", "quilômetros por hora"],
        ["kilometer per hour", "kilometers per hour"],
        false,
    ),
    ("°C", ["grau", "graus"], ["degree", "degrees"], false),
    (
        "km",
        ["quilômetro", "quilômetros"],
        ["kilometer", "kilometers"],
        false,
    ),
    (
        "cm",
        ["centímetro", "centímetros"],
        ["centimeter", "centimeters"],
        false,
    ),
    (
        "mm",
        ["milímetro", "milímetros"],
        ["millimeter", "millimeters"],
        false,
    ),
    ("kg", ["quilo", "quilos"], ["kilogram", "kilograms"], false),
    (
        "mg",
        ["miligrama", "miligramas"],
        ["milligram", "milligrams"],
        false,
    ),
    (
        "ml",
        ["mililitro", "mililitros"],
        ["milliliter", "milliliters"],
        false,
    ),
    (
        "GB",
        ["gigabyte", "gigabytes"],
        ["gigabyte", "gigabytes"],
        false,
    ),
    (
        "MB",
        ["megabyte", "megabytes"],
        ["megabyte", "megabytes"],
        false,
    ),
    (
        "KB",
        ["kilobyte", "kilobytes"],
        ["kilobyte", "kilobytes"],
        false,
    ),
    ("min", ["minuto", "minutos"], ["minute", "minutes"], false),
    ("m", ["metro", "metros"], ["meter", "meters"], false),
    ("g", ["grama", "gramas"], ["gram", "grams"], false),
    ("l", ["litro", "litros"], ["liter", "liters"], false),
    ("L", ["litro", "litros"], ["liter", "liters"], false),
];

const MONTHS: [[&str; 2]; 12] = [
    ["janeiro", "January"],
    ["fevereiro", "February"],
    ["março", "March"],
    ["abril", "April"],
    ["maio", "May"],
    ["junho", "June"],
    ["julho", "July"],
    ["agosto", "August"],
    ["setembro", "September"],
    ["outubro", "October"],
    ["novembro", "November"],
    ["dezembro", "December"],
];

/// Rewrites every run of digits of a line, with what belongs to it, in words.
fn in_words(line: &str, language: Language) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(first) = rest.chars().next() {
        let free = out
            .chars()
            .next_back()
            .is_none_or(|before| !before.is_alphanumeric());
        if free && let Some((words, after)) = read(rest, language) {
            out.push_str(&words);
            rest = after;
            // "5G" is said as two words.
            if rest.starts_with(char::is_alphabetic) {
                out.push(' ');
            }
            continue;
        }
        out.push(first);
        rest = &rest[first.len_utf8()..];
    }
    out
}

/// What begins here that has to be said otherwise, and what comes after it.
fn read(text: &str, language: Language) -> Option<(String, &str)> {
    for sign in ["R$", "US$", "$", "€", "£"] {
        if let Some(after) = text.strip_prefix(sign) {
            let after = after.trim_start();
            let (number, rest) = number(after, language)?;
            return Some((amount(&number, money(sign, language), language), rest));
        }
    }
    let negative = text.strip_prefix('-');
    let digits = negative.unwrap_or(text);
    if !digits.starts_with(|one: char| one.is_ascii_digit()) {
        return None;
    }
    if negative.is_none()
        && let Some(found) = date(digits, language).or_else(|| hour(digits, language))
    {
        return Some(found);
    }
    let (number, rest) = number(digits, language)?;
    let minus = match (negative.is_some(), language) {
        (false, _) => "",
        (true, Language::Pt) => "menos ",
        (true, Language::En | Language::Es) => "minus ",
    };
    let (words, rest) = measured(&number, rest, language);
    Some((format!("{minus}{words}"), rest))
}

struct Number {
    whole: String,
    decimals: String,
}

/// Digits with the separators of the language: thousands, then decimals.
fn number(text: &str, language: Language) -> Option<(Number, &str)> {
    let (thousands, decimal) = match language {
        Language::Pt => ('.', ','),
        Language::En | Language::Es => (',', '.'),
    };
    let mut whole = leading_digits(text).to_owned();
    if whole.is_empty() {
        return None;
    }
    let mut rest = &text[whole.len()..];
    while whole.len() <= MOST_DIGITS_OF_A_NUMBER
        && let Some(after) = rest.strip_prefix(thousands)
    {
        let group = leading_digits(after);
        if group.len() != 3 {
            break;
        }
        whole.push_str(group);
        rest = &after[3..];
    }
    let mut decimals = String::new();
    // A point also writes decimals in Portuguese text taken from elsewhere, as in "3.5".
    if let Some(after) = rest
        .strip_prefix(decimal)
        .or_else(|| rest.strip_prefix(thousands))
    {
        leading_digits(after).clone_into(&mut decimals);
        if !decimals.is_empty() {
            rest = &after[decimals.len()..];
        }
    }
    Some((Number { whole, decimals }, rest))
}

fn leading_digits(text: &str) -> &str {
    let end = text
        .find(|one: char| !one.is_ascii_digit())
        .unwrap_or(text.len());
    &text[..end]
}

fn value(digits: &str) -> Option<u64> {
    let code =
        digits.len() > MOST_DIGITS_OF_A_NUMBER || (digits.len() > 1 && digits.starts_with('0'));
    if code { None } else { digits.parse().ok() }
}

fn spelled(digits: &str, language: Language) -> String {
    let each: Vec<String> = digits
        .chars()
        .filter_map(|digit| digit.to_digit(10))
        .map(|digit| cardinal(u64::from(digit), language, false))
        .collect();
    each.join(" ")
}

fn plain_number(number: &Number, language: Language, feminine: bool) -> String {
    let mut words = value(&number.whole).map_or_else(
        || spelled(&number.whole, language),
        |value| cardinal(value, language, feminine),
    );
    if !number.decimals.is_empty() {
        let point = match language {
            Language::Pt => " vírgula ",
            Language::En | Language::Es => " point ",
        };
        words.push_str(point);
        let decimals = &number.decimals;
        match value(decimals) {
            Some(value) if language == Language::Pt => {
                words.push_str(&cardinal(value, language, false));
            }
            _ => words.push_str(&spelled(decimals, language)),
        }
    }
    words
}

/// A number and the percentage, ordinal mark or unit written after it.
fn measured<'a>(number: &Number, rest: &'a str, language: Language) -> (String, &'a str) {
    let pt = language == Language::Pt;
    if let Some(after) = rest.strip_prefix('%') {
        let percent = if pt { "por cento" } else { "percent" };
        let words = plain_number(number, language, false);
        return (format!("{words} {percent}"), after);
    }
    let whole = value(&number.whole).filter(|_| number.decimals.is_empty());
    if let Some(whole) = whole {
        let marks: &[(&str, bool)] = if pt {
            &[("º", false), ("ª", true)]
        } else {
            &[("st", false), ("nd", false), ("rd", false), ("th", false)]
        };
        for &(mark, feminine) in marks {
            if let Some(after) = rest.strip_prefix(mark)
                && ends_word(after)
                && let Some(words) = ordinal(whole, language, feminine)
            {
                return (words, after);
            }
        }
    }
    let spaced = rest.strip_prefix(' ').unwrap_or(rest);
    for (sign, in_pt, in_en, feminine) in UNITS {
        if let Some(after) = spaced.strip_prefix(sign)
            && ends_word(after)
        {
            let [one, many] = if pt { in_pt } else { in_en };
            let unit = if whole == Some(1) { one } else { many };
            let words = plain_number(number, language, *feminine);
            return (format!("{words} {unit}"), after);
        }
    }
    (plain_number(number, language, false), rest)
}

fn ends_word(after: &str) -> bool {
    after
        .chars()
        .next()
        .is_none_or(|next| !next.is_alphanumeric())
}

fn amount(number: &Number, money: Money, language: Language) -> String {
    let and = match language {
        Language::Pt => "e",
        Language::En | Language::Es => "and",
    };
    let whole = value(&number.whole);
    let cents = match number.decimals.len() {
        1 => number.decimals.parse::<u64>().ok().map(|tens| tens * 10),
        2 => number.decimals.parse().ok(),
        _ => None,
    };
    if !number.decimals.is_empty() && cents.is_none() {
        return format!("{} {}", plain_number(number, language, false), money.many);
    }
    let cents = cents.unwrap_or_default();
    let cent_words = || {
        let name = if cents == 1 { money.cent } else { money.cents };
        format!("{} {name}", cardinal(cents, language, false))
    };
    if whole == Some(0) && cents > 0 {
        return cent_words();
    }
    let name = if whole == Some(1) {
        money.one
    } else {
        money.many
    };
    let words = whole.map_or_else(
        || spelled(&number.whole, language),
        |whole| cardinal(whole, language, false),
    );
    // "dois milhões de reais"
    let round = language == Language::Pt
        && whole.is_some_and(|whole| whole >= 1_000_000 && whole % 1_000_000 == 0);
    let of = if round { "de " } else { "" };
    let mut words = format!("{words} {of}{name}");
    if cents > 0 {
        words.push_str(&format!(" {and} {}", cent_words()));
    }
    words
}

/// `14h30`, `14h`, `14:30`, with `am` or `pm` in English.
fn hour(text: &str, language: Language) -> Option<(String, &str)> {
    let hours = leading_digits(text);
    if !(1..=2).contains(&hours.len()) {
        return None;
    }
    let after = &text[hours.len()..];
    let (minutes, rest) = if let Some(after) = after.strip_prefix(':') {
        let minutes = leading_digits(after);
        if minutes.len() != 2 {
            return None;
        }
        (Some(minutes), &after[2..])
    } else {
        let after = after.strip_prefix('h')?;
        let minutes = leading_digits(after);
        match minutes.len() {
            0 => (None, after),
            2 => (
                Some(minutes),
                after[2..].strip_prefix("min").unwrap_or(&after[2..]),
            ),
            _ => return None,
        }
    };
    if !ends_word(rest) {
        return None;
    }
    let hours: u64 = hours.parse().ok().filter(|hours| *hours < 25)?;
    let minutes: u64 = match minutes {
        Some(minutes) => minutes.parse().ok().filter(|minutes| *minutes < 60)?,
        None => 0,
    };
    Some(match language {
        Language::Pt => {
            let words = if minutes == 0 {
                let name = if hours < 2 { "hora" } else { "horas" };
                format!("{} {name}", cardinal(hours, language, true))
            } else {
                format!(
                    "{} e {}",
                    cardinal(hours, language, true),
                    cardinal(minutes, language, false)
                )
            };
            (words, rest)
        }
        Language::En | Language::Es => {
            let spaced = rest.trim_start();
            let half = ["am", "pm", "AM", "PM", "a.m.", "p.m."]
                .into_iter()
                .find(|half| spaced.strip_prefix(half).is_some_and(ends_word));
            let mut words = cardinal(hours, language, false);
            match minutes {
                0 if half.is_none() => words.push_str(" o'clock"),
                0 => {}
                1..=9 => {
                    words.push_str(" oh ");
                    words.push_str(&cardinal(minutes, language, false));
                }
                _ => {
                    words.push(' ');
                    words.push_str(&cardinal(minutes, language, false));
                }
            }
            match half {
                Some(half) => {
                    let letters = if half.starts_with(['a', 'A']) {
                        " a m"
                    } else {
                        " p m"
                    };
                    words.push_str(letters);
                    (words, &spaced[half.len()..])
                }
                None => (words, rest),
            }
        }
    })
}

/// `2026-12-25`, `25/12` and `25/12/2026`. In English the month may come first, as written there.
fn date(text: &str, language: Language) -> Option<(String, &str)> {
    let first = leading_digits(text);
    let part = |text: &'_ str, between: char| -> Option<(u64, usize)> {
        let after = text.strip_prefix(between)?;
        let digits = leading_digits(after);
        Some((digits.parse().ok()?, digits.len()))
    };
    let (day, month, year, used) = if first.len() == 4 {
        let (month, m) = part(&text[4..], '-')?;
        let (day, d) = part(&text[5 + m..], '-')?;
        (m == 2 && d == 2).then_some((day, month, Some(first.parse().ok()?), 6 + m + d))?
    } else if (1..=2).contains(&first.len()) {
        let one: u64 = first.parse().ok()?;
        let (two, t) = part(&text[first.len()..], '/')?;
        let mut used = first.len() + 1 + t;
        let year = part(&text[used..], '/').and_then(|(year, digits)| {
            used += 1 + digits;
            match digits {
                2 => Some(2000 + year),
                4 => Some(year),
                _ => None,
            }
        });
        // "1/2" alone may be a half: without a year, both halves of a date have two digits.
        if year.is_none() && (first.len() != 2 || t != 2) {
            return None;
        }
        let month_first = language == Language::En && one <= 12;
        let (day, month) = if month_first { (two, one) } else { (one, two) };
        (day, month, year, used)
    } else {
        return None;
    };
    let rest = &text[used..];
    if !(1..=31).contains(&day) || !(1..=12).contains(&month) || !ends_word(rest) {
        return None;
    }
    let [in_pt, in_en] = MONTHS[usize::try_from(month - 1).ok()?];
    let mut words = match language {
        Language::Pt => {
            let day = if day == 1 {
                "primeiro".to_owned()
            } else {
                cardinal(day, language, false)
            };
            format!("{day} de {in_pt}")
        }
        Language::En | Language::Es => format!("{in_en} {}", ordinal(day, language, false)?),
    };
    if let Some(year) = year {
        let of = match language {
            Language::Pt => " de ",
            Language::En | Language::Es => ", ",
        };
        words.push_str(of);
        words.push_str(&cardinal(year, language, false));
    }
    Some((words, rest))
}

const PT_UNITS: [&str; 20] = [
    "zero",
    "um",
    "dois",
    "três",
    "quatro",
    "cinco",
    "seis",
    "sete",
    "oito",
    "nove",
    "dez",
    "onze",
    "doze",
    "treze",
    "catorze",
    "quinze",
    "dezesseis",
    "dezessete",
    "dezoito",
    "dezenove",
];
const PT_TENS: [&str; 10] = [
    "",
    "",
    "vinte",
    "trinta",
    "quarenta",
    "cinquenta",
    "sessenta",
    "setenta",
    "oitenta",
    "noventa",
];
const PT_HUNDREDS: [&str; 10] = [
    "",
    "cento",
    "duzentos",
    "trezentos",
    "quatrocentos",
    "quinhentos",
    "seiscentos",
    "setecentos",
    "oitocentos",
    "novecentos",
];
const EN_UNITS: [&str; 20] = [
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const EN_TENS: [&str; 10] = [
    "", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
];

/// A whole number in words. `feminine` changes "um", "dois" and the hundreds of Portuguese.
fn cardinal(value: u64, language: Language, feminine: bool) -> String {
    let small = |value: u64| usize::try_from(value).unwrap_or_default();
    let pt = language == Language::Pt;
    let scales = [
        (1_000_000_000, ["bilhão", "bilhões", "billion"]),
        (1_000_000, ["milhão", "milhões", "million"]),
        (1000, ["mil", "mil", "thousand"]),
    ];
    for (scale, [one, many, english]) in scales {
        if value < scale {
            continue;
        }
        let (times, rest) = (value / scale, value % scale);
        let mut words = if pt {
            match (scale, times) {
                (1000, 1) => "mil".to_owned(),
                (1000, _) => format!("{} mil", cardinal(times, language, feminine)),
                (_, 1) => format!("um {one}"),
                _ => format!("{} {many}", cardinal(times, language, false)),
            }
        } else {
            format!("{} {english}", cardinal(times, language, false))
        };
        if rest > 0 {
            // "mil e cinco", "mil e duzentos", "mil duzentos e trinta"
            let and = pt && (rest < 100 || rest % 100 == 0 && rest < 1000);
            words.push_str(if and { " e " } else { " " });
            words.push_str(&cardinal(rest, language, feminine));
        }
        return words;
    }
    if value >= 100 {
        let (hundreds, rest) = (value / 100, value % 100);
        if !pt {
            let mut words = format!("{} hundred", EN_UNITS[small(hundreds)]);
            if rest > 0 {
                words.push(' ');
                words.push_str(&cardinal(rest, language, false));
            }
            return words;
        }
        if value == 100 {
            return "cem".to_owned();
        }
        let mut words = PT_HUNDREDS[small(hundreds)].to_owned();
        if feminine && hundreds > 1 {
            words = words.replace("os", "as");
        }
        if rest > 0 {
            words.push_str(" e ");
            words.push_str(&cardinal(rest, language, feminine));
        }
        return words;
    }
    if value >= 20 {
        let (tens, unit) = (small(value / 10), value % 10);
        let words = if pt { PT_TENS[tens] } else { EN_TENS[tens] }.to_owned();
        return match unit {
            0 => words,
            _ if pt => format!("{words} e {}", cardinal(unit, language, feminine)),
            _ => format!("{words}-{}", cardinal(unit, language, false)),
        };
    }
    match value {
        1 if pt && feminine => "uma".to_owned(),
        2 if pt && feminine => "duas".to_owned(),
        _ if pt => PT_UNITS[small(value)].to_owned(),
        _ => EN_UNITS[small(value)].to_owned(),
    }
}

fn ordinal(value: u64, language: Language, feminine: bool) -> Option<String> {
    let value = usize::try_from(value)
        .ok()
        .filter(|value| (1..=31).contains(value))?;
    let (tens, unit) = (value / 10, value % 10);
    if language == Language::Pt {
        const UNIT: [&str; 10] = [
            "", "primeiro", "segundo", "terceiro", "quarto", "quinto", "sexto", "sétimo", "oitavo",
            "nono",
        ];
        const TEN: [&str; 4] = ["", "décimo", "vigésimo", "trigésimo"];
        let words: Vec<String> = [TEN[tens], UNIT[unit]]
            .into_iter()
            .filter(|word| !word.is_empty())
            .map(|word| match word.strip_suffix('o') {
                Some(stem) if feminine => format!("{stem}a"),
                _ => word.to_owned(),
            })
            .collect();
        return Some(words.join(" "));
    }
    const FIRST: [&str; 20] = [
        "",
        "first",
        "second",
        "third",
        "fourth",
        "fifth",
        "sixth",
        "seventh",
        "eighth",
        "ninth",
        "tenth",
        "eleventh",
        "twelfth",
        "thirteenth",
        "fourteenth",
        "fifteenth",
        "sixteenth",
        "seventeenth",
        "eighteenth",
        "nineteenth",
    ];
    Some(match (value, unit) {
        (..20, _) => FIRST[value].to_owned(),
        (20, _) => "twentieth".to_owned(),
        (30, _) => "thirtieth".to_owned(),
        _ => format!("{}-{}", EN_TENS[tens], FIRST[unit]),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(language: Language, cases: &[(&str, &str)]) {
        for &(written, said) in cases {
            assert_eq!(sentences(written, language).join(" "), said, "{written}");
        }
    }

    #[test]
    fn a_text_shows_its_language() {
        for (text, language) in [
            ("A conta de luz já foi paga.", Some(Language::Pt)),
            ("The bill is paid and it was cheap.", Some(Language::En)),
            (
                "La cuenta de la luz ya está pagada y es barata.",
                Some(Language::Es),
            ),
            ("Ok, 214!", None),
        ] {
            assert_eq!(language_of(text), language, "{text}");
        }
    }

    #[test]
    fn portuguese_says_numbers_in_words() {
        check(
            Language::Pt,
            &[
                ("Vence 14h30.", "Vence catorze e trinta."),
                ("às 14h", "às catorze horas"),
                ("à 1h", "à uma hora"),
                ("às 02:05", "às duas e cinco"),
                ("R$ 214,90", "duzentos e catorze reais e noventa centavos"),
                ("R$1", "um real"),
                ("R$ 0,50", "cinquenta centavos"),
                ("R$ 1.200,00", "mil e duzentos reais"),
                ("R$ 2.000.000", "dois milhões de reais"),
                ("US$ 3,5", "três dólares e cinquenta centavos"),
                ("€ 100", "cem euros"),
                (
                    "em 25/12/2026",
                    "em vinte e cinco de dezembro de dois mil e vinte e seis",
                ),
                ("dia 01/05", "dia primeiro de maio"),
                ("2026-12-09", "nove de dezembro de dois mil e vinte e seis"),
                ("subiu 9%", "subiu nove por cento"),
                ("são 3,5 kg", "são três vírgula cinco quilos"),
                ("1 km e 2 min", "um quilômetro e dois minutos"),
                ("faz -4 °C", "faz menos quatro graus"),
                (
                    "a 3ª vez no 21º andar",
                    "a terceira vez no vigésimo primeiro andar",
                ),
                (
                    "1.234.567",
                    "um milhão duzentos e trinta e quatro mil quinhentos e sessenta e sete",
                ),
                ("1005", "mil e cinco"),
                ("código 007", "código zero zero sete"),
                ("o kit A4 e o 5G", "o kit A4 e o cinco G"),
                ("meio a meio 1/2", "meio a meio um/dois"),
            ],
        );
    }

    #[test]
    fn english_says_numbers_in_words() {
        check(
            Language::En,
            &[
                ("at 2:30", "at two thirty"),
                ("at 2:05 pm.", "at two oh five p m."),
                ("at 9:00", "at nine o'clock"),
                ("$3.50", "three dollars and fifty cents"),
                ("£1", "one pound"),
                (
                    "12/25/2026",
                    "December twenty-fifth, two thousand twenty-six",
                ),
                ("2026-01-02", "January second, two thousand twenty-six"),
                ("up 9%", "up nine percent"),
                (
                    "1,234 km",
                    "one thousand two hundred thirty-four kilometers",
                ),
                ("the 1st time", "the first time"),
                ("3.14", "three point one four"),
            ],
        );
    }

    #[test]
    fn what_is_for_reading_is_left_out() {
        let answer = "## Três ideias\n\nAchei **três** presentes. Veja [o kit](https://example.com/kit).\n\n\
            - kit de ervas\n- vaso\n1. regador\n\n| item | preço |\n|---|---|\n| kit | 149 |\n\n\
            ```sh\nls -la\n```\nO endereço é https://example.com/a?b=1, ou `npm run` \
            e ana@example.com. 🌱";
        assert_eq!(
            sentences(answer, Language::Pt),
            [
                "Três ideias",
                "Achei três presentes.",
                "Veja o kit.",
                "O endereço é , ou e .",
            ],
        );
        assert!(sentences("```\ncode\n```\n- only a list", Language::En).is_empty());
    }

    #[test]
    fn a_long_sentence_is_cut_at_a_comma() {
        let long = format!("{}, {}.", "a".repeat(200), "b".repeat(100));
        let cut = sentences(&long, Language::En);
        assert_eq!(cut.len(), 2);
        assert!(cut[0].ends_with(','), "{}", cut[0]);
    }
}
