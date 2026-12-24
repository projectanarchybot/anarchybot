//! A sure form of asking, done by the program without a bot: the same functions and rights as the
//! screen, the message and a short answer written in the conversation, and a row to undo.

use std::{collections::BTreeSet, sync::Arc};

use anarchy_store::{
    Adjusting, Adjustment, AgentId, ApprovalId, ConversationId, ItemFilter, ItemId, Language,
    MessageId, NewMessage, PersonId, Role, Under, plain,
};
use jiff::{Timestamp, ToSpan, tz::TimeZone};

use crate::{
    CoreError, Event, Inner, ItemInput,
    adjusting::Setting,
    items::schedule::instant,
    now, sender,
    sure_forms::{Sure, recognize},
};

/// How far ahead an appointment is looked for by its name.
const AHEAD_DAYS: i64 = 60;
const USUAL_LISTS: [&str; 5] = [
    "compras",
    "shopping",
    "mercado",
    "lista de compras",
    "shopping list",
];

/// What was done, and what undoes it, when it changed something.
struct Done {
    answer: String,
    row: Option<(Setting, ItemId, u32, String)>,
}

impl Done {
    fn told(answer: String) -> Self {
        Self { answer, row: None }
    }
}

/// A name as it is compared, without capitals and accents.
fn bare(name: &str) -> String {
    name.chars()
        .flat_map(char::to_lowercase)
        .map(plain)
        .collect()
}

fn capitalized(title: &str) -> String {
    let mut letters = title.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect()
}

/// `14:00` of a moment, where the person is.
fn clock(zone: &TimeZone, at: i64) -> String {
    Timestamp::from_millisecond(at).map_or_else(
        |_| String::new(),
        |at| at.to_zoned(zone.clone()).strftime("%H:%M").to_string(),
    )
}

impl Inner {
    /// Whether the message was wholly done without a bot: then nothing else is to be done with
    /// it. Only for the main bot, and only when nothing comes with the message.
    pub(crate) async fn done_without_a_bot(
        self: &Arc<Self>,
        id: &ConversationId,
        message: &NewMessage,
    ) -> Result<bool, CoreError> {
        if !message.quotes.is_empty() || !message.uses.is_empty() {
            return Ok(false);
        }
        let Some(sure) = recognize(&message.text) else {
            return Ok(false);
        };
        let person = sender(message);
        if !self.store.pace().await?.shortcuts || self.role_of(&person).await? < Role::Member {
            return Ok(false);
        }
        let (conversation, (answering, answered)) = self.answerers(id, message, None).await?;
        let Some(main) = self.assistant_of(&person).await? else {
            return Ok(false);
        };
        if answering != [main.clone()] || self.driving.waits(id) || self.calls.on_call(id, &main) {
            return Ok(false);
        }
        // Held so that nothing else is said between the look and the writing.
        let order = self.order.lock().await;
        if !self.store.at_rest(id.clone(), message.id.clone()).await?
            || self.store.going_meeting(id.clone()).await?.is_some()
        {
            return Ok(false);
        }
        let language = self.spoken_language(id, &person).await?;
        let Some(done) = self.carry_sure(&person, sure, language).await? else {
            return Ok(false);
        };
        let message = NewMessage {
            answered,
            ..message.clone()
        };
        self.answer_for(id, &main, message, done, &conversation)
            .await?;
        drop(order);
        self.follow_up(id).await;
        Ok(true)
    }

    async fn answer_for(
        &self,
        id: &ConversationId,
        main: &AgentId,
        message: NewMessage,
        done: Done,
        conversation: &anarchy_store::Conversation,
    ) -> Result<(), CoreError> {
        let answer_id = MessageId::random();
        let at = message.at;
        self.store
            .put_apart(
                id.clone(),
                message.clone(),
                main.clone(),
                answer_id.clone(),
                done.answer.clone(),
            )
            .await?;
        self.tell_sent(conversation, message.clone(), Vec::new());
        self.tell_said(id.clone(), main.clone(), answer_id.clone(), at, done.answer);
        let Some((setting, item, version, title)) = done.row else {
            return Ok(());
        };
        let adjustment = Adjustment {
            id: ApprovalId::random().to_string(),
            setting: setting.key().to_owned(),
            name: Some(title),
            before: Some(String::new()),
            after: Some(version.to_string()),
            undone: false,
        };
        let (conversation_id, message_id) = self
            .store
            .keep_adjustment(Adjusting {
                under: Under::Message(answer_id),
                person: sender(&message),
                shown: adjustment.clone(),
                target: Some(item.to_string()),
                kept: None,
                browser: None,
                at: now(),
            })
            .await?;
        self.tell(Event::Adjusted {
            conversation_id,
            message_id,
            adjustment,
        });
        Ok(())
    }

