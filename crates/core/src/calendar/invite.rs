//! Inviting people to an event and taking their yes, no and maybe back, by mail and iTIP. An
//! answer that arrived is data from a stranger: it is read with limits, changes one event only
//! when it comes from who was invited to it, and nothing is ever sent because of it.

use std::{collections::HashSet, sync::Arc};

use anarchy_store::{CalendarKind, PersonId, StoreError};
use anarchy_tools::MailBytes;
use jiff::Timestamp;
use serde::Serialize;

use super::{
    event::{self, Moment, moment_like, utc},
    ical::{self, Component, Property},
    write::{Planned, parse_id, times_of},
};
use crate::{
    Core, CoreError, Inner, log,
    mail::{Letter, Mailbox, parser, plain_address},
    now,
};

/// The parameter that tells a calendar server not to send the invitation itself (RFC 6638), and
/// what marks the guests invited from here.
const OURS: &str = "SCHEDULE-AGENT";
const MOST_GUESTS: usize = 20;
/// Bytes of the calendar of an answer.
const LARGEST_ANSWER: usize = 64 * 1024;

/// Someone invited, and what they answered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Guest {
    pub address: String,
    /// `waiting`, `yes`, `no` or `maybe`.
    pub answer: &'static str,
}

fn address_of(property: &Property) -> Option<&str> {
    let (scheme, address) = property.value.split_once(':')?;
    scheme.eq_ignore_ascii_case("mailto").then_some(address)
}

/// Who was invited from here to an event.
pub(super) fn guests(event: &Component) -> Vec<Guest> {
    let ours = event
        .properties
        .iter()
        .filter(|one| one.name == "ATTENDEE" && one.parameter(OURS).is_some());
    ours.filter_map(|one| {
        let answer = match one.parameter("PARTSTAT").map(str::to_ascii_uppercase) {
            Some(state) if state == "ACCEPTED" => "yes",
            Some(state) if state == "DECLINED" => "no",
            Some(state) if state == "TENTATIVE" => "maybe",
            _ => "waiting",
        };
        Some(Guest {
            address: address_of(one)?.to_owned(),
            answer,
        })
    })
    .collect()
}

fn attendee(address: &str, state: &str, ours: bool) -> Property {
    let mut property = Property::new("ATTENDEE", format!("mailto:{address}"));
    property.parameters = format!(";ROLE=REQ-PARTICIPANT;PARTSTAT={state};RSVP=TRUE");
    if ours {
        property.parameters.push_str(&format!(";{OURS}=CLIENT"));
    }
    property
}

fn organizer(address: &str) -> Property {
    Property::new("ORGANIZER", format!("mailto:{address}"))
}

/// The calendar a guest receives: the event alone, with its times as instants, which every
/// program reads in the right zone, and none of its notes.
fn invitation(event: &Component, organizer_address: &str, guests: &[String]) -> Option<String> {
    let zone = jiff::tz::TimeZone::UTC;
    let (start, end) = times_of(event, &zone)?;
    let mut sent = Component::new("VEVENT");
    for name in ["UID", "SEQUENCE", "SUMMARY", "LOCATION"] {
        if let Some(property) = event.property(name) {
            sent.set(property.clone());
        }
    }
    sent.set(Property::new("DTSTAMP", utc(now())));
    sent.set(moment_like("DTSTART", None, start));
    sent.set(moment_like("DTEND", None, end));
    sent.set(organizer(organizer_address));
    for guest in guests {
        sent.properties.push(attendee(guest, "NEEDS-ACTION", false));
    }
    let mut calendar = Component::new("VCALENDAR");
    calendar.set(Property::new("VERSION", "2.0"));
    calendar.set(Property::new("PRODID", "-//anarchy-bot//EN"));
    calendar.set(Property::new("METHOD", "REQUEST"));
    calendar.inner.push(sent);
    Some(calendar.written())
}

/// The words of the invitation: the title, when and where, in the zone of who invites.
fn words(event: &Component, zone: &jiff::tz::TimeZone) -> Option<String> {
    let (start, end) = times_of(event, zone)?;
    let written = |moment: Moment| match moment {
        Moment::Day(day) => day.to_string(),
        Moment::At(at) => Timestamp::from_millisecond(at)
            .map(|at| {
                let zoned = at.to_zoned_datetime(zone.clone());
                zoned.strftime("%Y-%m-%d %H:%M %Z").to_string()
            })
            .unwrap_or_default(),
    };
    let end = match end {
        Moment::Day(after) => Moment::Day(after.yesterday().unwrap_or(after)),
        at => at,
    };
    let lines = [
        event.text("SUMMARY"),
        format!("{} - {}", written(start), written(end)),
        event.text("LOCATION"),
    ];
    let lines: Vec<_> = lines.into_iter().filter(|line| !line.is_empty()).collect();
    Some(lines.join("\n"))
}

