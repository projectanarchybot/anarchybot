//! How the bots are doing in a week or a month of the person's own clock, and the one thing worth a
//! look, found by a rule and never by a model.

use anarchy_store::{
    AgentId, BotWork, ConversationId, Deliveries, Period, PersonId, Sight, Span, WorkDone,
};
use jiff::{ToSpan, Zoned, civil::Date, tz::TimeZone};
use serde::Serialize;

use crate::{Core, CoreError, items::schedule, now};

/// Tasks with a day a bot needs before being late says something of it.
const MEASURED: u32 = 5;
/// Tasks in line beyond those of another before the line is much longer.
const LONGER_BY: u32 = 3;

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Performance {
    /// When the time began.
    pub from: i64,
    pub bots: Vec<BotPerformance>,
    /// Deliveries of each day of the time, from its first.
    pub days: Vec<u32>,
    /// Which of `days` is today.
    pub today: usize,
    /// Deliveries of the time before, to measure against.
    pub before: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub advice: Option<Advice>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BotPerformance {
    pub agent_id: AgentId,
    pub delivered: u32,
    /// Of those delivered, the ones that had a day, and the ones delivered by it.
    pub with_day: u32,
    pub in_time: u32,
    pub redone: u32,
    /// What a delivery took of the bot, on average. Absent while not known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub millis: Option<i64>,
    /// Absent while not known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost_usd: Option<f64>,
    pub estimated: bool,
    pub line: u32,
}

/// One bot with too much in hand, and another that can take some of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Advice {
    pub busy: AgentId,
    pub free: AgentId,
    /// Late among those with a day. None when it is the length of the line that says it.
    pub late: u32,
    pub with_day: u32,
    pub line: u32,
    pub free_line: u32,
}

impl Core {
    /// What the bots the person uses delivered in this week or month, only those of a team when
    /// its conversation is given. `money` says whose spending is counted.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn performance(
        &self,
        person: PersonId,
        team: Option<ConversationId>,
        money: Sight,
        period: Period,
    ) -> Result<Performance, CoreError> {
        let (zone, _) = self.inner.zone_of(Some(person.clone())).await?;
        let at = now();
        let time = Time::of(&zone, at, period)
            .ok_or(CoreError::Invalid("the day of today is not known"))?;
        let span = Span {
            before: time.before,
            from: time.from,
            to: at.saturating_add(1),
        };
        let found = self
            .inner
            .store
            .deliveries(person, team, money, span)
            .await?;
        Ok(told(found, &time, &zone))
    }
}

/// The week or month of a moment, and the one before.
struct Time {
    before: i64,
    from: i64,
    first: Date,
    days: usize,
    today: usize,
}

impl Time {
    fn of(zone: &TimeZone, at: i64, period: Period) -> Option<Self> {
        let today = schedule::local(zone, at)?.date();
        let (first, previous, days) = match period {
            Period::Week => {
                let past = i64::from(today.weekday().to_monday_zero_offset());
                let first = today.checked_sub(past.days()).ok()?;
                (first, first.checked_sub(7.days()).ok()?, 7)
            }
            _ => {
                let first = today.first_of_month();
                let days = usize::try_from(first.days_in_month()).ok()?;
                (first, first.checked_sub(1.month()).ok()?, days)
            }
        };
        let begins = |day: Date| {
            let midnight = day.to_zoned(zone.clone()).ok();
            midnight.map(|midnight: Zoned| midnight.timestamp().as_millisecond())
        };
        Some(Self {
            before: begins(previous)?,
            from: begins(first)?,
            first,
            days,
            today: day_of(first, today)?,
        })
    }
}

/// How many days after `first` a day is.
fn day_of(first: Date, day: Date) -> Option<usize> {
    let after = first.until(day).ok()?.get_days();
    usize::try_from(after).ok()
}