    async fn spoken_language(
        &self,
        id: &ConversationId,
        person: &PersonId,
    ) -> Result<Language, CoreError> {
        let look = self
            .devices
            .spoken_from(id)
            .and_then(|browser| self.devices.look(&browser));
        match look {
            Some(look) if look.language == "en" => Ok(Language::En),
            Some(_) => Ok(Language::Pt),
            None => self.language_of(person.clone()).await,
        }
    }

    /// `None` when something is in doubt after all, and the bot is to be asked.
    async fn carry_sure(
        self: &Arc<Self>,
        person: &PersonId,
        sure: Sure,
        language: Language,
    ) -> Result<Option<Done>, CoreError> {
        let english = language == Language::En;
        match sure {
            Sure::Put { title, list } => self.put_on_list(person, &title, list, english).await,
            Sure::Tick { title } => self.tick_off(person, &title, english).await,
            Sure::Remind {
                title,
                hour,
                minute,
                tomorrow,
            } => {
                self.remind_of(person, &title, (hour, minute), tomorrow, english)
                    .await
            }
            Sure::Today => Ok(Some(self.told_today(person, english).await?)),
            Sure::When { what } => self.told_when(person, &what, english).await,
        }
    }

    async fn entries(&self, person: &PersonId) -> Result<Vec<anarchy_store::Item>, CoreError> {
        let filter = ItemFilter {
            kind: Some("entry".to_owned()),
            done: Some(false),
            limit: 500,
            ..ItemFilter::default()
        };
        Ok(self.store.items(Some(person.clone()), filter).await?)
    }

    async fn put_on_list(
        self: &Arc<Self>,
        person: &PersonId,
        title: &str,
        named: Option<String>,
        english: bool,
    ) -> Result<Option<Done>, CoreError> {
        let entries = self.entries(person).await?;
        let lists: BTreeSet<&str> = entries.iter().map(|one| one.list.as_str()).collect();
        let list = match &named {
            Some(named) => lists.iter().find(|list| bare(list) == bare(named)),
            None => lists
                .iter()
                .find(|list| USUAL_LISTS.contains(&bare(list).as_str()))
                .or_else(|| lists.first().filter(|_| lists.len() == 1)),
        };
        let list = match list {
            Some(list) => (*list).to_owned(),
            None if named.is_none() && lists.is_empty() => {
                if english { "Shopping" } else { "Compras" }.to_owned()
            }
            None => return Ok(None),
        };
        // One already there is for the bot to say.
        if entries
            .iter()
            .any(|one| one.list == list && bare(&one.title) == bare(title))
        {
            return Ok(None);
        }
        let input = ItemInput {
            kind: Some("entry".to_owned()),
            list: Some(list.clone()),
            title: Some(title.to_owned()),
            ..ItemInput::default()
        };
        let saved = self.as_core().save_item(person.clone(), input).await?;
        let answer = if english {
            format!("Added {title} to the list {list}.")
        } else {
            format!("Anotado: {title} está na lista {list}.")
        };
        Ok(Some(Done {
            answer,
            row: Some((Setting::Listed, saved.id, saved.version, saved.title)),
        }))
    }

    async fn tick_off(
        self: &Arc<Self>,
        person: &PersonId,
        title: &str,
        english: bool,
    ) -> Result<Option<Done>, CoreError> {
        let entries = self.entries(person).await?;
        let mut found = entries
            .into_iter()
            .filter(|one| bare(&one.title) == bare(title));
        let (Some(one), None) = (found.next(), found.next()) else {
            return Ok(None);
        };
        self.as_core()
            .finish_item(person.clone(), one.id.clone(), true)
            .await?;
        let now = self
            .store
            .item(Some(person.clone()), one.id.clone())
            .await?;
        let answer = if english {
            format!("Done: {} is ticked off.", now.title)
        } else {
            format!("Feito: risquei {}.", now.title)
        };
        Ok(Some(Done {
            answer,
            row: Some((Setting::Ticked, now.id, now.version, now.title)),
        }))
    }

    async fn remind_of(
        self: &Arc<Self>,
        person: &PersonId,
        title: &str,
        (hour, minute): (u8, u8),
        tomorrow: bool,
        english: bool,
    ) -> Result<Option<Done>, CoreError> {
        let zone = self.zone_of(Some(person.clone())).await?.0;
        let today = Timestamp::now().to_zoned(zone.clone()).date();
        let day = if tomorrow {
            today.tomorrow().ok()
        } else {
            Some(today)
        };
        let due = day.map(|day| day.at(hour.cast_signed(), minute.cast_signed(), 0, 0));
        // An hour already gone may be of tomorrow: that is for the bot to ask.
        let ahead = due
            .and_then(|due| instant(&zone, due))
            .filter(|at| *at > now());
        let (Some(due), Some(_)) = (due, ahead) else {
            return Ok(None);
        };
        let title = capitalized(title);
        let input = ItemInput {
            kind: Some("reminder".to_owned()),
            title: Some(title.clone()),
            date: Some(due.strftime("%Y-%m-%dT%H:%M").to_string()),
            ..ItemInput::default()
        };
        let saved = self.as_core().save_item(person.clone(), input).await?;
        let at = format!("{hour:02}:{minute:02}");
        let answer = match (english, tomorrow) {
            (true, false) => format!("Done: I will remind you of “{title}” today at {at}."),
            (true, true) => format!("Done: I will remind you of “{title}” tomorrow at {at}."),
            (false, false) => format!("Combinado: lembro você de “{title}” hoje às {at}."),
            (false, true) => format!("Combinado: lembro você de “{title}” amanhã às {at}."),
        };
        Ok(Some(Done {
            answer,
            row: Some((Setting::Reminded, saved.id, saved.version, saved.title)),
        }))
    }

