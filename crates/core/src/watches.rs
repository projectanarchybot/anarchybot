//! What is watched: a routine that remembers what it last saw. The page is read by code, and the
//! bot is only asked when what matters changed. News of what the person likes is searched by the
//! bot, which is told what it already brought.

pub(crate) mod page;
pub(crate) mod tools;

use anarchy_store::{
    Language, News, PersonId, Price, Routine, RoutinePlan, Trouble, Watch, WatchKind, WatchState,
    When,
};
use anarchy_tools::unseen::in_page;
use sha2::{Digest, Sha256};

use crate::{
    CoreError, Event, Inner, notices::Happened, prompt::cut_line, routines::Found, vault::hex,
};
pub(crate) use page::Shown;

/// Watches one person may have.
const MOST: u32 = 20;
/// The least time between two looks, in minutes: a site is not to be hammered.
const LEAST_MINUTES: u32 = 60;
/// Characters of what a watch is told apart by.
const LONGEST_WORDS: usize = 120;
const HOUR: i64 = 60 * 60 * 1000;
/// The longest a site that does not answer is left alone.
const LONGEST_BACKOFF: i64 = 7 * 24 * HOUR;
/// Looks in a row that fail before the person is told.
const TOLD_AFTER: u8 = 2;
/// Characters kept of each thing already told.
const LONGEST_TOLD: usize = 160;

/// What an address showed.
struct Reading {
    price: Option<Price>,
    excerpt: String,
}

impl Inner {
    /// Refuses a watch that cannot be kept, or would look too often.
    pub(crate) async fn check_watch(
        &self,
        plan: &RoutinePlan,
        by: &PersonId,
    ) -> Result<(), CoreError> {
        let Some(watch) = &plan.rules.watch else {
            return Ok(());
        };
        let looks_at_page = plan.rules.check.as_ref().map(|check| check.when.as_str());
        let right = match watch.kind {
            WatchKind::News => looks_at_page.is_none(),
            WatchKind::Price | WatchKind::Page => looks_at_page == Some("page_changed"),
        };
        if !right || plan.flow_id.is_some() {
            return Err(CoreError::Invalid("this watch cannot be made"));
        }
        if matches!(plan.when, When::Every { minutes, .. } if minutes < LEAST_MINUTES) {
            return Err(CoreError::Invalid("look once an hour at the most"));
        }
        let words = [&watch.look_for, &watch.subject, &watch.detail];
        if words
            .into_iter()
            .flatten()
            .any(|one| one.chars().count() > LONGEST_WORDS)
            || watch.below.as_ref().is_some_and(|below| {
                below.cents <= 0
                    || below.currency.len() != 3
                    || !below.currency.bytes().all(|byte| byte.is_ascii_uppercase())
            })
        {
            return Err(CoreError::Invalid(
                "say it in fewer words, with a price above zero",
            ));
        }
        if self.store.watches_of(by.clone(), plan.id.clone()).await? >= MOST {
            return Err(CoreError::Invalid(
                "there are already as many watches as may be",
            ));
        }
        Ok(())
    }

    /// Whether there is something to tell of a watch. What was seen and could not be told yet is
    /// only kept once the run begins.
    pub(crate) async fn look_at_watch(
        &self,
        routine: &Routine,
        at: i64,
    ) -> Result<Option<Found>, CoreError> {
        let plan = &routine.plan;
        let (Some(watch), mut before) =
            (&plan.rules.watch, routine.state.clone().unwrap_or_default())
        else {
            return Ok(None);
        };
        let Some(check) = &plan.rules.check else {
            return Ok(Some(Found {
                data: told_before(&before.told),
                ..Found::default()
            }));
        };
        let read = self.read_watched(watch, &check.of).await;
        let (state, tell) = compare(watch, &before, &read, at);
        if state.failures > 0 {
            if state.failures == TOLD_AFTER {
                self.notices.happened(Happened::WatchStopped {
                    name: plan.name.clone(),
                    conversation_id: routine.conversation_id.clone(),
                });
            }
            let later = at.saturating_add(backoff(state.failures));
            self.store.put_off_run(plan.id.clone(), later).await?;
        }
        // Only strings and numbers, which always become JSON.
        let seen = serde_json::to_string(&state).ok();
        if !tell {
            self.store.keep_check(plan.id.clone(), seen).await?;
            self.tell(Event::Routines);
            return Ok(None);
        }
        let excerpt = read.map(|read| read.excerpt).unwrap_or_default();
        let news = News {
            routine_id: plan.id.clone(),
            name: plan.name.clone(),
            watch: watch.clone(),
            address: check.of.clone(),
            before: before.price.take(),
            after: state.price,
            before_at: before.looked,
        };
        let value =
            |money: &Option<Price>| money.as_ref().map(|money| money_of(money, Language::En));
        let data = format!(
            "Address: {}\nBefore: {}\nNow: {}\n{excerpt}",
            check.of,
            value(&news.before).unwrap_or_default(),
            value(&news.after).unwrap_or_default(),
        );
        Ok(Some(Found {
            seen,
            news: Some(news),
            data: Some(data),
        }))
    }

