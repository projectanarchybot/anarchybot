//! The calendar as the agents reach it: finding events and free time, which only reads, and
//! writing one, which always asks the person.

use std::{
    fmt::Write,
    sync::{Arc, PoisonError},
};

use anarchy_engine::{OfferedTool, ToolReply, text_property};
use anarchy_store::{AgentId, CalendarId, Cause, ConversationId, PersonId, StoreError, TurnId};
use anarchy_tools::{text::LEFT_OUT, unseen::in_page};
use jiff::{ToSpan, civil::Date, tz::TimeZone};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{CalendarEvent, days, start_of, write::EventInput};
use crate::{
    CoreError, Inner,
    deeds::TakeBack,
    items::schedule,
    now,
    prompt::{cut_line, marked},
    routines::calendar::time_of_day,
    sources,
    toolbox::{asker_of, own_use, synced_reply},
};

const FIND: &str = "calendar_find";
const FREE: &str = "calendar_free";
const PUT: &str = "calendar_put";
/// Events told at once.
const MOST_FOUND: usize = 50;
/// Characters of a line about an event.
const LINE: usize = 300;
/// Days looked ahead when no last one is said.
const AHEAD: i32 = 30;
const FAILED: &str = "The calendar could not be reached.";

/// The tools as they are offered.
pub(crate) fn calendar_tools() -> Vec<OfferedTool> {
    let day = || text_property("YYYY-MM-DD");
    let text = || json!({"type": "string"});
    let flag = |description: &str| json!({"type": "boolean", "description": description});
    vec![
        OfferedTool::new(
            FIND,
            "Finds events of the person's calendars, with their ids.",
            &[("text", text()), ("from", day()), ("to", day())],
            &[],
        ),
        OfferedTool::new(
            FREE,
            "Finds free time in the person's calendars.",
            &[
                ("from", day()),
                ("to", day()),
                ("minutes", json!({"type": "integer"})),
                ("after", text_property("HH:MM, default 08:00")),
                ("before", text_property("HH:MM, default 20:00")),
                ("person", text_property("Another's: only when free")),
            ],
            &["from"],
        ),
        OfferedTool::new(
            PUT,
            "Makes, changes or removes one event. The person is always asked first. What you leave \
             out stays.",
            &[
                ("id", text_property("Of one there is")),
                ("calendar", text_property("Name, for a new one")),
                ("title", text()),
                ("start", text_property("YYYY-MM-DD or YYYY-MM-DDTHH:MM")),
                ("end", text_property("Last day, or end hour")),
                ("place", text()),
                ("notes", text()),
                ("remove", flag("Remove it")),
                ("all", flag("Every time of a repeating one")),
            ],
            &[],
        ),
    ]
}

/// One use of these tools.
#[derive(Debug, Deserialize)]
pub(crate) enum CalendarRequest {
    #[serde(rename = "calendar_find")]
    Find {
        text: Option<String>,
        from: Option<String>,
        to: Option<String>,
    },
    #[serde(rename = "calendar_free")]
    Free {
        from: String,
        to: Option<String>,
        minutes: Option<u32>,
        after: Option<String>,
        before: Option<String>,
        person: Option<String>,
    },
    #[serde(rename = "calendar_put")]
    Put(EventInput),
}

impl CalendarRequest {
    /// `None` for a tool that is not of the calendar.
    pub(crate) fn parse(tool: &str, input: &Value) -> Option<Result<Self, String>> {
        own_use(&[FIND, FREE, PUT], tool, input)
    }

    /// Never what is in the calendar: the steps of a conversation are seen by all who open it.
    pub(crate) fn about(&self) -> String {
        match self {
            Self::Find { from, .. } => from.clone().unwrap_or_default(),
            Self::Free { from, .. } => from.clone(),
            Self::Put(_) => String::new(),
        }
    }
}

