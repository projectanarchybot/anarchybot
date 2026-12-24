//! Plans that clash. What entered or changed in the agenda of a person is looked at, with no
//! model, for another thing at the same time, or too near for the road between two places by the
//! time the person said it takes. A clash is offered as any help is, once for each pair, and
//! nothing is changed.

use anarchy_store::{
    AgentId, CalendarId, ClashLook, HelpKept, ItemFilter, ItemId, KeptObject, Language,
    NewHelpOffer, Often, PersonId, StoreError,
};
use anarchy_tools::text::clean;
use jiff::{ToSpan, civil, tz::TimeZone};
use std::{collections::HashMap, str::FromStr};

use super::{pace_of, words_of_clash};
use crate::{
    Core, CoreError, Event, Inner,
    calendar::{events_of, leaves_free},
    items::schedule,
    log, now,
    prompt::cut_line,
};

/// Looks of one pass of the clock.
const AT_ONCE: u32 = 50;
/// How far ahead plans are looked at.
const AHEAD: i64 = 60 * 24 * 60 * 60 * 1000;
/// Times of one that repeats which are looked at.
const TIMES: usize = 10;
/// How far what is kept may be from its instant: no two zones are further apart.
const MARGIN: i64 = 26 * 60 * 60 * 1000;
/// What an appointment, which has no end, is taken to last.
const APPOINTMENT: i64 = 60 * 60 * 1000;
const HOUR: i64 = 60 * 60 * 1000;
const MINUTE: i64 = 60_000;
/// Offers of a clash stop showing after this.
const SHOWN_FOR: i64 = 2 * 24 * 60 * 60 * 1000;
/// Appointments of the days around one time.
const APPOINTMENTS: u32 = 500;
const LONGEST_TITLE: usize = 40;

/// One time something takes of the day of a person.
#[derive(Debug, Clone)]
pub(super) struct Busy {
    /// What it is a time of: the same for every time of one that repeats.
    pub(super) reference: String,
    pub(super) title: String,
    pub(super) place: String,
    pub(super) start: i64,
    pub(super) end: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    SameTime,
    /// Not enough time for the road, in minutes.
    NoRoad(u32),
}

#[derive(Debug, Clone)]
pub(super) struct Clash {
    pub(super) first: Busy,
    pub(super) second: Busy,
    pub(super) kind: Kind,
}

impl Clash {
    /// Tells a pair from another, whichever of the two was looked at.
    fn pair(&self) -> String {
        let (one, other) = (&self.first.reference, &self.second.reference);
        if one <= other {
            format!("{one}+{other}")
        } else {
            format!("{other}+{one}")
        }
    }
}

/// Whether two times clash, given the minutes the road takes, when the person said.
pub(super) fn between(one: &Busy, other: &Busy, road: Option<u32>) -> Option<Kind> {
    // The same thing kept twice, such as in two calendars, clashes with nothing.
    if one.start == other.start && one.title.to_lowercase() == other.title.to_lowercase() {
        return None;
    }
    // One that takes no time still takes its moment.
    let end = |busy: &Busy| busy.end.max(busy.start.saturating_add(1));
    if one.start < end(other) && other.start < end(one) {
        return Some(Kind::SameTime);
    }
    let road = road?;
    let place = |busy: &Busy| busy.place.trim().to_lowercase();
    let (here, there) = (place(one), place(other));
    if here.is_empty() || there.is_empty() || here == there {
        return None;
    }
    let gap = (other.start - end(one)).max(one.start - end(other));
    (gap < i64::from(road) * MINUTE).then_some(Kind::NoRoad(road))
}

/// What a person's agenda is read with.
struct Agenda {
    person: PersonId,
    zone: TimeZone,
    road: Option<u32>,
    /// Who signs in to each calendar, to tell what they declined.
    users: HashMap<CalendarId, String>,
}

impl Inner {
    async fn agenda_of(&self, person: &PersonId) -> Result<Agenda, CoreError> {
        let (zone, _) = self.zone_of(Some(person.clone())).await?;
        let sources = self.store.calendars(Some(person.clone())).await?;
        Ok(Agenda {
            person: person.clone(),
            zone,
            road: self.store.road_minutes(person.clone()).await?,
            users: sources.into_iter().map(|one| (one.id, one.user)).collect(),
        })
    }

    /// The times an event takes between two instants. Those of whole days take none, nor do those
    /// marked as free time or declined.
    fn times_of_event(agenda: &Agenda, kept: &KeptObject, from: i64, to: i64) -> Vec<Busy> {
        let user = agenda.users.get(&kept.source_id);
        if leaves_free(kept, user.map_or("", String::as_str)) {
            return Vec::new();
        }
        events_of(kept, &agenda.zone, from, to)
            .into_iter()
            .filter(|event| event.day.is_none())
            .map(|event| Busy {
                reference: format!("e{}", kept.seq),
                title: event.title,
                place: event.place,
                start: event.start_at,
                end: event.end_at,
            })
            .collect()
    }