/// Whether a delivery was made by the day, or the hour, it was for.
fn in_time(work: &WorkDone) -> Option<bool> {
    let day = schedule::date(work.day.as_deref()?)?;
    if let Some(due_at) = work.due_at {
        return Some(work.at <= due_at);
    }
    let (zone, _) = crate::day::zone_named(Some(work.zone.clone()));
    Some(schedule::local(&zone, work.at)?.date() <= day)
}

fn told(found: Deliveries, time: &Time, zone: &TimeZone) -> Performance {
    let mut days = vec![0; time.days];
    for work in found.done.iter().filter(|work| work.at >= time.from) {
        let day = schedule::local(zone, work.at).and_then(|local| day_of(time.first, local.date()));
        if let Some(count) = day.and_then(|day| days.get_mut(day)) {
            *count += 1;
        }
    }
    let bots: Vec<BotPerformance> = found
        .bots
        .iter()
        .filter_map(|bot| {
            let done: Vec<&WorkDone> = found
                .done
                .iter()
                .filter(|work| work.agent_id == bot.agent_id && work.at >= time.from)
                .collect();
            if bot.gone && done.is_empty() && !bot.worked && bot.redone == 0 {
                return None;
            }
            let on_time: Vec<bool> = done.iter().filter_map(|work| in_time(work)).collect();
            let took: Vec<i64> = done.iter().filter_map(|work| work.millis).collect();
            let count = |number: usize| u32::try_from(number).unwrap_or(u32::MAX);
            Some(BotPerformance {
                agent_id: bot.agent_id.clone(),
                delivered: count(done.len()),
                with_day: count(on_time.len()),
                in_time: count(on_time.iter().filter(|on_time| **on_time).count()),
                redone: bot.redone,
                millis: i64::try_from(took.len())
                    .ok()
                    .and_then(|many| took.iter().sum::<i64>().checked_div(many)),
                cost_usd: bot.cost_usd,
                estimated: bot.estimated,
                line: bot.line,
            })
        })
        .collect();
    let before = found.done.iter().filter(|work| work.at < time.from);
    Performance {
        from: time.from,
        advice: advise(&bots, &found.bots),
        bots,
        days,
        today: time.today,
        before: u32::try_from(before.count()).unwrap_or(u32::MAX),
    }
}

/// Who is late in a third or more of at least five, or has a line much longer than that of another
/// who can do the same, when there is work not begun to be shared.
fn advise(told: &[BotPerformance], work: &[BotWork]) -> Option<Advice> {
    let of = |id: &AgentId| work.iter().find(|bot| bot.agent_id == *id);
    let late = |bot: &BotPerformance| bot.with_day - bot.in_time;
    let is_late = |bot: &BotPerformance| bot.with_day >= MEASURED && late(bot) * 3 >= bot.with_day;
    let mut heavy: Vec<&BotPerformance> = told.iter().collect();
    heavy.sort_by_key(|bot| std::cmp::Reverse((is_late(bot), bot.line)));
    heavy.into_iter().find_map(|busy| {
        let doing = of(&busy.agent_id)?;
        if doing.gone || doing.waiting == 0 {
            return None;
        }
        let free = work
            .iter()
            .filter(|other| {
                other.agent_id != busy.agent_id
                    && !other.gone
                    && !other.paused
                    && other.tools.covers(&doing.tools)
            })
            .min_by_key(|other| other.line)?;
        let longer = busy.line >= free.line + LONGER_BY && busy.line >= free.line * 2;
        if !(longer || is_late(busy) && free.line < busy.line) {
            return None;
        }
        Some(Advice {
            busy: busy.agent_id.clone(),
            free: free.agent_id.clone(),
            late: if is_late(busy) { late(busy) } else { 0 },
            with_day: busy.with_day,
            line: busy.line,
            free_line: free.line,
        })
    })
}

#[cfg(test)]
mod tests {
    use anarchy_store::Tools;
    use anyhow::{Context, Result};

    use super::*;