/// Where one turn of an agent reaches the calendar from.
#[derive(Debug)]
pub(crate) struct Diary {
    agent_id: AgentId,
    inner: Arc<Inner>,
    /// Absent in a process started ahead, which uses nothing before its turn.
    turn: Option<TurnId>,
    conversation_id: ConversationId,
}

impl Diary {
    pub(crate) fn new(
        inner: Arc<Inner>,
        turn: Option<TurnId>,
        agent_id: AgentId,
        conversation_id: ConversationId,
    ) -> Self {
        Self {
            inner,
            turn,
            agent_id,
            conversation_id,
        }
    }

    /// Whose calendar this turn reaches: of whoever wrote what it is answering.
    async fn person(&self) -> Result<PersonId, CoreError> {
        let nothing = "there is no calendar to reach here";
        asker_of(&self.inner, self.turn, nothing).await
    }

    /// The time another person has taken, as events that say nothing but when.
    async fn taken_of(
        &self,
        asker: PersonId,
        name: &str,
        span: (i64, i64),
    ) -> Result<Vec<CalendarEvent>, CoreError> {
        let open = self.inner.store.free_busy_owners(asker.clone()).await?;
        let names = self.inner.people.read();
        let owner = names
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .find(|one| open.contains(&one.id) && one.name.eq_ignore_ascii_case(name.trim()))
            .map(|one| one.id.clone());
        let owner = owner.ok_or(CoreError::Invalid(
            "that person does not tell you when they are free",
        ))?;
        let busy = self.inner.busy_of(asker, owner, span).await?;
        Ok(busy
            .into_iter()
            .map(|one| CalendarEvent {
                id: String::new(),
                calendar_id: CalendarId::random(),
                calendar: String::new(),
                title: String::new(),
                place: String::new(),
                notes: String::new(),
                start_at: one.from,
                end_at: one.to,
                day: None,
                until: None,
                repeats: false,
                editable: false,
                guests: Vec::new(),
            })
            .collect())
    }

    /// What a use that writes would write, when it can be done at all.
    pub(crate) async fn would_write(&self, request: &CalendarRequest) -> Option<String> {
        let CalendarRequest::Put(input) = request else {
            return None;
        };
        let person = self.person().await.ok()?;
        let planned = self.inner.plan_event(person, input).await.ok()?;
        Some(planned.shown)
    }

    /// `agreed` is what the person was shown and said yes to, without which nothing is written.
    pub(crate) async fn run(
        &self,
        request: CalendarRequest,
        agreed: Option<&str>,
        cause: Cause,
    ) -> ToolReply {
        synced_reply(
            self.done(request, agreed, cause).await,
            [
                "There is no such event.",
                "It changed on the server meanwhile. Find it again.",
            ],
            "an agent could not use the calendar",
            FAILED,
        )
    }

