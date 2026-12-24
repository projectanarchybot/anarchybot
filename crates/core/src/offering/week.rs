//! The numbers that make a week good for a person, counted from what the program already keeps:
//! their tasks, habits, health notes and spending. The week begins on Monday, in their zone.

use anarchy_store::{Item, ItemFilter, PersonId, WeekNumber};
use jiff::{ToSpan, civil};
use serde::{Deserialize, Serialize};

use crate::{
    CoreError, Inner,
    items::{kinds::MARKS, schedule},
    log, now,
};

/// Numbers one person may have.
const MOST: usize = 3;
const LONGEST_LABEL: usize = 60;
/// Things of one kind read for a week.
const READ: u32 = 500;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "count", rename_all = "lowercase")]
pub enum Counted {
    /// Times the habit of this name was done, against its goal.
    Habit { of: String },
    /// Tasks done, against `target`.
    Tasks,
    /// Days of the week whose note of `of` reached `at_least`, among those noted.
    Health { of: String, at_least: f64 },
    /// Spent in the category `of`, against a ceiling.
    Spending { of: String, currency: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Number {
    pub label: String,
    #[serde(flatten)]
    pub counted: Counted,
    /// Of tasks done or of cents spent; of a habit, its own goal when zero.
    #[serde(default)]
    pub target: i64,
}

impl Inner {
    /// Keeps the numbers of a person, none to drop them.
    pub(crate) async fn set_good_week(
        &self,
        person: PersonId,
        numbers: Vec<Number>,
    ) -> Result<(), CoreError> {
        let fits = |number: &Number| {
            !number.label.trim().is_empty() && number.label.chars().count() <= LONGEST_LABEL
        };
        if numbers.len() > MOST || !numbers.iter().all(fits) {
            return Err(CoreError::Invalid(
                "say at most three numbers, each with a short name",
            ));
        }
        let kept = serde_json::to_string(&numbers).map_err(|_| CoreError::Invalid("unreadable"))?;
        self.store.set_good_week(person, kept).await?;
        Ok(())
    }

    /// The numbers of a person as they stand. One that cannot be counted yet says so.
    pub(crate) async fn week_of(&self, person: PersonId) -> Result<Vec<WeekNumber>, CoreError> {
        let kept = self.store.good_week(person.clone()).await?;
        let numbers: Vec<Number> = serde_json::from_str(&kept).unwrap_or_else(|error| {
            log("could not read the numbers of a week", &error);
            Vec::new()
        });
        if numbers.is_empty() {
            return Ok(Vec::new());
        }
        let (zone, _) = self.zone_of(Some(person.clone())).await?;
        let Some(here) = schedule::local(&zone, now()) else {
            return Ok(Vec::new());
        };
        let back = i64::from(here.date().weekday().to_monday_zero_offset());
        let monday = here
            .date()
            .checked_sub(back.days())
            .map_err(|_| CoreError::Invalid("the week cannot be told"))?;
        let since = schedule::instant(&zone, monday.to_datetime(civil::Time::midnight()));
        let mut counted = Vec::with_capacity(numbers.len());
        for number in numbers {
            counted.push(self.count(&person, number, monday, since).await?);
        }
        Ok(counted)
    }

    async fn count(
        &self,
        person: &PersonId,
        number: Number,
        monday: civil::Date,
        since: Option<i64>,
    ) -> Result<WeekNumber, CoreError> {
        let monday = monday.to_string();
        let filter = |kind: &str| ItemFilter {
            kind: Some(kind.to_owned()),
            limit: READ,
            ..ItemFilter::default()
        };
        let read = |filter| self.store.items(Some(person.clone()), filter);
        let same = |a: &str, b: &str| a.trim().to_lowercase() == b.trim().to_lowercase();
        let (done, of, currency) = match number.counted {
            Counted::Habit { of } => {
                let habits = read(filter("habit")).await?;
                let habit = habits.iter().find(|habit| same(&habit.title, &of));
                let goal = habit.and_then(|habit| habit.data.get("per_week")?.as_i64());
                let done = habit.map(|habit| marks_since(habit, &monday));
                let target = if number.target > 0 {
                    number.target
                } else {
                    goal.unwrap_or(0)
                };
                (done, target, None)
            }
            Counted::Tasks => {
                let done = read(ItemFilter {
                    done: Some(true),
                    done_since: since,
                    ..filter("task")
                })
                .await?;
                (i64::try_from(done.len()).ok(), number.target, None)
            }
            Counted::Health { of, at_least } => {
                let notes = read(ItemFilter {
                    from: Some(monday.clone()),
                    ..filter("health")
                })
                .await?;
                let measured = notes.iter().filter_map(|note| {
                    let measure = note.data.get("measure")?.as_str()?;
                    let value = note.data.get("value")?.as_f64()?;
                    same(measure, &of).then_some((note.day.clone()?, value))
                });
                // Several notes of one day count once, by the best of them.
                let mut days = std::collections::BTreeMap::new();
                for (day, value) in measured {
                    let best = days.entry(day).or_insert(value);
                    *best = best.max(value);
                }
                let reached = days.values().filter(|value| **value >= at_least).count();
                let total = i64::try_from(days.len()).unwrap_or(0);
                let done = i64::try_from(reached).ok().filter(|_| total > 0);
                (done, total, None)
            }
            Counted::Spending { of, currency } => {
                let spent = read(ItemFilter {
                    from: Some(monday.clone()),
                    ..filter("expense")
                })
                .await?;
                let cents: i64 = spent
                    .iter()
                    .filter(|one| {
                        let category = one.data.get("category").and_then(|c| c.as_str());
                        category.is_some_and(|category| same(category, &of))
                    })
                    .filter_map(|one| {
                        let amount = one.data.get("amount")?;
                        let paid = amount.get("currency")?.as_str()?;
                        (paid == currency).then(|| amount.get("cents")?.as_i64())?
                    })
                    .sum();
                (Some(cents), number.target, Some(currency))
            }
        };
        Ok(WeekNumber {
            label: number.label,
            done,
            of,
            currency,
        })
    }
}

/// One number as a turn is told it.
pub(super) fn line(number: &WeekNumber) -> String {
    let WeekNumber {
        label,
        done,
        of,
        currency,
    } = number;
    let Some(done) = done else {
        return format!("- {label}: nothing to count it by yet");
    };
    match currency {
        Some(currency) => {
            let money = |cents: i64| format!("{currency} {}.{:02}", cents / 100, cents % 100);
            format!("- {label}: {} of {}", money(*done), money(*of))
        }
        None => format!("- {label}: {done} of {of}"),
    }
}

/// The days of a habit marked from `monday` on.
fn marks_since(habit: &Item, monday: &str) -> i64 {
    let marks = habit.data.get(MARKS).and_then(|marks| marks.as_array());
    let count = marks
        .into_iter()
        .flatten()
        .filter_map(|mark| mark.as_str())
        .filter(|mark| *mark >= monday)
        .count();
    i64::try_from(count).unwrap_or(0)
}
