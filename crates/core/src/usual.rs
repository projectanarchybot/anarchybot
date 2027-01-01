//! What a person asks a bot again and again, offered to who comes back after hours and only
//! greets. Found by counting what they themselves wrote: no model is asked and no word spent.

use std::collections::{HashMap, HashSet};

use anarchy_store::{ConversationId, Mask, PersonId, SaidBefore, plain};
use jiff::{Timestamp, tz::TimeZone};

use crate::{Core, CoreError, now};

const HOUR: i64 = 60 * 60 * 1000;
/// As long as a person was away for a greeting to be a coming back.
const AWAY_MS: i64 = 4 * HOUR;
/// What was asked longer ago is no habit any more.
const LOOKED_BACK_MS: i64 = 90 * 24 * HOUR;
/// Fewer words than these are a yes, a thanks or half a sentence.
const FEWEST_WORDS: usize = 3;
/// A longer one does not read on a button.
const LONGEST: usize = 120;
/// Digits that may be a card, a phone or a code.
const MOST_DIGITS: usize = 7;
/// Words that stand next to a secret.
const SECRET: [&str; 3] = ["senha", "password", "contrasena"];
/// Offered at once, and the fewest worth offering.
const MOST: usize = 3;
const FEWEST: usize = 2;
/// An hour of the day this near to now counts as the same.
const NEAR_MINUTES: i32 = 2 * 60;

/// The greetings of the three languages, without accents.
const GREETINGS: [&str; 30] = [
    "oi",
    "oie",
    "ola",
    "opa",
    "e ai",
    "eai",
    "bom dia",
    "boa tarde",
    "boa noite",
    "tudo bem",
    "tudo bom",
    "como vai",
    "hi",
    "hello",
    "hey",
    "good morning",
    "good afternoon",
    "good evening",
    "how are you",
    "hola",
    "buenos dias",
    "buen dia",
    "buenas",
    "buenas tardes",
    "buenas noches",
    "que tal",
    "como estas",
    "como esta",
    "good day",
    "salve",
];

/// The words of a text, small and without accents: what makes two requests the same one.
fn words(text: &str) -> Vec<String> {
    text.split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| {
            word.chars()
                .flat_map(char::to_lowercase)
                .map(plain)
                .collect()
        })
        .collect()
}

/// The words without letters said twice in a row, so that "Oiii!" is "oi". Only to know a
/// greeting: in a request it would take 100 for 10.
fn drawled(text: &str) -> Vec<String> {
    let mut words = words(text);
    for word in &mut words {
        let mut letters: Vec<char> = word.chars().collect();
        letters.dedup();
        *word = letters.into_iter().collect();
    }
    words
}

/// Whether a message is a greeting and nothing else: the name of the bot may be in it.
fn only_greets(text: &str, name: &str) -> bool {
    let name = drawled(name);
    let said: Vec<String> = drawled(text)
        .into_iter()
        .filter(|word| !name.contains(word))
        .collect();
    let greetings: Vec<Vec<String>> = GREETINGS.iter().map(|one| drawled(one)).collect();
    let mut at = 0;
    while at < said.len() {
        // The longest that fits, so that "buenas tardes" is not "buenas" and a stray word.
        let fits = greetings
            .iter()
            .filter(|one| said[at..].starts_with(one))
            .map(Vec::len)
            .max();
        let Some(fits) = fits else {
            return false;
        };
        at += fits;
    }
    at > 0
}

/// Whether it may be shown again as a request: whole, short, and nothing that may be a secret.
fn offerable(text: &str, mask: &Mask) -> bool {
    let said = words(text);
    said.len() >= FEWEST_WORDS
        && text.chars().count() <= LONGEST
        && !text.contains('\n')
        && text.chars().filter(char::is_ascii_digit).count() <= MOST_DIGITS
        && !said.iter().any(|word| SECRET.contains(&word.as_str()))
        && matches!(mask.apply(text), std::borrow::Cow::Borrowed(_))
}

/// Minutes since midnight and the day of the week.
fn moment(at: i64, zone: &TimeZone) -> Option<(jiff::civil::Date, i32, i8)> {
    let zoned = Timestamp::from_millisecond(at)
        .ok()?
        .to_zoned_datetime(zone.clone());
    let minutes = i32::from(zoned.hour()) * 60 + i32::from(zoned.minute());
    let weekday = zoned.weekday().to_monday_one_offset();
    Some((zoned.date(), minutes, weekday))
}

