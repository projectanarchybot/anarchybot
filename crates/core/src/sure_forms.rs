//! A short list of ways of asking that the program understands by itself, in Portuguese and in
//! English. A message is taken only when it is the whole of one of them: a wrong guess is worse
//! than a request to the bot, so anything else is left to it.

/// Longer than any form: what goes beyond is not even looked at.
const LONGEST: usize = 90;
/// Words of the thing named, at most.
const MOST_WORDS: usize = 4;
const MOST_REMINDER_WORDS: usize = 8;

/// What was surely asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Sure {
    /// Put something on a list, the one named or the usual one.
    Put { title: String, list: Option<String> },
    /// Tick something off a list.
    Tick { title: String },
    Remind {
        title: String,
        hour: u8,
        minute: u8,
        tomorrow: bool,
    },
    /// What is on the calendar today.
    Today,
    /// When one appointment is.
    When { what: String },
}

/// A word, and the same without capitals.
struct Word<'a> {
    written: &'a str,
    low: String,
}

/// The forms of putting on a list, by the words before and after the thing.
const PUT: [(&[&str], &[&[&str]]); 2] = [
    (
        &["põe", "poe", "coloca", "bota", "adiciona", "anota"],
        &[
            &["na", "lista"],
            &["à", "lista"],
            &["na", "lista", "de", "compras"],
            &["na", "lista", "das", "compras"],
            &["à", "lista", "de", "compras"],
        ],
    ),
    (
        &["add", "put"],
        &[
            &["to", "the", "list"],
            &["to", "my", "list"],
            &["on", "the", "list"],
            &["on", "my", "list"],
            &["to", "the", "shopping", "list"],
            &["to", "my", "shopping", "list"],
            &["on", "the", "shopping", "list"],
            &["on", "my", "shopping", "list"],
        ],
    ),
];

/// Ways of asking what is on today, whole.
const TODAY: [&str; 16] = [
    "o que tem na agenda hoje",
    "o que tem na minha agenda hoje",
    "o que tem hoje na agenda",
    "o que tenho na agenda hoje",
    "o que tenho hoje na agenda",
    "o que tenho hoje",
    "qual é a agenda de hoje",
    "qual a agenda de hoje",
    "agenda de hoje",
    "what's on my calendar today",
    "what is on my calendar today",
    "what's on my agenda today",
    "what do i have today",
    "what's on today",
    "today's calendar",
    "today's agenda",
];

/// Words that make a request depend on something, or be more than one.
const DOUBTFUL: [&str; 25] = [
    "não", "nao", "se", "quando", "caso", "depois", "antes", "também", "tambem", "e", "ou", "nem",
    "if", "when", "then", "unless", "and", "or", "not", "don't", "dont", "after", "que", "that",
    "which",
];

fn words(text: &str) -> Vec<Word<'_>> {
    text.split_whitespace()
        .map(|written| Word {
            written,
            low: written.to_lowercase(),
        })
        .collect()
}

fn says(words: &[Word<'_>], wanted: &[&str]) -> bool {
    words.len() == wanted.len() && words.iter().zip(wanted).all(|(word, one)| word.low == *one)
}

/// The words after `start`, when the text begins with it.
fn after<'a, 'b>(words: &'b [Word<'a>], start: &[&str]) -> Option<&'b [Word<'a>]> {
    words
        .get(..start.len())
        .filter(|head| says(head, start))
        .map(|_| &words[start.len()..])
}

/// The words before `end`, when the text ends with it.
fn before<'a, 'b>(words: &'b [Word<'a>], end: &[&str]) -> Option<&'b [Word<'a>]> {
    let cut = words.len().checked_sub(end.len())?;
    says(&words[cut..], end).then(|| &words[..cut])
}

