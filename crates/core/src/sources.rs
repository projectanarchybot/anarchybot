//! Where the answers come from: what a tool of ours gives the bot is noted under its answer, taken
//! from the call itself, never from what the model writes.

use anarchy_store::{
    AnswerSource, ConversationId, Item, MessageId, PersonId, ShownSource, SourceKind, TurnId,
};
use jiff::tz::TimeZone;

use crate::{
    Core, CoreError, Event, Inner, calendar::CalendarEvent, items::schedule, log,
    mail::reading::MailHead,
};

impl Core {
    /// The sources of an answer, as `person` may see them now.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn sources(
        &self,
        conversation_id: ConversationId,
        message_id: MessageId,
        person: PersonId,
    ) -> Result<Vec<ShownSource>, CoreError> {
        let store = &self.inner.store;
        Ok(store.sources(conversation_id, message_id, person).await?)
    }
}

impl Inner {
    /// Notes what was given to the answer of a turn. A process started ahead has none.
    pub(crate) async fn note_sources(&self, turn: Option<TurnId>, sources: Vec<AnswerSource>) {
        let Some(turn) = turn.filter(|_| !sources.is_empty()) else {
            return;
        };
        match self.store.keep_sources(turn, sources).await {
            Ok(Some((conversation_id, message_id))) => self.tell(Event::Sourced {
                conversation_id,
                message_id,
            }),
            Ok(None) => {}
            // The answer goes on without saying where it came from.
            Err(error) => log("could not note where an answer came from", &error),
        }
    }
}

/// A piece with nothing but what every kind has.
pub(crate) fn piece(kind: SourceKind, id: impl ToString, title: &str) -> AnswerSource {
    AnswerSource {
        kind,
        id: id.to_string(),
        title: title.to_owned(),
        day: None,
        item_kind: String::new(),
        list: String::new(),
        owner: None,
    }
}

pub(crate) fn of_item(item: &Item) -> AnswerSource {
    let kind = if item.kind == "document" {
        SourceKind::Document
    } else {
        SourceKind::Thing
    };
    AnswerSource {
        day: item.day.clone(),
        item_kind: item.kind.clone(),
        list: item.list.clone(),
        owner: item.owner.clone(),
        ..piece(kind, &item.id, &item.title)
    }
}

pub(crate) fn of_event(event: &CalendarEvent, zone: &TimeZone, person: &PersonId) -> AnswerSource {
    AnswerSource {
        day: event.day.clone().or_else(|| day(zone, event.start_at)),
        owner: Some(person.clone()),
        ..piece(SourceKind::Event, &event.id, &event.title)
    }
}

pub(crate) fn of_mail(head: &MailHead, zone: &TimeZone, person: &PersonId) -> AnswerSource {
    AnswerSource {
        day: day(zone, head.at),
        owner: Some(person.clone()),
        ..piece(SourceKind::Mail, &head.id, &head.subject)
    }
}

/// The date of an instant where the person is, as the dates of the things are written.
pub(crate) fn day(zone: &TimeZone, at: i64) -> Option<String> {
    schedule::local(zone, at).map(|at| at.date().to_string())
}