/// The requests asked on more than one day, the most usual first: each day counts once, and once
/// more when it was near this hour or on this day of the week. `said` is newest first, to the bot
/// of this name. All of them come, for whoever counts them for something else.
fn repeated(
    said: &[SaidBefore],
    name: &str,
    now: i64,
    zone: &TimeZone,
    mask: &Mask,
) -> Vec<String> {
    let Some((_, minutes, weekday)) = moment(now, zone) else {
        return Vec::new();
    };
    #[derive(Default)]
    struct Asked<'a> {
        text: &'a str,
        at: i64,
        days: HashSet<jiff::civil::Date>,
        near: HashSet<jiff::civil::Date>,
    }
    let mut asked: HashMap<Vec<String>, Asked> = HashMap::new();
    let requests = said
        .iter()
        .filter(|one| offerable(&one.text, mask) && !only_greets(&one.text, name));
    for one in requests {
        let Some((day, then, on)) = moment(one.at, zone) else {
            continue;
        };
        let request = asked.entry(words(&one.text)).or_default();
        if request.text.is_empty() {
            (request.text, request.at) = (one.text.trim(), one.at);
        }
        request.days.insert(day);
        let apart = (then - minutes).rem_euclid(24 * 60);
        if apart.min(24 * 60 - apart) <= NEAR_MINUTES || on == weekday {
            request.near.insert(day);
        }
    }
    let mut usual: Vec<Asked> = asked
        .into_values()
        .filter(|request| request.days.len() > 1)
        .collect();
    usual.sort_by_key(|request| {
        let score = request.days.len() + request.near.len();
        (std::cmp::Reverse(score), std::cmp::Reverse(request.at))
    });
    usual
        .into_iter()
        .map(|request| request.text.to_owned())
        .collect()
}

impl Core {
    /// What `person` may want to ask with one touch, when their last message in a conversation was
    /// only a greeting to a bot they had not written to for hours. Empty otherwise.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn usual(
        &self,
        conversation_id: ConversationId,
        person: PersonId,
    ) -> Result<Vec<String>, CoreError> {
        let store = &self.inner.store;
        let Some(last) = store.last_said(conversation_id, person.clone()).await? else {
            return Ok(Vec::new());
        };
        let team = self.inner.team_of(Some(person.clone())).await?;
        let Some(bot) = team.iter().find(|agent| agent.id == last.agent_id) else {
            return Ok(Vec::new());
        };
        if !only_greets(&last.text, &bot.profile.name) {
            return Ok(Vec::new());
        }
        let now = now();
        let said = store
            .said_to(
                last.agent_id,
                person.clone(),
                now - LOOKED_BACK_MS,
                last.seq,
            )
            .await?;
        if said
            .first()
            .is_some_and(|before| last.at - before.at < AWAY_MS)
        {
            return Ok(Vec::new());
        }
        let (zone, _) = self.inner.zone_of(Some(person)).await?;
        let mut usual = repeated(&said, &bot.profile.name, now, &zone, &store.mask());
        if usual.len() < FEWEST {
            usual.clear();
        }
        usual.truncate(MOST);
        Ok(usual)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Noon of a Thursday, UTC.
    const NOW: i64 = 1_798_718_400_000;
    const DAY: i64 = 24 * HOUR;

    fn said(text: &str, days_ago: i64) -> SaidBefore {
        SaidBefore {
            text: text.to_owned(),
            at: NOW - days_ago * DAY,
        }
    }

    /// A greeting taken for a request would bury what was asked under buttons of other things.
    #[test]
    fn a_greeting_with_a_request_after_it_is_not_only_a_greeting() {
        for greeting in [
            "oi",
            "Olá!",
            "bom dia 👋",
            "Oiii Lia",
            "boa tarde, tudo bem?",
            "hi",
            "good morning",
            "¡Hola! ¿Qué tal?",
            "buenos días",
        ] {
            assert!(only_greets(greeting, "Lia"), "{greeting}");
        }
        for not in [
            "oi, me lembra de pagar a luz",
            "bom dia, o que tenho hoje?",
            "hi there, book it",
            "hola, pon una alarma",
            "Lia",
            "👋",
            "",
            "bom",
        ] {
            assert!(!only_greets(not, "Lia"), "{not}");
        }
    }

    /// Asked twice on one day is one errand, not a habit.
    #[test]
    fn only_what_was_asked_on_different_days_counts() {
        let history = [
            said("o que tenho na agenda hoje", 1),
            said("O que tenho na agenda hoje?", 2),
            said("me conta as notícias do dia", 3),
            said("me conta as notícias do dia", 3),
            said("quanto gastei nesta semana", 4),
            said("quanto gastei nesta semana", 5),
            said("quanto gastei nesta semana", 6),
            said("bom dia, tudo bem", 1),
            said("bom dia, tudo bem", 2),
        ];

        let usual = repeated(&history, "Lia", NOW, &TimeZone::UTC, &Mask::default());

        // More days first, and in the words of the latest time.
        assert_eq!(
            usual,
            ["quanto gastei nesta semana", "o que tenho na agenda hoje"]
        );
    }

    /// One button for two amounts would send the wrong one with a touch.
    #[test]
    fn requests_that_differ_in_a_number_are_not_the_same_one() {
        let history = [
            said("manda 10 reais para a Ana", 1),
            said("manda 100 reais para a Ana", 2),
        ];

        assert!(repeated(&history, "Lia", NOW, &TimeZone::UTC, &Mask::default()).is_empty());
    }

    /// A button shows its words to whoever looks at the screen.
    #[test]
    fn nothing_that_may_be_a_secret_is_offered() {
        let mask = Mask::new(["girassol".to_owned()]);
        for secret in [
            "manda o girassol para o banco",
            "minha senha do banco é abc",
            "my password for the bank is abc",
            "paga com o cartão 4111 1111 1111 1111",
        ] {
            let history = [said(secret, 1), said(secret, 2)];
            assert!(
                repeated(&history, "Lia", NOW, &TimeZone::UTC, &mask).is_empty(),
                "{secret}"
            );
        }
    }
}