fn no(why: &'static str) -> CoreError {
    CoreError::Invalid(why)
}

/// The addresses as they may be invited: each once, none of the person's own.
fn checked(typed: &[String], own: &[&str]) -> Result<Vec<String>, CoreError> {
    let mut seen: HashSet<String> = own.iter().map(|one| one.to_lowercase()).collect();
    let mut guests = Vec::new();
    for one in typed {
        let address = plain_address(one)?;
        if seen.insert(address.to_lowercase()) {
            guests.push(address);
        }
    }
    if guests.is_empty() || guests.len() > MOST_GUESTS {
        return Err(no("say who to invite, up to twenty"));
    }
    Ok(guests)
}

impl Core {
    /// Puts people on an event and sends them the invitation from the person's e-mail, as the
    /// person said yes to. Whoever was invited before and is not now is left out.
    ///
    /// # Errors
    ///
    /// Fails when the event cannot take guests, an address cannot be used, or a server does not
    /// take what is written or sent.
    pub async fn invite_to_event(
        &self,
        person: PersonId,
        id: &str,
        typed: &[String],
    ) -> Result<(), CoreError> {
        let inner = &self.inner;
        let (zone, _) = inner.zone_of(Some(person.clone())).await?;
        let (number, _) = parse_id(id, &zone).ok_or(StoreError::NotFound("event"))?;
        let kept = inner.store.calendar_object(person.clone(), number).await?;
        let source = inner.calendar(person.clone(), &kept.source_id).await?;
        if source.kind != CalendarKind::Caldav {
            return Err(no("that calendar is only read"));
        }
        let mut calendar = ical::parse(&kept.text).ok_or_else(|| no("it cannot be read"))?;
        let master = event::master(&calendar).ok_or_else(|| no("it cannot be read"))?;
        if master.property("RRULE").is_some() {
            return Err(no("an event that repeats takes no guests here"));
        }
        let uid = master
            .value("UID")
            .ok_or_else(|| no("it cannot be read"))?
            .to_owned();
        let account = inner.mail_accounts_of(person.clone(), None).await?;
        let account = account.into_iter().next();
        let account = account.ok_or(StoreError::NotFound("account"))?;
        let from = account.sends_as().to_owned();
        let guests = checked(typed, &[&account.address, &from, &account.user])?;
        for one in &mut calendar.inner {
            if one.name != "VEVENT" {
                continue;
            }
            one.remove("ATTENDEE");
            one.set(organizer(&from));
            for guest in &guests {
                one.properties.push(attendee(guest, "NEEDS-ACTION", true));
            }
        }
        let master = event::master(&calendar).ok_or_else(|| no("it cannot be read"))?;
        let title = master.text("SUMMARY");
        let text = words(master, &zone).ok_or_else(|| no("it has no time"))?;
        let ics = invitation(master, &from, &guests).ok_or_else(|| no("it has no time"))?;
        let planned = Planned::replacing(source.clone(), kept.href.clone(), kept.etag, calendar);
        inner.write_event(planned, None, false).await?;
        inner
            .store
            .keep_invite(person, uid, source.id, kept.href)
            .await?;
        let letter = Letter {
            from: Mailbox {
                name: String::new(),
                address: from,
            },
            to: guests
                .iter()
                .map(|address| Mailbox {
                    name: String::new(),
                    address: address.clone(),
                })
                .collect(),
            cc: Vec::new(),
            bcc: Vec::new(),
            subject: title,
            text,
            in_reply_to: None,
            references: Vec::new(),
            files: Vec::new(),
            calendar: Some(ics),
        };
        let sent = inner
            .send_letter(&account, &letter, &[])
            .await
            .map_err(|(_, error)| error)?;
        inner.keep_copy(&account, &sent).await;
        Ok(())
    }
}

/// What an answer to an invitation says: the name of the event, who and what.
struct Answer {
    uid: String,
    address: String,
    state: &'static str,
    sequence: u32,
}

fn sequence_of(event: &Component) -> u32 {
    let number = event.value("SEQUENCE");
    number.and_then(|one| one.parse().ok()).unwrap_or_default()
}