    /// The appointments of the person with an hour in the days around two instants.
    async fn appointments(
        &self,
        agenda: &Agenda,
        from: i64,
        to: i64,
    ) -> Result<Vec<Busy>, CoreError> {
        let day = |at: i64| schedule::local(&agenda.zone, at).map(|here| here.date());
        let (Some(first), Some(last)) = (day(from), day(to)) else {
            return Ok(Vec::new());
        };
        let around = |date: civil::Date, days: i64| {
            let date = date.checked_add(days.days()).unwrap_or(date);
            date.to_string()
        };
        let filter = ItemFilter {
            kind: Some("appointment".to_owned()),
            // A day more each side: what is kept is the day in the zone of each.
            from: Some(around(first, -1)),
            to: Some(around(last, 1)),
            done: Some(false),
            limit: APPOINTMENTS,
            ..ItemFilter::default()
        };
        let items = self
            .store
            .items(Some(agenda.person.clone()), filter)
            .await?;
        Ok(items
            .into_iter()
            .filter(|item| item.owner.as_ref() == Some(&agenda.person))
            .filter_map(|item| {
                let start = item.due_at?;
                let place = item.data.get("where").and_then(|one| one.as_str());
                Some(Busy {
                    reference: format!("i{}", item.id),
                    place: place.unwrap_or_default().to_owned(),
                    title: item.title,
                    start,
                    end: start.saturating_add(APPOINTMENT),
                })
            })
            .collect())
    }

    /// The times of what was looked at which are still to come. Empty when it is gone, takes no
    /// time or is not of the person.
    async fn times_looked_at(
        &self,
        agenda: &Agenda,
        reference: &str,
        at: i64,
    ) -> Result<Vec<Busy>, CoreError> {
        let until = at.saturating_add(AHEAD);
        let mut times = if let Some(seq) = reference.strip_prefix('e') {
            let Ok(seq) = seq.parse() else {
                return Ok(Vec::new());
            };
            match self.store.calendar_object(agenda.person.clone(), seq).await {
                Ok(kept) => Self::times_of_event(agenda, &kept, at, until),
                Err(StoreError::NotFound(_)) => Vec::new(),
                Err(error) => return Err(error.into()),
            }
        } else {
            let Some(id) = reference
                .strip_prefix('i')
                .and_then(|id| ItemId::from_str(id).ok())
            else {
                return Ok(Vec::new());
            };
            let item = self.store.item(Some(agenda.person.clone()), id).await;
            match item {
                Ok(item)
                    if item.kind == "appointment"
                        && item.done_at.is_none()
                        && item.owner.as_ref() == Some(&agenda.person) =>
                {
                    let place = item.data.get("where").and_then(|one| one.as_str());
                    let place = place.unwrap_or_default().to_owned();
                    item.due_at
                        .map(|start| Busy {
                            reference: reference.to_owned(),
                            title: item.title,
                            place,
                            start,
                            end: start.saturating_add(APPOINTMENT),
                        })
                        .into_iter()
                        .collect()
                }
                Ok(_) | Err(StoreError::NotFound(_)) => Vec::new(),
                Err(error) => return Err(error.into()),
            }
        };
        times.retain(|one| one.start >= at && one.start < until);
        times.sort_by_key(|one| one.start);
        times.truncate(TIMES);
        Ok(times)
    }

    /// The first pair of what was looked at that the person was not told of.
    async fn first_clash(
        &self,
        agenda: &Agenda,
        reference: &str,
        at: i64,
    ) -> Result<Option<Clash>, CoreError> {
        let road = i64::from(agenda.road.unwrap_or(0)) * MINUTE;
        for mine in self.times_looked_at(agenda, reference, at).await? {
            let from = mine.start.saturating_sub(road);
            let to = mine.end.max(mine.start + 1).saturating_add(road);
            let kept = self
                .store
                .calendar_objects(agenda.person.clone(), from - MARGIN, to + MARGIN)
                .await?;
            let mut others = self.appointments(agenda, from, to).await?;
            for kept in &kept {
                others.extend(Self::times_of_event(
                    agenda,
                    kept,
                    from - MARGIN,
                    to + MARGIN,
                ));
            }
            others.retain(|other| other.reference != mine.reference);
            others.sort_by_key(|other| (other.start, other.reference.clone()));
            for other in others {
                let Some(kind) = between(&mine, &other, agenda.road) else {
                    continue;
                };
                let (first, second) = if mine.start <= other.start {
                    (mine.clone(), other)
                } else {
                    (other, mine.clone())
                };
                let clash = Clash {
                    first,
                    second,
                    kind,
                };
                let person = agenda.person.clone();
                if !self.store.is_clash_told(person, clash.pair()).await? {
                    return Ok(Some(clash));
                }
            }
        }
        Ok(None)
    }