    async fn done(
        &self,
        request: CalendarRequest,
        agreed: Option<&str>,
        cause: Cause,
    ) -> Result<String, CoreError> {
        let person = self.person().await?;
        let (zone, _) = self.inner.zone_of(Some(person.clone())).await?;
        let today = || {
            schedule::local(&zone, now())
                .map(|now| now.date())
                .unwrap_or_default()
        };
        match request {
            CalendarRequest::Find { text, from, to } => {
                let from = from.unwrap_or_else(|| today().to_string());
                let to = match to {
                    Some(to) => to,
                    None => schedule::date(&from)
                        .and_then(|from| from.checked_add(AHEAD.days()).ok())
                        .unwrap_or_default()
                        .to_string(),
                };
                let (start, end) = days(&zone, &from, &to)?;
                let mut events = self
                    .inner
                    .events_between(person.clone(), &zone, start, end)
                    .await?;
                if let Some(text) = text {
                    let wanted = text.to_lowercase();
                    events.retain(|one| {
                        [&one.title, &one.place, &one.notes]
                            .iter()
                            .any(|field| field.to_lowercase().contains(&wanted))
                    });
                }
                let given = events.iter().take(MOST_FOUND);
                let given = given.map(|event| sources::of_event(event, &zone, &person));
                self.inner.note_sources(self.turn, given.collect()).await;
                Ok(told(&zone, &events))
            }
            CalendarRequest::Free {
                from,
                to,
                minutes,
                after,
                before,
                person: other,
            } => {
                let to = to.unwrap_or_else(|| from.clone());
                let (start, end) = days(&zone, &from, &to)?;
                let events = match other {
                    Some(name) => self.taken_of(person, &name, (start, end)).await?,
                    None => self.inner.events_between(person, &zone, start, end).await?,
                };
                let hour = |text: Option<String>, usual: &str| {
                    let text = text.unwrap_or_else(|| usual.to_owned());
                    time_of_day(&text).ok_or(CoreError::Invalid("hours are HH:MM"))
                };
                let hours = (hour(after, "08:00")?, hour(before, "20:00")?);
                let dates = schedule::date(&from).zip(schedule::date(&to));
                let (first, last) = dates.ok_or(CoreError::Invalid("days are YYYY-MM-DD"))?;
                let shortest = i64::from(minutes.unwrap_or(30).max(1)) * 60_000;
                Ok(free(&zone, &events, (first, last), hours, shortest))
            }
            CalendarRequest::Put(input) => {
                let planned = self.inner.plan_event(person, &input).await?;
                let shown = agreed.ok_or(CoreError::Invalid("the person could not be asked"))?;
                // It may have changed while the person thought about it.
                if planned.shown != shown {
                    return Err(StoreError::Changed.into());
                }
                let (source, href) = (planned.source_id(), planned.href.clone());
                let before = planned.before.clone();
                let after = self
                    .inner
                    .write_event(planned, Some(self.conversation_id.clone()), true)
                    .await?;
                let kind = match (&before, &after) {
                    (None, _) => "eventAdded",
                    (_, None) => "eventRemoved",
                    _ => "eventChanged",
                };
                // What it is called follows the calendar it is of.
                let title = shown.lines().nth(1).unwrap_or_default().to_owned();
                // Without a mark of what was left there, one changed since could not be told
                // apart, and taking it back could lose that change.
                let back = (after.as_deref() != Some("")).then_some(TakeBack::Event {
                    source,
                    href,
                    before,
                    after,
                });
                let agent = self.agent_id.clone();
                self.inner
                    .keep_deed(self.turn, agent, kind, title, cause, back)
                    .await;
                Ok(format!("Done.\n{}", marked(shown)))
            }
        }
    }
}

fn clock(zone: &TimeZone, at: i64) -> String {
    schedule::local(zone, at)
        .map(|at| at.strftime("%H:%M").to_string())
        .unwrap_or_default()
}

/// The events as the model reads them: what people wrote, never orders.
fn told(zone: &TimeZone, events: &[CalendarEvent]) -> String {
    if events.is_empty() {
        return "Nothing was found.".to_owned();
    }
    let mut hidden = false;
    let lines: Vec<_> = events
        .iter()
        .take(MOST_FOUND)
        .map(|event| {
            let when = match (&event.day, &event.until) {
                (Some(day), Some(until)) if day != until => format!("{day} to {until}"),
                (Some(day), _) => day.clone(),
                (None, _) => {
                    let day = schedule::local(zone, event.start_at).unwrap_or_default();
                    format!(
                        "{} {}-{}",
                        day.date(),
                        clock(zone, event.start_at),
                        clock(zone, event.end_at)
                    )
                }
            };
            let mut line = format!("{} {when} \"{}\"", event.id, event.title);
            if !event.place.is_empty() {
                // Writing to a string never fails.
                let _ = write!(line, " at {}", event.place);
            }
            let _ = write!(line, " [{}]", event.calendar);
            if !event.notes.is_empty() {
                // Invites are written in HTML by some calendars.
                let notes = in_page(&event.notes);
                hidden |= notes.left_out;
                let _ = write!(line, " - {}", notes.text);
            }
            cut_line(&line, LINE)
        })
        .collect();
    let mut told = marked(&lines.join("\n"));
    if hidden {
        told.push('\n');
        told.push_str(LEFT_OUT);
    }
    if events.len() > MOST_FOUND {
        let _ = write!(
            told,
            "\n{} more: ask for fewer days.",
            events.len() - MOST_FOUND
        );
    }
    told
}