    /// Appointments and reminders of the days from `from` to `to`, and the events of calendars:
    /// each with its title, day and, when it has one, moment.
    async fn on_calendar(
        &self,
        person: &PersonId,
        zone: &TimeZone,
        from: jiff::civil::Date,
        to: jiff::civil::Date,
    ) -> Result<Vec<(String, String, Option<i64>)>, CoreError> {
        let filter = ItemFilter {
            from: Some(from.to_string()),
            to: Some(to.to_string()),
            done: Some(false),
            limit: 500,
            ..ItemFilter::default()
        };
        let items = self.store.items(Some(person.clone()), filter).await?;
        let mut found: Vec<_> = items
            .into_iter()
            .filter(|item| item.kind == "appointment" || item.kind == "reminder")
            .filter_map(|item| Some((item.title, item.day?, item.due_at)))
            .collect();
        let start = instant(zone, from.at(0, 0, 0, 0));
        let end = to
            .tomorrow()
            .ok()
            .and_then(|next| instant(zone, next.at(0, 0, 0, 0)));
        if let Some((start, end)) = start.zip(end) {
            let events = self
                .events_between(person.clone(), zone, start, end)
                .await?;
            found.extend(events.into_iter().filter_map(|event| {
                let day = event.day.clone().or_else(|| {
                    let at = Timestamp::from_millisecond(event.start_at).ok()?;
                    Some(at.to_zoned(zone.clone()).date().to_string())
                })?;
                let at = event.day.is_none().then_some(event.start_at);
                Some((event.title, day, at))
            }));
        }
        found.sort_by(|one, other| (&one.1, one.2, &one.0).cmp(&(&other.1, other.2, &other.0)));
        Ok(found)
    }

    async fn told_today(&self, person: &PersonId, english: bool) -> Result<Done, CoreError> {
        let zone = self.zone_of(Some(person.clone())).await?.0;
        let today = Timestamp::now().to_zoned(zone.clone()).date();
        let found = self.on_calendar(person, &zone, today, today).await?;
        let lines: Vec<_> = found
            .into_iter()
            .map(|(title, _, at)| match at {
                Some(at) => format!("{} {title}", clock(&zone, at)),
                None => title,
            })
            .collect();
        let answer = match (lines.is_empty(), english) {
            (true, true) => "Nothing on the calendar today.".to_owned(),
            (true, false) => "Nada na agenda hoje.".to_owned(),
            (false, true) => format!("Today: {}.", lines.join("; ")),
            (false, false) => format!("Hoje: {}.", lines.join("; ")),
        };
        Ok(Done::told(answer))
    }

    /// Only when exactly one still ahead has all these words in its name.
    async fn told_when(
        &self,
        person: &PersonId,
        what: &str,
        english: bool,
    ) -> Result<Option<Done>, CoreError> {
        let zone = self.zone_of(Some(person.clone())).await?.0;
        let today = Timestamp::now().to_zoned(zone.clone()).date();
        let last = today
            .checked_add(AHEAD_DAYS.days())
            .map_err(|_| CoreError::Invalid("there is no such day"))?;
        let wanted: Vec<_> = what.split_whitespace().map(bare).collect();
        let now = now();
        let mut found = self
            .on_calendar(person, &zone, today, last)
            .await?
            .into_iter()
            .filter(|(title, _, at)| {
                let title = bare(title);
                wanted.iter().all(|word| title.contains(word.as_str()))
                    && at.is_none_or(|at| at >= now)
            });
        let (Some((title, day, at)), None) = (found.next(), found.next()) else {
            return Ok(None);
        };
        let day: jiff::civil::Date = day
            .parse()
            .map_err(|_| CoreError::Invalid("there is no such day"))?;
        let date = if day == today {
            if english { "today" } else { "hoje" }.to_owned()
        } else if Some(day) == today.tomorrow().ok() {
            if english { "tomorrow" } else { "amanhã" }.to_owned()
        } else {
            let format = if english { "%m/%d" } else { "%d/%m" };
            day.strftime(format).to_string()
        };
        let answer = match at {
            Some(at) => {
                let at = clock(&zone, at);
                let joined = if english { "at" } else { "às" };
                format!("{title}: {date} {joined} {at}.")
            }
            None => format!("{title}: {date}."),
        };
        Ok(Some(Done::told(answer)))
    }
}