    /// Looks at what waits to be looked at, for who may be offered something now.
    pub(crate) async fn look_for_clashes(&self, at: i64) -> Result<(), CoreError> {
        let looks = self.store.clash_looks(at, AT_ONCE).await?;
        let mut people: Vec<(PersonId, Vec<ClashLook>)> = Vec::new();
        for look in looks {
            match people.iter_mut().find(|(one, _)| *one == look.person_id) {
                Some((_, of)) => of.push(look),
                None => people.push((look.person_id.clone(), vec![look])),
            }
        }
        for (person, looks) in people {
            // One that fails waits an hour, and holds back nobody else.
            if let Err(error) = self.look_for(&person, looks, at).await {
                log("could not look for plans that clash", &error);
                self.store.put_off_clashes(person, at + HOUR).await?;
            }
        }
        Ok(())
    }

    async fn look_for(
        &self,
        person: &PersonId,
        looks: Vec<ClashLook>,
        at: i64,
    ) -> Result<(), CoreError> {
        // Who did not ask to be offered anything is not told later of what is here now.
        if !self.offers_to(Some(person.clone())).await {
            self.store.drop_clash_looks_of(person.clone()).await?;
            return Ok(());
        }
        let reach = self.store.offering(person.clone()).await?.pace;
        if let Some(until) = self.offer_waits(person, at, reach).await? {
            self.store.put_off_clashes(person.clone(), until).await?;
            return Ok(());
        }
        let agenda = self.agenda_of(person).await?;
        for look in looks {
            match self.first_clash(&agenda, &look.reference, at).await? {
                None => self.store.drop_clash_look(look.reference).await?,
                // One at a time: what else clashes is found by the next pass.
                Some(clash) => return self.offer_clash(&agenda, &clash, reach, at).await,
            }
        }
        Ok(())
    }

    /// The bot that takes care of the agenda: the one that was given it, or else the main one.
    async fn agenda_bot(&self, person: &PersonId) -> Result<Option<AgentId>, CoreError> {
        let agents = self.store.agents().await?;
        let given = agents
            .into_iter()
            .find(|agent| !agent.removed && agent.profile.tools.calendar);
        match given {
            Some(agent) => Ok(Some(agent.id)),
            None => self.assistant_of(person).await,
        }
    }

    async fn offer_clash(
        &self,
        agenda: &Agenda,
        clash: &Clash,
        reach: Often,
        at: i64,
    ) -> Result<(), CoreError> {
        let person = &agenda.person;
        let Some(agent_id) = self.agenda_bot(person).await? else {
            return self.put_off_to_morning(agenda, at).await;
        };
        let language = self.language_of(person.clone()).await?;
        let said = said(&agenda.zone, language, clash);
        let Some(today) = schedule::local(&agenda.zone, at).map(|here| here.date()) else {
            return Ok(());
        };
        let offer = NewHelpOffer {
            person_id: person.clone(),
            agent_id,
            subject: said.subject,
            title: said.title,
            detail: said.detail,
            button: said.button,
            shows_at: at,
            ends_at: clash.first.start.clamp(at + HOUR, at + SHOWN_FOR),
            day: today.to_string(),
            at,
        };
        let kept = self.store.add_offer(offer, pace_of(reach).0).await?;
        if kept == HelpKept::Full {
            return self.put_off_to_morning(agenda, at).await;
        }
        self.store
            .keep_clash_told(person.clone(), clash.pair())
            .await?;
        if kept == HelpKept::Kept {
            self.tell(Event::Workspace);
        }
        Ok(())
    }

    async fn put_off_to_morning(&self, agenda: &Agenda, at: i64) -> Result<(), CoreError> {
        let until = super::next_morning(&agenda.zone, at);
        self.store
            .put_off_clashes(agenda.person.clone(), until)
            .await?;
        Ok(())
    }
}

/// What is offered of a clash. Titles come from whoever wrote them, so they are cut, told as
/// quotes and carry no address.
fn said(zone: &TimeZone, language: Language, clash: &Clash) -> super::Said {
    let words = words_of_clash(language);
    let title = |busy: &Busy| {
        let title =
            cut_line(&clean(&busy.title), LONGEST_TITLE).replace(['“', '”', '"', '<', '>'], "'");
        let address = ["://", "www.", "@"].iter().any(|mark| title.contains(mark));
        if title.is_empty() || address {
            words.unnamed.to_owned()
        } else {
            title
        }
    };
    let when = |busy: &Busy| {
        schedule::local(zone, busy.start)
            .map(|here| here.strftime(words.time).to_string())
            .unwrap_or_default()
    };
    let one = format!("“{}” ({})", title(&clash.first), when(&clash.first));
    let other = format!("“{}” ({})", title(&clash.second), when(&clash.second));
    let (title, detail) = match clash.kind {
        Kind::SameTime => (words.same_time, (words.clash)(&one, &other)),
        Kind::NoRoad(minutes) => (words.no_road, (words.road)(&one, &other, minutes)),
    };
    super::Said {
        subject: format!("clash:{}", clash.pair()),
        title: title.to_owned(),
        detail,
        button: words.button.to_owned(),
    }
}

impl Core {
    /// Looks for plans that clash at a time. The server does it by itself.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read or written.
    pub async fn look_for_clashes(&self, at: i64) -> Result<(), CoreError> {
        let at = at.max(now());
        self.inner.look_for_clashes(at).await
    }
}

#[cfg(test)]
mod tests;