    fn zone() -> Result<TimeZone> {
        Ok(TimeZone::get("America/Sao_Paulo")?)
    }

    fn at(text: &str) -> Result<i64> {
        schedule::typed(&zone()?, text)
            .and_then(|(_, at)| at)
            .context("no hour")
    }

    fn work(bot: &AgentId, done: i64, day: Option<&str>) -> WorkDone {
        WorkDone {
            agent_id: bot.clone(),
            at: done,
            day: day.map(str::to_owned),
            due_at: None,
            zone: "America/Sao_Paulo".to_owned(),
            millis: Some(1_000),
        }
    }

    fn bot(line: u32) -> BotWork {
        BotWork {
            agent_id: AgentId::random(),
            tools: Tools::default(),
            gone: false,
            paused: false,
            line,
            waiting: line,
            redone: 0,
            cost_usd: Some(0.0),
            estimated: false,
            worked: false,
        }
    }

    #[test]
    fn a_week_turns_at_the_midnight_of_the_person() -> Result<()> {
        let zone = zone()?;
        // 2026-12-21 is a Monday.
        let sunday = Time::of(&zone, at("2026-12-20T23:59")?, Period::Week).context("time")?;
        let monday = Time::of(&zone, at("2026-12-21T00:00")?, Period::Week).context("time")?;
        assert_eq!((sunday.today, monday.today), (6, 0));
        assert_eq!(monday.before, sunday.from);
        assert_eq!(monday.from, at("2026-12-21T00:00")?);
        // Already Monday where the clock is ahead.
        let ahead = TimeZone::get("Europe/Lisbon")?;
        let there = Time::of(&ahead, at("2026-12-20T23:00")?, Period::Week).context("time")?;
        assert_eq!(there.today, 0);
        let month = Time::of(&zone, at("2027-01-01T00:00")?, Period::Month).context("time")?;
        assert_eq!((month.today, month.days), (0, 31));
        assert_eq!(month.before, at("2026-12-01T00:00")?);
        Ok(())
    }

    #[test]
    fn a_delivery_is_counted_once_and_one_without_a_day_is_not_in_time() -> Result<()> {
        let zone = zone()?;
        let time = Time::of(&zone, at("2026-12-23T12:00")?, Period::Week).context("time")?;
        let one = bot(0);
        let id = one.agent_id.clone();
        let found = Deliveries {
            done: vec![
                work(&id, time.from - 1, None),
                work(&id, time.from, Some("2026-12-21")),
                work(&id, at("2026-12-22T00:00")?, Some("2026-12-21")),
                work(&id, at("2026-12-22T09:00")?, None),
            ],
            bots: vec![one],
        };
        let told = told(found, &time, &zone);
        assert_eq!((told.before, told.days.iter().sum::<u32>()), (1, 3));
        let of = told.bots.first().context("no bot")?;
        assert_eq!((of.delivered, of.with_day, of.in_time), (3, 2, 1));
        assert_eq!(of.millis, Some(1_000));
        Ok(())
    }

    #[test]
    fn work_is_offered_to_another_only_when_there_is_something_to_share() {
        let mut heavy = bot(8);
        let free = bot(1);
        let told = |work: &[BotWork]| -> Vec<BotPerformance> {
            work.iter()
                .map(|one| BotPerformance {
                    agent_id: one.agent_id.clone(),
                    delivered: 0,
                    with_day: 0,
                    in_time: 0,
                    redone: 0,
                    millis: None,
                    cost_usd: None,
                    estimated: false,
                    line: one.line,
                })
                .collect()
        };
        let work = [heavy.clone(), free.clone()];
        let advice = advise(&told(&work), &work);
        assert_eq!(
            advice.map(|one| (one.busy, one.free)),
            Some((heavy.agent_id.clone(), free.agent_id.clone()))
        );
        // Nothing not begun to hand over.
        heavy.waiting = 0;
        let work = [heavy, free];
        assert_eq!(advise(&told(&work), &work), None);
    }
}