/// The thing named, when it is plainly one thing.
fn thing(words: &[Word<'_>], most: usize) -> Option<String> {
    let plain = !words.is_empty()
        && words.len() <= most
        && words.iter().all(|word| {
            !DOUBTFUL.contains(&word.low.as_str())
                && word
                    .written
                    .chars()
                    .all(|letter| letter.is_alphanumeric() || "-'.".contains(letter))
        });
    plain.then(|| {
        let named: Vec<_> = words.iter().map(|word| word.written).collect();
        named.join(" ")
    })
}

/// The article ahead of a thing is no part of its name.
fn without_article<'a, 'b>(words: &'b [Word<'a>]) -> &'b [Word<'a>] {
    const ARTICLES: [&str; 8] = ["o", "a", "os", "as", "the", "my", "um", "uma"];
    match words.split_first() {
        Some((first, rest)) if ARTICLES.contains(&first.low.as_str()) && !rest.is_empty() => rest,
        _ => words,
    }
}

fn put(words: &[Word<'_>]) -> Option<Sure> {
    let (verb, rest) = words.split_first()?;
    for (verbs, ends) in PUT {
        if !verbs.contains(&verb.low.as_str()) {
            continue;
        }
        if let Some(named) = ends.iter().find_map(|end| before(rest, end)) {
            let title = thing(without_article(named), MOST_WORDS)?;
            return Some(Sure::Put { title, list: None });
        }
        // "na lista de <nome>": a list by its name, of one word.
        let (list, head) = rest.split_last()?;
        let named = before(head, &["na", "lista", "de"])?;
        return Some(Sure::Put {
            title: thing(without_article(named), MOST_WORDS)?,
            list: Some(thing(std::slice::from_ref(list), 1)?),
        });
    }
    None
}

fn tick(words: &[Word<'_>]) -> Option<Sure> {
    const FROM: [&[&str]; 4] = [
        &["da", "lista"],
        &["da", "lista", "de", "compras"],
        &["from", "the", "list"],
        &["from", "the", "shopping", "list"],
    ];
    let trimmed = FROM.iter().find_map(|end| before(words, end));
    let words = trimmed.unwrap_or(words);
    let named = after(words, &["risca"])
        .or_else(|| {
            let rest = after(words, &["marca"])?;
            before(rest, &["como", "comprado"]).or_else(|| before(rest, &["como", "comprada"]))
        })
        .or_else(|| after(words, &["check", "off"]))
        .or_else(|| after(words, &["cross", "off"]))
        .or_else(|| after(words, &["tick", "off"]))
        .or_else(|| before(after(words, &["check"])?, &["off"]))?;
    let title = thing(without_article(named), MOST_WORDS)?;
    Some(Sure::Tick { title })
}

/// `18h`, `8h30`, `18:00`, `6pm` or `6:30am` as an hour and a minute. One that could be of the
/// morning or of the night is none.
fn hour(word: &str, english: bool) -> Option<(u8, u8)> {
    let (text, half) = match (word.strip_suffix("am"), word.strip_suffix("pm")) {
        (Some(text), _) if english => (text, Some(0)),
        (_, Some(text)) if english => (text, Some(12)),
        _ => (word, None),
    };
    let (hour, minute, marked) = match text.split_once(':') {
        Some((hour, minute)) => (hour, minute, true),
        None => match text.split_once('h').filter(|_| !english) {
            Some((hour, minute)) => (hour, minute, true),
            None => (text, "", false),
        },
    };
    let hour: u8 = hour.parse().ok().filter(|hour| *hour < 24)?;
    let minute: u8 = match minute {
        "" => 0,
        two if two.len() == 2 => two.parse().ok().filter(|minute| *minute < 60)?,
        _ => return None,
    };
    match half {
        Some(half) => (1..=12).contains(&hour).then(|| (hour % 12 + half, minute)),
        // In English an hour without am or pm is clear only past noon.
        None if english => (marked && hour > 12).then_some((hour, minute)),
        None => marked.then_some((hour, minute)),
    }
}

/// Takes the day said at the end or the start of a part, `true` for tomorrow.
fn day<'a, 'b>(words: &'b [Word<'a>]) -> (&'b [Word<'a>], bool) {
    const DAYS: [(&str, bool); 4] = [
        ("hoje", false),
        ("amanhã", true),
        ("today", false),
        ("tomorrow", true),
    ];
    let found = |word: &Word<'_>| DAYS.iter().find(|(name, _)| word.low == *name);
    if let Some((last, rest)) = words.split_last()
        && let Some((_, tomorrow)) = found(last)
    {
        return (rest, *tomorrow);
    }
    if let Some((first, rest)) = words.split_first()
        && let Some((_, tomorrow)) = found(first)
    {
        return (rest, *tomorrow);
    }
    (words, false)
}