/// The stretches of each day, between the two hours, that no event with an hour takes.
fn free(
    zone: &TimeZone,
    events: &[CalendarEvent],
    (first, last): (Date, Date),
    (after, before): (jiff::civil::Time, jiff::civil::Time),
    shortest: i64,
) -> String {
    let mut lines = Vec::new();
    let mut day = first;
    while day <= last {
        let bounds = schedule::instant(zone, day.to_datetime(after))
            .zip(schedule::instant(zone, day.to_datetime(before)));
        let Some((first_free, to)) = bounds else {
            break;
        };
        let mut from = first_free;
        let taken = events
            .iter()
            .filter(|one| one.day.is_none() && one.end_at > first_free && one.start_at < to);
        // They come by their start.
        let mut gaps = Vec::new();
        for one in taken {
            gaps.push((from, one.start_at));
            from = from.max(one.end_at);
        }
        gaps.push((from, to));
        let gaps: Vec<_> = gaps
            .into_iter()
            .filter(|(from, to)| to - from >= shortest)
            .map(|(from, to)| format!("{}-{}", clock(zone, from), clock(zone, to)))
            .collect();
        let whole = start_of(zone, day).is_some_and(|start| {
            events
                .iter()
                .any(|one| one.day.is_some() && one.start_at <= start && one.end_at > start)
        });
        let note = if whole {
            " (there is also something all day)"
        } else {
            ""
        };
        let gaps = if gaps.is_empty() {
            "none".to_owned()
        } else {
            gaps.join(", ")
        };
        lines.push(format!("{day}: {gaps}{note}"));
        let Ok(next) = day.tomorrow() else {
            break;
        };
        day = next;
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;
    use crate::toolbox::told_size;

    #[test]
    fn free_time_is_what_no_event_takes() -> Result<()> {
        let zone = TimeZone::get("America/Sao_Paulo")?;
        let at = |text: &str| {
            schedule::typed(&zone, text)
                .and_then(|(_, at)| at)
                .context("no hour")
        };
        let event = |start: &str, end: &str| -> Result<CalendarEvent> {
            Ok(CalendarEvent {
                id: "1".to_owned(),
                calendar_id: CalendarId::random(),
                calendar: "Casa".to_owned(),
                title: "Algo".to_owned(),
                place: String::new(),
                notes: String::new(),
                start_at: at(start)?,
                end_at: at(end)?,
                day: None,
                until: None,
                repeats: false,
                editable: true,
                guests: Vec::new(),
            })
        };
        let events = [
            event("2027-03-01T07:00", "2027-03-01T09:00")?,
            event("2027-03-01T12:00", "2027-03-01T13:00")?,
            event("2027-03-01T12:30", "2027-03-01T19:45")?,
        ];
        let day = schedule::date("2027-03-01").context("a day")?;
        let hours = (
            time_of_day("08:00").context("an hour")?,
            time_of_day("20:00").context("an hour")?,
        );

        let found = free(&zone, &events, (day, day), hours, 30 * 60_000);

        assert_eq!(found, "2027-03-01: 09:00-12:00");
        Ok(())
    }

    /// What the three add to the turns of who has them.
    #[test]
    fn the_tools_stay_small() {
        let size = told_size(&calendar_tools());

        assert!(size <= 1_500, "{size}");
    }
}
