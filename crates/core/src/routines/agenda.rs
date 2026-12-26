//! The calendar of what the bots did and are going to do. The times ahead are those of the clock
//! that runs the routines, in the zone of each; the days are those of who looks.

use std::collections::HashMap;

use anarchy_store::{
    AgentId, AutomationId, ConversationId, PersonId, Planned, ProjectId, Ran, RoutineId,
};
use jiff::{ToSpan, civil::Date, tz::TimeZone};
use serde::Serialize;

use super::calendar;
use crate::{Core, CoreError, automations::missing, items::schedule};

/// The most days asked at once.
const MOST_DAYS: u32 = 62;
const MINUTE: i64 = 60 * 1000;
/// The most times of one day listed of one routine; past them it says it goes on.
const MOST_TIMES: usize = 12;

/// Which days the calendar is asked for.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct Span {
    /// `YYYY-MM-DD`, the first day.
    pub first: String,
    pub days: u32,
    /// The day whose runs are listed, one of them.
    pub chosen: String,
    /// The zone of who looks, by which the days are cut.
    pub zone: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RoutineAgenda {
    pub days: Vec<RoutineDay>,
    /// What ran on the chosen day and what is to come on it, the earliest first.
    pub entries: Vec<RoutineEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoutineDay {
    pub date: String,
    /// The bots with something on it, each once.
    pub agent_ids: Vec<AgentId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RoutineEntryKind {
    Routine,
    Automation,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoutineEntry {
    pub kind: RoutineEntryKind,
    pub id: String,
    pub name: String,
    pub agent_id: AgentId,
    pub at: i64,
    /// How a run went. Absent for one still to come.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub took_ms: Option<i64>,
    /// The first line of what it answered.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gave: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<ConversationId>,
    /// It found nothing to tell.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub quiet: bool,
    /// Too many times on this day to list: this is the first of them.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub repeats: bool,
}

/// The days asked for, as moments: where each begins, and where the last ends.
struct Days {
    dates: Vec<Date>,
    starts: Vec<i64>,
    chosen: usize,
}

impl Days {
    fn of(span: &Span) -> Result<Self, CoreError> {
        let wrong = CoreError::Invalid("these days cannot be shown");
        let zone = TimeZone::get(&span.zone).ok();
        let first = span.first.parse::<Date>().ok();
        let chosen = span.chosen.parse::<Date>().ok();
        let (Some(zone), Some(first), Some(chosen)) = (zone, first, chosen) else {
            return Err(wrong);
        };
        if !(1..=MOST_DAYS).contains(&span.days) {
            return Err(CoreError::Invalid("at most 62 days at once"));
        }
        let mut dates = Vec::new();
        let mut starts = Vec::new();
        for ahead in 0..=i64::from(span.days) {
            let date = first.checked_add(ahead.days()).ok();
            let start = date.and_then(|date| schedule::instant(&zone, date.at(0, 0, 0, 0)));
            let (Some(date), Some(start)) = (date, start) else {
                return Err(wrong);
            };
            dates.push(date);
            starts.push(start);
        }
        // The last one is only where the days end.
        dates.pop();
        let chosen = dates.iter().position(|date| *date == chosen).ok_or(wrong)?;
        Ok(Self {
            dates,
            starts,
            chosen,
        })
    }

    fn begin(&self) -> i64 {
        self.starts[0]
    }

    fn end(&self) -> i64 {
        self.starts[self.dates.len()]
    }

    /// The day a moment within them is on.
    fn day_of(&self, at: i64) -> usize {
        self.starts.partition_point(|start| *start <= at).max(1) - 1
    }
}

/// The calendar as it is put together.
struct Filling {
    days: Days,
    bots: Vec<Vec<AgentId>>,
    entries: Vec<RoutineEntry>,
}

impl Filling {
    fn mark(&mut self, day: usize, bots: &[AgentId]) {
        let Some(on) = self.bots.get_mut(day) else {
            return;
        };
        for bot in bots {
            if !on.contains(bot) {
                on.push(bot.clone());
            }
        }
    }

    fn list(&mut self, at: i64, entry: impl FnOnce() -> RoutineEntry) {
        if self.days.day_of(at) == self.days.chosen {
            self.entries.push(entry());
        }
    }

    fn done(mut self) -> RoutineAgenda {
        self.entries.sort_by_key(|entry| entry.at);
        let days = self
            .days
            .dates
            .iter()
            .zip(self.bots)
            .map(|(date, agent_ids)| RoutineDay {
                date: date.to_string(),
                agent_ids,
            })
            .collect();
        RoutineAgenda {
            days,
            entries: self.entries,
        }
    }
}

/// One still to come.
fn coming(
    kind: RoutineEntryKind,
    id: String,
    name: &str,
    agent_id: &AgentId,
    at: i64,
) -> RoutineEntry {
    RoutineEntry {
        kind,
        id,
        name: name.to_owned(),
        agent_id: agent_id.clone(),
        at,
        status: None,
        took_ms: None,
        gave: None,
        conversation_id: None,
        quiet: false,
        repeats: false,
    }
}

impl Core {
    /// What ran and what is to come on the days of `span`, of the routines of a project that the
    /// person sees and of their automations that run at an hour. `now` is the time it is.
    ///
    /// # Errors
    ///
    /// Fails when the days cannot be shown, or the database cannot be read.
    pub async fn routine_calendar(
        &self,
        project_id: ProjectId,
        person: PersonId,
        span: Span,
        now: i64,
    ) -> Result<RoutineAgenda, CoreError> {
        let days = Days::of(&span)?;
        let store = &self.inner.store;
        let sight = Some(person.clone());
        let (planned, agents, ran) = tokio::try_join!(
            store.planned_routines(project_id.clone(), sight.clone()),
            store.agents(),
            store.ran_between(project_id.clone(), sight, days.begin(), days.end()),
        )?;
        let paused: HashMap<&AgentId, i64> = agents
            .iter()
            .filter_map(|agent| Some((&agent.id, agent.paused_until?)))
            .collect();
        let mut filling = Filling {
            bots: vec![Vec::new(); days.dates.len()],
            entries: Vec::new(),
            days,
        };
        let by_id: HashMap<&RoutineId, &Planned> =
            planned.iter().map(|one| (&one.id, one)).collect();
        // How many each made on the chosen day, which counts for those held to so many.
        let mut made: HashMap<&RoutineId, usize> = HashMap::new();
        let mask = store.mask();
        for Ran {
            routine_id,
            run,
            gave,
        } in &ran
        {
            let Some(routine) = by_id.get(routine_id) else {
                continue;
            };
            let day = filling.days.day_of(run.at);
            let bot = run.agent_id.as_ref().or(routine.bots.first());
            let Some(bot) = bot else { continue };
            filling.mark(day, std::slice::from_ref(bot));
            if day == filling.days.chosen {
                *made.entry(&routine.id).or_default() += 1;
            }
            filling.list(run.at, || {
                let gave = gave.as_deref().and_then(|gave| {
                    let mut line = gave.trim().lines().next()?.to_owned();
                    mask.hide(&mut line);
                    Some(line)
                });
                RoutineEntry {
                    status: Some(run.status.as_str()),
                    took_ms: run.took_ms,
                    gave,
                    conversation_id: Some(run.conversation_id.clone()),
                    quiet: run.quiet,
                    ..coming(
                        RoutineEntryKind::Routine,
                        routine.id.to_string(),
                        &routine.name,
                        bot,
                        run.at,
                    )
                }
            });
        }
        for routine in &planned {
            let made = made.get(&routine.id).copied().unwrap_or_default();
            fill_ahead(&mut filling, routine, &paused, made, now);
        }
        self.fill_automations(&mut filling, project_id, person, now)
            .await?;
        Ok(filling.done())
    }

    /// Those that run by the clock: told of what did not happen by a day of the week or month.
    async fn fill_automations(
        &self,
        filling: &mut Filling,
        project_id: ProjectId,
        person: PersonId,
        now: i64,
    ) -> Result<(), CoreError> {
        let automations = self.inner.store.automations(person.clone()).await?;
        let timed: Vec<_> = automations
            .into_iter()
            .filter(|one| one.project_id == project_id && !one.proposed)
            .filter_map(|one| Some((one.plan.missing?, one)))
            .collect();
        if timed.is_empty() {
            return Ok(());
        }
        let (zone, _) = self.inner.zone_of(Some(person)).await?;
        let (begin, end) = (filling.days.begin(), filling.days.end());
        for (missing, one) in timed {
            let Some(bot) = one.plan.steps.first().map(|step| &step.agent_id) else {
                continue;
            };
            let id: &AutomationId = &one.plan.id;
            for run in one.runs.iter().filter(|run| (begin..end).contains(&run.at)) {
                let day = filling.days.day_of(run.at);
                filling.mark(day, std::slice::from_ref(bot));
                filling.list(run.at, || RoutineEntry {
                    status: Some(run.state.as_str()),
                    conversation_id: run.conversation_id.clone(),
                    ..coming(
                        RoutineEntryKind::Automation,
                        id.to_string(),
                        &one.plan.name,
                        bot,
                        run.at,
                    )
                });
            }
            if !one.plan.on {
                continue;
            }
            let from = now.max(begin);
            // With no hour said the whole day is waited, which ends as the next one begins.
            let before = if missing.hour.is_none() { MINUTE } else { 0 };
            let mut next = missing::deadlines(missing, &zone, from).map(|(_, next)| next);
            while let Some(deadline) = next.filter(|next| *next - before < end) {
                let at = deadline - before;
                let day = filling.days.day_of(at);
                filling.mark(day, std::slice::from_ref(bot));
                filling.list(at, || {
                    coming(
                        RoutineEntryKind::Automation,
                        id.to_string(),
                        &one.plan.name,
                        bot,
                        at,
                    )
                });
                next = missing::deadlines(missing, &zone, deadline).map(|(_, next)| next);
            }
        }
        Ok(())
    }
}

/// The days ahead on which a routine runs, and its times on the chosen one.
fn fill_ahead(
    filling: &mut Filling,
    routine: &Planned,
    paused: &HashMap<&AgentId, i64>,
    made: usize,
    now: i64,
) {
    let (Some(due), Ok(zone)) = (routine.next, TimeZone::get(&routine.zone)) else {
        return;
    };
    let until = routine
        .until
        .as_ref()
        .and_then(|until| until.parse::<Date>().ok());
    let within = |at: i64| {
        until.is_none_or(|until| {
            jiff::Timestamp::from_millisecond(at)
                .is_ok_and(|at| at.to_zoned_datetime(zone.clone()).date() <= until)
        })
    };
    // A paused bot takes no run until its pause ends.
    let free = |at: i64| -> Vec<AgentId> {
        let works = |bot: &&AgentId| paused.get(*bot).is_none_or(|until| *until <= at);
        routine.bots.iter().filter(works).cloned().collect()
    };
    let room = routine.per_day.map(|most| most as usize);
    let next_from = |from| calendar::from_then(&routine.when, &zone, due, from);
    let end = filling.days.end();
    let mut at = next_from(now.max(filling.days.begin()));
    while let Some(one) = at.filter(|one| *one < end && within(*one)) {
        let day = filling.days.day_of(one);
        if day != filling.days.chosen || room.is_none_or(|room| made < room) {
            filling.mark(day, &free(one));
        }
        at = next_from(filling.days.starts[day + 1]);
    }
    let chosen = filling.days.chosen;
    let (lo, hi) = (filling.days.starts[chosen], filling.days.starts[chosen + 1]);
    let left = room.map_or(usize::MAX, |room| room.saturating_sub(made));
    let mut times = Vec::new();
    let mut at = next_from(now.max(lo));
    while let Some(one) = at.filter(|one| *one < hi && within(*one)) {
        if times.len() >= left.min(MOST_TIMES + 1) {
            break;
        }
        times.push(one);
        at = calendar::next(&routine.when, &zone, one);
    }
    let repeats = times.len() > MOST_TIMES;
    if repeats {
        times.truncate(1);
    }
    for one in times {
        let Some(bot) = free(one).into_iter().next() else {
            continue;
        };
        filling.entries.push(RoutineEntry {
            repeats,
            ..coming(
                RoutineEntryKind::Routine,
                routine.id.to_string(),
                &routine.name,
                &bot,
                one,
            )
        });
    }
}
