//! The days a rule of repetition falls on (RFC 5545, `RRULE`): daily to yearly, with the days of
//! the week and of the month, the months and the position in the set. Faster than daily is left to
//! the first time alone.

use jiff::{
    ToSpan,
    civil::{Date, Weekday},
};

/// Periods looked at, so that no rule keeps the server busy: more than a century of days.
const MOST_PERIODS: i32 = 40_000;
/// Characters of a rule. A longer one lists more than any calendar writes, only to keep us busy.
const LONGEST: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Every {
    Day,
    Week,
    Month,
    Year,
}

#[derive(Debug, Clone)]
pub(super) struct Rule {
    every: Every,
    interval: i32,
    pub(super) count: Option<u32>,
    /// As written: a date or a time.
    pub(super) until: Option<String>,
    /// Which of them in the month or year, 0 for each, and the day of the week.
    by_day: Vec<(i8, Weekday)>,
    by_month_day: Vec<i8>,
    by_month: Vec<i8>,
    by_position: Vec<i16>,
    week_start: Weekday,
}

fn weekday(name: &str) -> Option<Weekday> {
    let days = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];
    let at = days.iter().position(|day| *day == name)?;
    Weekday::from_monday_zero_offset(i8::try_from(at).ok()?).ok()
}

impl Rule {
    pub(super) fn parse(text: &str) -> Option<Self> {
        if text.len() > LONGEST {
            return None;
        }
        let mut rule = Self {
            every: Every::Day,
            interval: 1,
            count: None,
            until: None,
            by_day: Vec::new(),
            by_month_day: Vec::new(),
            by_month: Vec::new(),
            by_position: Vec::new(),
            week_start: Weekday::Monday,
        };
        let mut known = false;
        for part in text.split(';') {
            let (name, value) = part.split_once('=')?;
            let values = value.split(',');
            match name {
                "FREQ" => {
                    rule.every = match value {
                        "DAILY" => Every::Day,
                        "WEEKLY" => Every::Week,
                        "MONTHLY" => Every::Month,
                        "YEARLY" => Every::Year,
                        _ => return None,
                    };
                    known = true;
                }
                "INTERVAL" => {
                    rule.interval = value.parse().ok().filter(|interval| *interval > 0)?
                }
                "COUNT" => rule.count = Some(value.parse().ok()?),
                "UNTIL" => rule.until = Some(value.to_owned()),
                "WKST" => rule.week_start = weekday(value)?,
                "BYMONTH" => rule.by_month = values.filter_map(|one| one.parse().ok()).collect(),
                "BYMONTHDAY" => {
                    rule.by_month_day = values.filter_map(|one| one.parse().ok()).collect();
                }
                "BYSETPOS" => {
                    rule.by_position = values.filter_map(|one| one.parse().ok()).collect();
                }
                "BYDAY" => {
                    rule.by_day = values
                        .map(|one| {
                            let at = one.len().checked_sub(2)?;
                            let (position, day) = one.split_at_checked(at)?;
                            let position = match position {
                                "" => 0,
                                position => position.parse().ok()?,
                            };
                            Some((position, weekday(day)?))
                        })
                        .collect::<Option<_>>()?;
                }
                _ => {}
            }
        }
        known.then_some(rule)
    }

    /// The days it falls on from `start` on, in order, without its count or its end.
    pub(super) fn days(&self, start: Date) -> impl Iterator<Item = Date> {
        (0..MOST_PERIODS)
            .map_while(move |period| {
                let mut days = self.period(start, period.checked_mul(self.interval)?)?;
                days.sort_unstable();
                days.dedup();
                if !self.by_position.is_empty() {
                    days = self.positions(&days);
                }
                Some(days)
            })
            .flatten()
            .filter(move |day| *day >= start)
    }

    fn positions(&self, days: &[Date]) -> Vec<Date> {
        let mut chosen: Vec<_> = self
            .by_position
            .iter()
            .filter_map(|position| {
                let at = match usize::try_from(*position) {
                    Ok(at) => at.checked_sub(1)?,
                    Err(_) => days
                        .len()
                        .checked_sub(usize::from(position.unsigned_abs()))?,
                };
                days.get(at).copied()
            })
            .collect();
        chosen.sort_unstable();
        chosen
    }