    async fn read_watched(&self, watch: &Watch, address: &str) -> Result<Reading, Trouble> {
        let Some((status, body)) = self.fetch_page(address).await else {
            return Err(Trouble::Unanswered);
        };
        match status {
            200..300 => {}
            404 | 410 => return Err(Trouble::Gone),
            401 | 403 | 429 | 451 | 503 => return Err(Trouble::Refused),
            _ => return Err(Trouble::Unanswered),
        }
        // What nobody sees on the page is neither a price of it nor something to tell the bot.
        let shown = Shown::of(&in_page(&String::from_utf8_lossy(&body)).text);
        let look_for = watch
            .look_for
            .as_deref()
            .filter(|words| !words.trim().is_empty());
        let read = Reading {
            price: shown
                .price(look_for)
                .filter(|_| watch.kind == WatchKind::Price),
            excerpt: shown.lasting(look_for),
        };
        let found = match watch.kind {
            WatchKind::Price => read.price.is_some(),
            _ => !read.excerpt.is_empty(),
        };
        if found {
            Ok(read)
        } else {
            Err(Trouble::Missing)
        }
    }
}

/// What a watch knows after a reading, and whether it is worth telling.
fn compare(
    watch: &Watch,
    before: &WatchState,
    read: &Result<Reading, Trouble>,
    at: i64,
) -> (WatchState, bool) {
    let mut state = before.clone();
    let read = match read {
        Ok(read) => read,
        Err(trouble) => {
            state.trouble = Some(*trouble);
            state.failures = state.failures.saturating_add(1);
            return (state, false);
        }
    };
    state.trouble = None;
    state.failures = 0;
    state.looked = at;
    let (differs, tell) = if watch.kind == WatchKind::Price {
        let differs = before.price != read.price;
        state.price.clone_from(&read.price);
        let was = before.price.as_ref().map(|money| &money.currency);
        let tell = read.price.as_ref().is_some_and(|now| match &watch.below {
            Some(limit) if limit.currency == now.currency => now.cents < limit.cents,
            // A limit in one currency says nothing of another: that it changed is what is told.
            Some(_) => was.is_some_and(|was| *was != now.currency),
            None => was.is_some(),
        });
        (differs, differs && tell)
    } else {
        let mark = hex(&Sha256::digest(&read.excerpt));
        let differs = before.mark.as_ref() != Some(&mark);
        state.mark = Some(mark);
        (differs, differs && before.mark.is_some())
    };
    if differs && before.looked > 0 {
        state.changed = Some(at);
    }
    (state, tell)
}

fn backoff(failures: u8) -> i64 {
    let doubled = 1_i64 << u32::from(failures.saturating_sub(1)).min(20);
    HOUR.saturating_mul(doubled).min(LONGEST_BACKOFF)
}

fn told_before(told: &[String]) -> Option<String> {
    (!told.is_empty()).then(|| {
        format!(
            "Already told on the days before, do not repeat:\n{}",
            told.join("\n")
        )
    })
}

/// The things an answer of news brought: its list, or else its first line.
pub(crate) fn told_in(answer: &str) -> Vec<String> {
    let listed = answer.lines().filter_map(|line| {
        let line = line.trim_start();
        let numbered = line.trim_start_matches(|one: char| one.is_ascii_digit());
        line.strip_prefix("- ")
            .or_else(|| line.strip_prefix("* "))
            .or_else(|| numbered.strip_prefix(". ").filter(|_| numbered != line))
    });
    let mut told: Vec<_> = listed.map(|line| cut_line(line, LONGEST_TOLD)).collect();
    if told.is_empty() {
        let first = answer.lines().find(|line| !line.trim().is_empty());
        told.extend(first.map(|line| cut_line(line, LONGEST_TOLD)));
    }
    told
}