fn remind(words: &[Word<'_>]) -> Option<Sure> {
    let portuguese = ["lembra", "lembre"].iter().find_map(|verb| {
        after(words, &["me", verb]).or_else(|| {
            let joined = format!("{verb}-me");
            after(words, &[joined.as_str()])
        })
    });
    let (rest, english) = match portuguese {
        Some(rest) => (rest, false),
        None => (after(words, &["remind", "me"])?, true),
    };
    let (at, of): (&str, &str) = if english { ("at", "to") } else { ("às", "de") };
    let (rest, mut tomorrow) = day(rest);
    // "de <coisa> às <hora>" or "às <hora> de <coisa>".
    let (named, time, extra) = if let Some(named) = after(rest, &[of]) {
        let cut = named.iter().rposition(|word| word.low == at)?;
        let [time] = &named[cut + 1..] else {
            return None;
        };
        let (named, extra) = day(&named[..cut]);
        (named, time, extra)
    } else {
        let tail = after(rest, &[at])?;
        let (time, tail) = tail.split_first()?;
        let (tail, extra) = day(tail);
        (after(tail, &[of])?, time, extra)
    };
    tomorrow |= extra;
    let (hour, minute) = hour(&time.low, english)?;
    Some(Sure::Remind {
        title: thing(named, MOST_REMINDER_WORDS)?,
        hour,
        minute,
        tomorrow,
    })
}

fn when(words: &[Word<'_>]) -> Option<Sure> {
    let rest = after(words, &["que", "horas", "é"])
        .or_else(|| after(words, &["a", "que", "horas", "é"]))
        .or_else(|| after(words, &["what", "time", "is"]))?;
    // "what time is it" asks for the clock, not for an appointment.
    if rest.first().is_some_and(|word| word.low == "it") {
        return None;
    }
    let what = thing(without_article(rest), MOST_WORDS - 1)?;
    Some(Sure::When { what })
}

/// What a message surely asks, when it is nothing but one of the forms.
pub(crate) fn recognize(text: &str) -> Option<Sure> {
    let text = text.trim();
    // Counted in bytes first, so that a long message costs nothing.
    if text.len() > 2 * LONGEST || text.chars().count() > LONGEST || text.contains('\n') {
        return None;
    }
    let question = text.ends_with('?');
    let text = text
        .strip_suffix(['?', '.', '!'])
        .unwrap_or(text)
        .trim_end();
    let words = words(text);
    let whole: Vec<_> = words.iter().map(|word| word.low.as_str()).collect();
    let whole = whole.join(" ");
    if TODAY.contains(&whole.as_str()) {
        return Some(Sure::Today);
    }
    if let Some(sure) = when(&words) {
        return Some(sure);
    }
    // Asked as a question it is not an order.
    if question {
        return None;
    }
    put(&words)
        .or_else(|| tick(&words))
        .or_else(|| remind(&words))
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    fn put_(title: &str) -> Sure {
        Sure::Put {
            title: title.to_owned(),
            list: None,
        }
    }

    fn tick_(title: &str) -> Sure {
        Sure::Tick {
            title: title.to_owned(),
        }
    }

    fn remind_(title: &str, hour: u8, minute: u8, tomorrow: bool) -> Sure {
        Sure::Remind {
            title: title.to_owned(),
            hour,
            minute,
            tomorrow,
        }
    }

    fn when_(what: &str) -> Sure {
        Sure::When {
            what: what.to_owned(),
        }
    }

    fn portuguese_taken() -> Vec<(&'static str, Sure)> {
        vec![
            ("põe leite na lista", put_("leite")),
            ("Põe leite na lista.", put_("leite")),
            ("poe pão na lista", put_("pão")),
            ("coloca ovos na lista", put_("ovos")),
            ("bota café na lista", put_("café")),
            ("adiciona arroz na lista", put_("arroz")),
            ("anota sabão na lista", put_("sabão")),
            ("põe papel toalha na lista de compras", put_("papel toalha")),
            ("põe azeite à lista", put_("azeite")),
            ("coloca queijo na lista das compras", put_("queijo")),
            (
                "põe pregos na lista de obra",
                Sure::Put {
                    title: "pregos".to_owned(),
                    list: Some("obra".to_owned()),
                },
            ),
            ("risca o leite", tick_("leite")),
            ("risca leite da lista", tick_("leite")),
            ("risca pão da lista de compras", tick_("pão")),
            ("marca leite como comprado", tick_("leite")),
            ("marca a banana como comprada", tick_("banana")),
            ("Risca o café!", tick_("café")),
            (
                "me lembra de ligar pro João às 18h",
                remind_("ligar pro João", 18, 0, false),
            ),
            (
                "me lembre de tomar o remédio às 8h30",
                remind_("tomar o remédio", 8, 30, false),
            ),
            (
                "me lembra às 18h de regar as plantas",
                remind_("regar as plantas", 18, 0, false),
            ),
            (
                "me lembra de pagar a luz amanhã às 9h",
                remind_("pagar a luz", 9, 0, true),
            ),
            (
                "me lembra de buscar a Bia às 17:15",
                remind_("buscar a Bia", 17, 15, false),
            ),
            ("lembra-me de sair às 22h", remind_("sair", 22, 0, false)),
            (
                "lembre-me de ligar às 10h hoje",
                remind_("ligar", 10, 0, false),
            ),
            (
                "me lembra amanhã às 7h de correr",
                remind_("correr", 7, 0, true),
            ),
            ("que horas é o dentista", when_("dentista")),
            ("que horas é o dentista?", when_("dentista")),
            (
                "A que horas é a reunião da escola?",
                when_("reunião da escola"),
            ),
            ("o que tem na agenda hoje?", Sure::Today),
            ("o que tenho hoje", Sure::Today),
            ("qual a agenda de hoje", Sure::Today),
            ("o que tem hoje na agenda", Sure::Today),
        ]
    }

    const PORTUGUESE_LEFT: [&str; 36] = [
        "põe leite na lista se não tiver",
        "não põe leite na lista",
        "o que é leite na lista?",
        "põe leite e pão na lista",
        "põe leite, pão na lista",
        "põe leite na lista quando acabar",
        "põe leite na lista depois",
        "põe leite na lista por favor",
        "põe leite",
        "põe na lista",
        "você põe leite na lista",
        "pode pôr leite na lista?",
        "põe leite na lista?",
        "põe o leite que acabou ontem na lista",
        "coloca leite na lista e me avisa",
        "leite na lista",
        "risca tudo da lista e começa de novo",
        "risca",
        "marca o dentista para terça",
        "marca leite como importante",
        "me lembra de ligar pro João",
        "me lembra de ligar pro João às 8",
        "me lembra de ligar pro João mais tarde",
        "me lembra de ligar às 18h se chover",
        "me lembra de ligar às 8h da noite",
        "me lembra de ligar às 25h",
        "me lembra quando chegar em casa",
        "me lembra de ligar segunda às 18h e terça",
        "que horas são?",
        "que horas é a consulta se o trem atrasar",
        "o que tem na agenda amanhã",
        "o que tem na agenda hoje e amanhã?",
        "o que tenho hoje para pagar",
        "a lista está cheia",
        "o dentista ligou hoje",
        "não me lembra de nada às 18h",
    ];

    fn english_taken() -> Vec<(&'static str, Sure)> {
        vec![
            ("add milk to the list", put_("milk")),
            ("Add milk to the list.", put_("milk")),
            ("add bread to my list", put_("bread")),
            ("put eggs on the list", put_("eggs")),
            ("put coffee on my list", put_("coffee")),
            ("add rice to the shopping list", put_("rice")),
            ("add olive oil to my shopping list", put_("olive oil")),
            (
                "put paper towels on the shopping list",
                put_("paper towels"),
            ),
            ("put soap on my shopping list", put_("soap")),
            ("add toothpaste on the list", put_("toothpaste")),
            ("add butter to my list!", put_("butter")),
            ("check off milk", tick_("milk")),
            ("check off the bread", tick_("bread")),
            ("cross off eggs", tick_("eggs")),
            ("tick off coffee from the list", tick_("coffee")),
            ("check milk off", tick_("milk")),
            ("check milk off from the shopping list", tick_("milk")),
            ("cross off the rice from the shopping list", tick_("rice")),
            (
                "remind me to call John at 6pm",
                remind_("call John", 18, 0, false),
            ),
            (
                "remind me to call John at 6:30am",
                remind_("call John", 6, 30, false),
            ),
            (
                "remind me to water the plants at 18:00",
                remind_("water the plants", 18, 0, false),
            ),
            (
                "remind me to pay the rent tomorrow at 9am",
                remind_("pay the rent", 9, 0, true),
            ),
            (
                "remind me at 7pm to feed the cat",
                remind_("feed the cat", 19, 0, false),
            ),
            ("remind me to sleep at 12am", remind_("sleep", 0, 0, false)),
            ("remind me to eat at 12pm", remind_("eat", 12, 0, false)),
            ("what time is the dentist", when_("dentist")),
            ("what time is the dentist?", when_("dentist")),
            ("what time is my school meeting?", when_("school meeting")),
            ("what's on my calendar today?", Sure::Today),
            ("what do i have today", Sure::Today),
            ("What is on my calendar today", Sure::Today),
            ("today's calendar", Sure::Today),
        ]
    }

    const ENGLISH_LEFT: [&str; 36] = [
        "add milk to the list if we are out",
        "don't add milk to the list",
        "what is milk on the list?",
        "add milk and bread to the list",
        "add milk, bread to the list",
        "add milk to the list when it runs out",
        "add milk to the list please",
        "add milk",
        "add to the list",
        "can you add milk to the list?",
        "add milk to the list?",
        "add the milk we ran out of yesterday to the list",
        "add milk to the list and tell me",
        "milk on the list",
        "add a meeting on friday",
        "check off everything and start again",
        "check off",
        "check the weather",
        "remind me to call John",
        "remind me to call John at 6",
        "remind me to call John at 6:00",
        "remind me to call John later",
        "remind me to call John at 6pm if it rains",
        "remind me to call John at 25:00",
        "remind me when i get home",
        "remind me to call John at 13pm",
        "don't remind me at 6pm to call",
        "what time is it?",
        "what time is the dentist if the train is late",
        "what's on my calendar tomorrow",
        "what's on my calendar today and tomorrow?",
        "what do i have today to pay",
        "the list is full",
        "the dentist called today",
        "add 2+2 to the list",
        "put your shoes on the floor",
    ];

    #[test]
    fn the_sure_forms_of_both_languages_are_taken() {
        for (text, wanted) in portuguese_taken().into_iter().chain(english_taken()) {
            assert_eq!(recognize(text), Some(wanted), "{text}");
        }
    }

    #[test]
    fn what_only_looks_like_one_goes_to_the_bot() {
        for text in PORTUGUESE_LEFT.iter().chain(&ENGLISH_LEFT) {
            assert_eq!(recognize(text), None, "{text}");
        }
    }

    /// Whatever is added before or after a form, the longer message is never taken as it was.
    #[test]
    fn nothing_longer_than_a_form_is_taken() {
        const MORE: [&str; 12] = [
            "por favor",
            "please",
            "e pão",
            "and bread",
            "se der",
            "if you can",
            "agora não",
            "not",
            "depois",
            ", ok",
            "\nobrigado",
            "quando puder",
        ];
        let taken = portuguese_taken().into_iter().chain(english_taken());
        for (text, wanted) in taken {
            let bare = text.trim_end_matches(['.', '?', '!']);
            for more in MORE {
                for longer in [format!("{bare} {more}"), format!("{more} {bare}")] {
                    let found = recognize(&longer);
                    assert_ne!(found.as_ref(), Some(&wanted), "{longer:?}");
                }
            }
        }
    }

    #[test]
    fn a_message_of_twenty_thousand_letters_costs_nothing() {
        let long = format!("põe {} na lista", "leite ".repeat(3_400));
        let began = Instant::now();

        for _ in 0..1_000 {
            assert_eq!(recognize(&long), None);
        }

        assert!(
            began.elapsed() < Duration::from_secs(1),
            "{:?}",
            began.elapsed()
        );
    }
}