/// The answer a message carries, only when it is of who sent the message.
fn answer_in(bytes: &[u8]) -> Option<Answer> {
    let message = parser().parse(bytes)?;
    let from = message.from()?.first()?.address()?.to_ascii_lowercase();
    let calendar = message.parts().find_map(|part| {
        let text = part
            .text()
            .filter(|_| part.is_content_type("text", "calendar"))?;
        (text.len() <= LARGEST_ANSWER).then(|| ical::parse(&text))?
    })?;
    if !calendar.value("METHOD")?.eq_ignore_ascii_case("REPLY") {
        return None;
    }
    let event = calendar.events().next()?;
    let attendee = event.properties.iter().find(|one| {
        one.name == "ATTENDEE"
            && address_of(one).is_some_and(|address| address.eq_ignore_ascii_case(&from))
    })?;
    let state = attendee.parameter("PARTSTAT")?.to_ascii_uppercase();
    let state = ["ACCEPTED", "DECLINED", "TENTATIVE"]
        .into_iter()
        .find(|one| *one == state)?;
    Some(Answer {
        uid: event.value("UID")?.to_owned(),
        address: from,
        state,
        sequence: sequence_of(event),
    })
}

impl Inner {
    /// Whether a message that arrived may carry an answer: only one with parts, or of a calendar.
    pub(crate) fn may_answer_invite(&self, message: &MailBytes) -> bool {
        let parsed = parser().parse_headers(&message.bytes);
        let kind = parsed.as_ref().and_then(|one| one.content_type());
        kind.is_some_and(|kind| {
            kind.ctype().eq_ignore_ascii_case("multipart")
                || kind
                    .subtype()
                    .is_some_and(|sub| sub.eq_ignore_ascii_case("calendar"))
        })
    }

    /// Writes into the event what a message answers, when it answers an invitation of the person.
    /// What fails is logged: it is a stranger's message, and nothing of the look depends on it.
    pub(crate) async fn take_invite_answer(self: &Arc<Self>, person: PersonId, bytes: &[u8]) {
        let Some(answer) = answer_in(bytes) else {
            return;
        };
        if let Err(error) = self.write_answer(person, answer).await {
            log("could not keep the answer to an invitation", &error);
        }
    }

    async fn write_answer(
        self: &Arc<Self>,
        person: PersonId,
        answer: Answer,
    ) -> Result<(), CoreError> {
        let Some((source_id, href)) = self.store.invite(person.clone(), answer.uid).await? else {
            return Ok(());
        };
        let kept = self
            .store
            .calendar_object_at(person.clone(), source_id.clone(), href.clone())
            .await?;
        let mut calendar = ical::parse(&kept.text).ok_or_else(|| no("it cannot be read"))?;
        let mut changed = false;
        for one in &mut calendar.inner {
            // One sent before it was changed answers another time.
            if one.name != "VEVENT" || answer.sequence < sequence_of(one) {
                continue;
            }
            for property in &mut one.properties {
                let invited = property.name == "ATTENDEE"
                    && property.parameter(OURS).is_some()
                    && address_of(property)
                        .is_some_and(|address| address.eq_ignore_ascii_case(&answer.address));
                if invited && property.parameter("PARTSTAT") != Some(answer.state) {
                    let address = address_of(property).unwrap_or_default().to_owned();
                    *property = attendee(&address, answer.state, true);
                    changed = true;
                }
            }
        }
        if changed {
            let source = self.calendar(person, &source_id).await?;
            let planned = Planned::replacing(source, href, kept.etag, calendar);
            self.write_event(planned, None, false).await?;
            self.tell(crate::Event::Calendar);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;

    fn reply(from: &str, attendee: &str, method: &str) -> String {
        format!(
            "From: {from}\r\nContent-Type: text/calendar; method={method}\r\n\r\n\
             BEGIN:VCALENDAR\r\nMETHOD:{method}\r\nBEGIN:VEVENT\r\nUID:u1\r\n\
             ATTENDEE;PARTSTAT=ACCEPTED:mailto:{attendee}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
        )
    }

    #[test]
    fn an_answer_counts_only_of_who_sent_it() -> Result<()> {
        let mine = reply("Bia <bia@example.com>", "BIA@example.com", "REPLY");
        let answer = answer_in(mine.as_bytes()).context("no answer")?;
        assert_eq!((answer.uid.as_str(), answer.state), ("u1", "ACCEPTED"));
        for other in [
            reply("theo@example.com", "bia@example.com", "REPLY"),
            reply("bia@example.com", "bia@example.com", "REQUEST"),
        ] {
            assert!(answer_in(other.as_bytes()).is_none(), "{other}");
        }
        Ok(())
    }

    #[test]
    fn only_the_guests_invited_from_here_are_told() -> Result<()> {
        let mut event = Component::new("VEVENT");
        event.properties = vec![
            attendee("bia@example.com", "TENTATIVE", true),
            attendee("x@example.com", "ACCEPTED", false),
        ];
        assert_eq!(
            guests(&event),
            [Guest {
                address: "bia@example.com".to_owned(),
                answer: "maybe"
            }]
        );
        Ok(())
    }
}