/// An amount as it is read, without cents when there are none.
pub(crate) fn money_of(money: &Price, language: Language) -> String {
    let (group, decimal) = match language {
        Language::Pt | Language::Es => ('.', ','),
        Language::En => (',', '.'),
    };
    let digits = (money.cents / 100).to_string();
    let mut whole = String::with_capacity(digits.len() + digits.len() / 3);
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            whole.push(group);
        }
        whole.push(digit);
    }
    let symbol = match money.currency.as_str() {
        "BRL" => "R$",
        "USD" => "US$",
        "EUR" => "€",
        "GBP" => "£",
        other => other,
    };
    match money.cents % 100 {
        0 => format!("{symbol} {whole}"),
        cents => format!("{symbol} {whole}{decimal}{cents:02}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn money(cents: i64, currency: &str) -> Price {
        Price {
            cents,
            currency: currency.to_owned(),
        }
    }

    fn price_watch(below: Option<i64>) -> Watch {
        Watch {
            kind: WatchKind::Price,
            look_for: None,
            below: below.map(|cents| money(cents, "BRL")),
            subject: None,
            detail: None,
        }
    }

    /// The prices that are told of those a watch reads one after the other.
    fn told(below: Option<i64>, prices: &[(i64, &str)]) -> Vec<i64> {
        let watch = price_watch(below);
        let mut state = WatchState::default();
        let mut told = Vec::new();
        for (at, (cents, currency)) in (1..).zip(prices) {
            let read = Ok(Reading {
                price: Some(money(*cents, currency)),
                excerpt: String::new(),
            });
            let (next, tell) = compare(&watch, &state, &read, at);
            state = next;
            told.extend(tell.then_some(*cents));
        }
        told
    }

    #[test]
    fn a_fall_and_a_return_are_told_once_each() {
        let prices = [842, 842, 790, 790, 842].map(|reais| (reais * 100, "BRL"));

        assert_eq!(told(None, &prices), [79_000, 84_200]);
        assert_eq!(told(Some(80_000), &prices), [79_000]);
    }

    #[test]
    fn a_price_already_under_the_limit_is_told_at_once() {
        assert_eq!(told(Some(80_000), &[(70_000, "BRL")]), [70_000]);
        assert!(told(None, &[(70_000, "BRL")]).is_empty());
    }

    #[test]
    fn another_currency_is_not_compared_with_the_limit() {
        let prices = [(84_200, "BRL"), (15_000, "USD"), (15_100, "USD")];

        assert_eq!(told(Some(80_000), &prices), [15_000]);
    }

    #[test]
    fn a_source_that_disappears_is_left_alone_longer_each_time_and_comes_back_quietly() {
        let watch = price_watch(None);
        let read = |cents| {
            Ok(Reading {
                price: Some(money(cents, "BRL")),
                excerpt: String::new(),
            })
        };
        let (seen, _) = compare(&watch, &WatchState::default(), &read(100), 1);
        let (gone, tell) = compare(&watch, &seen, &Err(Trouble::Gone), 2);
        assert!(!tell && gone.failures == 1 && gone.price == seen.price);
        let (still, _) = compare(&watch, &gone, &Err(Trouble::Gone), 3);
        assert_eq!(still.failures, 2);
        let (back, tell) = compare(&watch, &still, &read(100), 4);
        assert!(!tell && back.trouble.is_none() && back.failures == 0);
        assert_eq!(
            [1, 2, 3, 40].map(backoff),
            [HOUR, 2 * HOUR, 4 * HOUR, LONGEST_BACKOFF]
        );
    }

    #[test]
    fn what_an_answer_of_news_brought_is_its_list() {
        let answer = "Três novidades:\n- Uma\n2. Duas\n* Três\n";

        assert_eq!(told_in(answer), ["Uma", "Duas", "Três"]);
        assert_eq!(told_in("\nNada de lista.\nMais."), ["Nada de lista."]);
    }

    #[test]
    fn money_is_written_as_each_language_reads_it() {
        assert_eq!(money_of(&money(53_400, "BRL"), Language::Pt), "R$ 534");
        assert_eq!(
            money_of(&money(184_250, "USD"), Language::En),
            "US$ 1,842.50"
        );
    }
}