    /// The days of the period `ahead` of the one of `start`. `None` past the end of time.
    fn period(&self, start: Date, ahead: i32) -> Option<Vec<Date>> {
        match self.every {
            Every::Day => {
                let day = start.checked_add(ahead.days()).ok()?;
                let kept = self.keeps_month(day)
                    && self.keeps_month_day(day)
                    && (self.by_day.is_empty() || self.keeps_weekday(day));
                Some(kept.then_some(day).into_iter().collect())
            }
            Every::Week => {
                let back = start.weekday().since(self.week_start);
                let first = start.checked_sub(back.days()).ok()?;
                let first = first.checked_add(ahead.weeks()).ok()?;
                let mut days = Vec::new();
                for offset in 0..7 {
                    let day = first.checked_add(offset.days()).ok()?;
                    let on = if self.by_day.is_empty() {
                        day.weekday() == start.weekday()
                    } else {
                        self.keeps_weekday(day)
                    };
                    if on && self.keeps_month(day) {
                        days.push(day);
                    }
                }
                Some(days)
            }
            Every::Month => {
                let month = start.first_of_month().checked_add(ahead.months()).ok()?;
                if !self.keeps_month(month) {
                    return Some(Vec::new());
                }
                Some(self.within(month, month.last_of_month(), start.day()))
            }
            Every::Year => {
                let year = start.first_of_year().checked_add(ahead.years()).ok()?;
                // Days of the week without a month are counted in the whole year.
                if self.by_month.is_empty()
                    && self.by_month_day.is_empty()
                    && !self.by_day.is_empty()
                {
                    return Some(self.within(year, year.last_of_year(), start.day()));
                }
                let months = if self.by_month.is_empty() {
                    vec![start.month()]
                } else {
                    self.by_month.clone()
                };
                let mut days = Vec::new();
                for month in months {
                    let first = Date::new(year.year(), month, 1).ok()?;
                    days.extend(self.within(first, first.last_of_month(), start.day()));
                }
                Some(days)
            }
        }
    }

    /// The days between the two that the rule chooses, or else the day of the month of the start,
    /// when the month has it.
    fn within(&self, first: Date, last: Date, day_of_start: i8) -> Vec<Date> {
        if self.by_day.is_empty() && self.by_month_day.is_empty() {
            let day = Date::new(first.year(), first.month(), day_of_start);
            return day.into_iter().collect();
        }
        let all: Vec<_> = first
            .series(1.day())
            .take_while(|day| *day <= last)
            .filter(|day| self.keeps_month_day(*day))
            .collect();
        if self.by_day.is_empty() {
            return all;
        }
        let mut chosen = Vec::new();
        for (position, weekday) in &self.by_day {
            let of_day: Vec<_> = all
                .iter()
                .copied()
                .filter(|day| day.weekday() == *weekday)
                .collect();
            let at = match usize::try_from(*position) {
                Ok(0) => {
                    chosen.extend(of_day);
                    continue;
                }
                Ok(at) => at.checked_sub(1),
                Err(_) => of_day
                    .len()
                    .checked_sub(usize::from(position.unsigned_abs())),
            };
            chosen.extend(at.and_then(|at| of_day.get(at)));
        }
        chosen
    }

    fn keeps_month(&self, day: Date) -> bool {
        self.by_month.is_empty() || self.by_month.contains(&day.month())
    }

    /// A day counted from the end is negative.
    fn keeps_month_day(&self, day: Date) -> bool {
        let from_end = day.day() - day.days_in_month() - 1;
        self.by_month_day.is_empty()
            || self
                .by_month_day
                .iter()
                .any(|one| *one == day.day() || *one == from_end)
    }

    fn keeps_weekday(&self, day: Date) -> bool {
        self.by_day.iter().any(|(_, one)| *one == day.weekday())
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};
    use jiff::civil::date;

    use super::*;

    #[test]
    fn each_rule_falls_on_its_days() -> Result<()> {
        for (rule, expected) in [
            ("FREQ=DAILY;INTERVAL=10", ["01-01", "01-11", "01-21"]),
            ("FREQ=WEEKLY;BYDAY=MO,FR", ["01-01", "01-04", "01-08"]),
            ("FREQ=WEEKLY;INTERVAL=2", ["01-01", "01-15", "01-29"]),
            ("FREQ=MONTHLY", ["01-01", "02-01", "03-01"]),
            ("FREQ=MONTHLY;BYDAY=2TU", ["01-12", "02-09", "03-09"]),
            ("FREQ=MONTHLY;BYDAY=-1FR", ["01-29", "02-26", "03-26"]),
            ("FREQ=MONTHLY;BYMONTHDAY=-1", ["01-31", "02-28", "03-31"]),
            (
                "FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1",
                ["01-29", "02-26", "03-31"],
            ),
            (
                "FREQ=YEARLY;BYMONTH=3,6,9;BYDAY=1MO",
                ["03-01", "06-07", "09-06"],
            ),
        ] {
            let parsed = Rule::parse(rule).context(rule)?;
            let days: Vec<_> = parsed
                .days(date(2027, 1, 1))
                .take(3)
                .map(|day| day.strftime("%m-%d").to_string())
                .collect();
            assert_eq!(days, expected, "{rule}");
        }
        assert!(Rule::parse("FREQ=SECONDLY").is_none());
        assert!(Rule::parse("nonsense").is_none());
        // One that can never fall on a day ends by itself.
        let never = Rule::parse("FREQ=DAILY;BYMONTH=2;BYMONTHDAY=31").context("parsed")?;
        assert_eq!(never.days(date(2027, 1, 1)).next(), None);
        Ok(())
    }
}
