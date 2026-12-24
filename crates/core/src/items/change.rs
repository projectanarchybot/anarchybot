//! What becomes of a thing when it is written, done or put off. Nothing here touches the database:
//! each takes the thing as it is and says what it is to be.

use anarchy_store::{
    AgentId, Author, ConversationId, Item, ItemId, Period, PersonId, Priority, Progress, Repeat,
    Share, Sight, Stage, StoreError,
};
use jiff::{ToSpan, civil::Date, tz::TimeZone};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::{
    kinds::{self, Dated, Kind, MARKS, MEDICINE},
    schedule::{self, HOUR},
};

const LONGEST_TITLE: usize = 200;
const LONGEST_NOTES: usize = 20_000;
pub(super) const LONGEST_LIST: usize = 60;
/// Days a habit remembers being done.
const MOST_MARKS: usize = 400;

/// A thing as it is written: what is left out stays as it was.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct ItemInput {
    pub id: Option<ItemId>,
    pub kind: Option<String>,
    pub list: Option<String>,
    pub title: Option<String>,
    pub text: Option<String>,
    /// `YYYY-MM-DD` or `YYYY-MM-DDTHH:MM`, empty for none.
    pub date: Option<String>,
    /// `YYYY-MM-DDTHH:MM` or `none`.
    pub remind: Option<String>,
    /// `daily`, `weekly`, `monthly`, `yearly` or `none`.
    pub repeat: Option<String>,
    /// Of a weekly one, 1 is Monday.
    pub weekdays: Option<Vec<u8>>,
    pub insist: Option<bool>,
    /// The bot calls whoever says so, at its time.
    pub ring: Option<bool>,
    pub everybody: Option<bool>,
    /// The fields of its kind. A null one is removed.
    pub data: Option<Map<String, Value>>,
    /// Of a task: where it stands on the board.
    pub stage: Option<Stage>,
    /// Of a task: the name of the agent who does it, or `none`.
    pub agent: Option<String>,
    /// Of a task: its steps.
    pub progress: Option<Progress>,
    /// Of a task: how urgent it is.
    pub priority: Option<Priority>,
    /// Of a new part: the task it is a part of.
    pub part_of: Option<ItemId>,
    /// Of a part: the part it waits for, or empty for none.
    pub waits_for: Option<String>,
    /// `false` takes a part a bot suggested.
    pub proposed: Option<bool>,
    /// The agent of that name, found before writing.
    #[serde(skip)]
    pub(crate) agent_id: Option<Option<AgentId>>,
    /// The one it was written from, 0 for a new thing. Absent: whatever it is.
    pub version: Option<u32>,
}

/// Who writes, where and when.
#[derive(Debug, Clone)]
pub(crate) struct Writing {
    pub(crate) sight: Sight,
    /// What the one asking divides with the house. Absent: nobody in particular asks.
    pub(crate) divides: Option<Vec<Share>>,
    pub(crate) zone: TimeZone,
    pub(crate) zone_name: String,
    pub(crate) now: i64,
    /// A person, or the name of an agent.
    pub(crate) by: String,
    pub(crate) conversation_id: Option<ConversationId>,
}

fn refused(why: impl Into<String>) -> StoreError {
    StoreError::Refused(why.into())
}

impl Writing {
    fn today(&self) -> Option<Date> {
        schedule::local(&self.zone, self.now).map(|now| now.date())
    }

    pub(crate) fn author(&self) -> Author {
        Author {
            by: self.by.clone(),
            conversation_id: self.conversation_id.clone(),
        }
    }

    /// What `input` makes of `before`, absent for a new thing, which is then called `id`.
    pub(crate) fn apply(
        &self,
        input: &ItemInput,
        id: &ItemId,
        before: Option<Item>,
    ) -> Result<Item, StoreError> {
        // A thing that is not there is made under a name of the writer only when they say it is new.
        if before.is_none() && input.id.is_some() && input.version != Some(0) {
            return Err(StoreError::NotFound("item"));
        }
        if input
            .version
            .is_some_and(|version| version != before.as_ref().map_or(0, |item| item.version))
        {
            return Err(StoreError::Changed);
        }
        let is_new = before.is_none();
        let kind = self.kind_of(input, before.as_ref())?;
        let mut item = match &before {
            Some(before) => before.clone(),
            None => self.blank(kind, id),
        };
        if let Some(title) = &input.title {
            item.title = title.trim().to_owned();
        }
        if !(1..=LONGEST_TITLE).contains(&item.title.chars().count()) {
            return Err(refused("a thing needs a short title"));
        }
        if let Some(text) = &input.text {
            item.text = text.clone();
        }
        if let Some(list) = &input.list {
            item.list = list.trim().to_owned();
        }
        if item.text.len() > LONGEST_NOTES || item.list.chars().count() > LONGEST_LIST {
            return Err(refused("the text is too long"));
        }
        fill(kind, &mut item.data, input.data.as_ref())?;
        item.owner = match input.everybody {
            Some(true) => None,
            Some(false) => Some(self.asker()?),
            None if is_new && !self.of_the_house(kind) => Some(self.asker()?),
            None => item.owner,
        };
        item.insist = input.insist.unwrap_or(item.insist);
        if let Some(ring) = input.ring {
            item.ring = ring.then(|| self.asker()).transpose()?;
        }
        card(kind, input, &mut item)?;
        self.part(input, is_new, &mut item)?;
        self.date(kind, input, before.as_ref(), &mut item)?;
        self.repeat(kind, input, before.as_ref(), &mut item)?;
        self.reminder(kind, input, before.as_ref(), &mut item)?;
        Ok(item)
    }

    /// What makes a task a part of another. What a bot writes as a part is only suggested, until
    /// the person takes it.
    fn part(&self, input: &ItemInput, is_new: bool, item: &mut Item) -> Result<(), StoreError> {
        if let Some(task) = &input.part_of {
            if !is_new {
                return Err(refused("a part stays where it was made"));
            }
            item.parent = Some(task.clone());
            item.proposed = self.conversation_id.is_some();
        }
        if let Some(waits_for) = &input.waits_for {
            item.waits_for = (!waits_for.is_empty())
                .then(|| waits_for.parse())
                .transpose()
                .map_err(|_| refused("waits_for is the id of a part"))?;
        }
        if input.proposed == Some(false) && self.conversation_id.is_none() {
            item.proposed = false;
        }
        Ok(())
    }

    /// Whether a new thing of this kind is everybody's when nothing says whose it is.
    fn of_the_house(&self, kind: &Kind) -> bool {
        match (&self.divides, Share::of(kind.name)) {
            // What of a calendar is of the house is only what is marked so.
            (Some(divides), Some(share)) if share != Share::Calendar => divides.contains(&share),
            _ => kind.shared,
        }
    }

    /// Who a thing of one person's own is for. When nobody in particular asked, it is nobody's to
    /// keep private, and saying it is everybody's is for whoever writes.
    fn asker(&self) -> Result<PersonId, StoreError> {
        self.sight.clone().ok_or_else(|| {
            refused(
                "more than one person is speaking, so it cannot be anyone's: set everybody, or \
                 ask again one at a time",
            )
        })
    }

    fn kind_of(
        &self,
        input: &ItemInput,
        before: Option<&Item>,
    ) -> Result<&'static Kind, StoreError> {
        let name = match (before, &input.kind) {
            (Some(before), Some(kind)) if before.kind != *kind => {
                return Err(refused("the kind of a thing does not change"));
            }
            (Some(before), _) => &before.kind,
            (None, Some(kind)) => kind,
            (None, None) => return Err(refused("a new thing needs a kind")),
        };
        kinds::of(name).map_err(refused)
    }

    fn blank(&self, kind: &Kind, id: &ItemId) -> Item {
        Item {
            id: id.clone(),
            kind: kind.name.to_owned(),
            owner: None,
            list: String::new(),
            title: String::new(),
            text: String::new(),
            data: Map::new(),
            day: None,
            due_at: None,
            zone: self.zone_name.clone(),
            repeat: None,
            remind_at: None,
            insist: false,
            done_at: None,
            version: 0,
            made_by: self.by.clone(),
            conversation_id: self.conversation_id.clone(),
            created_at: self.now,
            changed_at: self.now,
            stage: kind.staged.then_some(Stage::Todo),
            agent_id: None,
            position: None,
            progress: None,
            reason: None,
            priority: Priority::default(),
            parent: None,
            waits_for: None,
            proposed: false,
            ring: None,
        }
    }

    /// The date said, or the one its kind takes from its fields.
    fn date(
        &self,
        kind: &Kind,
        input: &ItemInput,
        before: Option<&Item>,
        item: &mut Item,
    ) -> Result<(), StoreError> {
        if let Some(date) = &input.date {
            let (day, due_at) = match date.as_str() {
                "" => (None, None),
                date => {
                    let (day, due_at) = schedule::typed(&self.zone, date)
                        .ok_or_else(|| refused("a date is YYYY-MM-DD or YYYY-MM-DDTHH:MM"))?;
                    (Some(day.to_string()), due_at)
                }
            };
            (item.day, item.due_at) = (day, due_at);
            item.zone.clone_from(&self.zone_name);
            return Ok(());
        }
        // Only when the field it comes from was just written.
        let changed = |name: &str| {
            item.data
                .get(name)
                .filter(|value| before.is_none_or(|before| before.data.get(name) != Some(*value)))
                .and_then(Value::as_str)
                .and_then(schedule::date)
        };
        let day = match kind.dated {
            Dated::By(name) => changed(name),
            Dated::Birthday(name) => changed(name).and_then(|born| self.anniversary(born, item)),
            Dated::Today if before.is_none() => self.today(),
            Dated::Today | Dated::No => None,
        };
        if let Some(day) = day {
            (item.day, item.due_at) = (Some(day.to_string()), None);
            item.zone.clone_from(&self.zone_name);
        }
        let changed =
            |name: &str| before.is_none_or(|before| before.data.get(name) != item.data.get(name));
        if item.data.contains_key("times") && (changed("times") || changed("until")) {
            self.first_dose(item)?;
        }
        Ok(())
    }

    /// The next time a birth date comes round, which then comes every year.
    fn anniversary(&self, born: Date, item: &mut Item) -> Option<Date> {
        let yearly = Repeat {
            every: Period::Year,
            weekdays: Vec::new(),
            month_day: u8::try_from(born.day()).ok(),
            month: u8::try_from(born.month()).ok(),
            times: Vec::new(),
            until: None,
        };
        let yesterday = self.today()?.checked_sub(1.day()).ok()?.to_string();
        let next = schedule::following(&self.zone, &yearly, &yesterday, None)?.0;
        item.repeat = Some(yearly);
        schedule::date(&next)
    }

    /// The first of the times of the day still to come. Past its last day a medicine is done, and on
    /// it, with every time gone by, it is kept until the day ends.
    fn first_dose(&self, item: &mut Item) -> Result<(), StoreError> {
        let times: Vec<String> = item
            .data
            .get("times")
            .and_then(|times| serde_json::from_value(times.clone()).ok())
            .unwrap_or_default();
        let until = item
            .data
            .get("until")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let daily = Repeat {
            every: Period::Day,
            weekdays: Vec::new(),
            month_day: None,
            month: None,
            times,
            until: until.clone(),
        };
        let today = self
            .today()
            .map(|today| today.to_string())
            .ok_or_else(|| refused("the day of today is not known"))?;
        // From this instant of today on.
        let next = schedule::following(&self.zone, &daily, &today, Some(self.now));
        let ended = next.is_none() && until.is_some_and(|until| until < today);
        (item.day, item.due_at) = match next {
            Some((day, due_at)) => (Some(day), due_at),
            None => (Some(today), None),
        };
        item.done_at = ended.then_some(self.now);
        item.zone.clone_from(&self.zone_name);
        item.repeat = Some(daily);
        Ok(())
    }

    fn repeat(
        &self,
        kind: &Kind,
        input: &ItemInput,
        before: Option<&Item>,
        item: &mut Item,
    ) -> Result<(), StoreError> {
        let moved =
            before.is_none_or(|before| (&before.day, before.due_at) != (&item.day, item.due_at));
        let every = match input.repeat.as_deref() {
            Some("none") => {
                item.repeat = None;
                return Ok(());
            }
            Some("daily") => Some(Period::Day),
            Some("weekly") => Some(Period::Week),
            Some("monthly") => Some(Period::Month),
            Some("yearly") => Some(Period::Year),
            Some(_) => return Err(refused("repeat is daily, weekly, monthly, yearly or none")),
            // A subscription says how often it is paid.
            None if before.is_none() && item.repeat.is_none() && item.day.is_some() => {
                match item.data.get("every").and_then(Value::as_str) {
                    Some("month") => Some(Period::Month),
                    Some("year") => Some(Period::Year),
                    _ => None,
                }
            }
            // Moved to another day, it repeats from that one.
            None if input.date.is_some() && moved || input.weekdays.is_some() => {
                item.repeat.as_ref().map(|repeat| repeat.every)
            }
            None => None,
        };
        let Some(every) = every else {
            if item.day.is_none() {
                item.repeat = None;
            }
            return Ok(());
        };
        let day = item
            .day
            .as_deref()
            .and_then(schedule::date)
            .ok_or_else(|| refused("a thing that repeats needs a date"))?;
        let weekdays = match (every, &input.weekdays) {
            (Period::Week, Some(days)) if !days.is_empty() => days.clone(),
            (Period::Week, _) => u8::try_from(day.weekday().to_monday_one_offset())
                .into_iter()
                .collect(),
            _ => Vec::new(),
        };
        if weekdays.iter().any(|day| !(1..=7).contains(day)) {
            return Err(refused("weekdays go from 1, Monday, to 7"));
        }
        let by_date = matches!(every, Period::Month | Period::Year);
        let times = match item
            .data
            .get("times")
            .filter(|_| kind.field("times").is_some())
        {
            Some(times) => serde_json::from_value(times.clone()).unwrap_or_default(),
            None => item
                .due_at
                .and_then(|due_at| schedule::local(&self.zone, due_at))
                .map(|local| local.strftime("%H:%M").to_string())
                .into_iter()
                .collect(),
        };
        item.repeat = Some(Repeat {
            every,
            weekdays,
            month_day: by_date.then(|| u8::try_from(day.day()).ok()).flatten(),
            month: (every == Period::Year)
                .then(|| u8::try_from(day.month()).ok())
                .flatten(),
            times,
            until: item
                .data
                .get("until")
                .and_then(Value::as_str)
                .map(str::to_owned),
        });
        Ok(())
    }

    fn reminder(
        &self,
        kind: &Kind,
        input: &ItemInput,
        before: Option<&Item>,
        item: &mut Item,
    ) -> Result<(), StoreError> {
        match input.remind.as_deref() {
            Some("none") => item.remind_at = None,
            Some(text) => {
                let at = schedule::typed(&self.zone, text).and_then(|(_, at)| at);
                item.remind_at =
                    Some(at.ok_or_else(|| refused("remind is YYYY-MM-DDTHH:MM or none"))?);
            }
            None => {
                let moved = before.is_none_or(|before| {
                    (&before.day, before.due_at, &before.repeat)
                        != (&item.day, item.due_at, &item.repeat)
                });
                if moved {
                    item.remind_at = self.planned(kind, item);
                }
            }
        }
        if item.done_at.is_some() {
            item.remind_at = None;
        }
        Ok(())
    }

    /// When a thing is told because of its date, as its kind warns.
    fn planned(&self, kind: &Kind, item: &Item) -> Option<i64> {
        // With no time left on its last day, a medicine only waits for the day to end.
        if kind.name == MEDICINE && item.due_at.is_none() {
            return item
                .data
                .get("until")
                .and_then(Value::as_str)
                .and_then(|until| schedule::end_of(&self.zone, until));
        }
        let (day, warns) = item.day.as_deref().zip(kind.warns)?;
        schedule::first_reminder(&self.zone, day, item.due_at, warns, self.now)
    }

    /// Marks a thing done or not. One that repeats goes on to its next time.
    pub(crate) fn done(&self, item: Item, done: bool) -> Result<Item, StoreError> {
        self.mark(item, done, None)
    }

    /// The same, `time` saying which dose of the day is meant by a thing that has more than one.
    pub(crate) fn mark(
        &self,
        mut item: Item,
        done: bool,
        time: Option<&str>,
    ) -> Result<Item, StoreError> {
        let kind = kinds::of(&item.kind).map_err(refused)?;
        let today = self
            .today()
            .map(|today| today.to_string())
            .unwrap_or_default();
        if kind.marks {
            let dosed = kind.field("times").is_some();
            // The dose the thing stands on, which is what a button of its reminder means.
            let standing = dosed
                .then(|| dose_of(&item, item.day.as_deref(), item.due_at))
                .flatten();
            let mark = match time {
                Some(time) if dosed => format!("{today} {time}"),
                _ => standing.clone().unwrap_or_else(|| today.clone()),
            };
            let mut marks: Vec<Value> = item
                .data
                .get(MARKS)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let marked = marks.iter().any(|one| one.as_str() == Some(&mark));
            marks.retain(|one| one.as_str() != Some(&mark));
            if done {
                marks.push(json!(mark));
                marks.drain(..marks.len().saturating_sub(MOST_MARKS));
            }
            item.data.insert(MARKS.to_owned(), Value::Array(marks));
            // A dose taken ahead or late leaves the clock where it is.
            if done && !marked && (!dosed || standing.as_ref() == Some(&mark)) {
                self.move_on(kind, &mut item, &today);
            } else if !done && marked && dosed {
                self.step_back(kind, &mut item, &mark);
            }
        } else if item.repeat.is_some() && done {
            self.move_on(kind, &mut item, &today);
        } else if item.repeat.is_some() {
            return Err(refused("this one repeats: take it back with things_undo"));
        } else if done {
            item.done_at = item.done_at.or(Some(self.now));
            item.remind_at = None;
        } else if item.done_at.take().is_some() {
            item.remind_at = self.planned(kind, &item);
        }
        Ok(item)
    }

    /// Stands a medicine on the dose of `mark` again when it is taken back before its hour, so
    /// that it is told.
    fn step_back(&self, kind: &Kind, item: &mut Item, mark: &str) {
        let typed = schedule::typed(&self.zone, &mark.replace(' ', "T"));
        let Some((day, Some(at))) = typed else {
            return;
        };
        let passed_over = item.done_at.is_some() || item.due_at.is_none_or(|due_at| at < due_at);
        if at > self.now && passed_over {
            (item.day, item.due_at, item.done_at) = (Some(day.to_string()), Some(at), None);
            item.remind_at = self.planned(kind, item);
        }
    }

    /// Moves a thing that repeats to its next time, which is not before today. Past its last one it
    /// is done.
    fn move_on(&self, kind: &Kind, item: &mut Item, today: &str) {
        let (Some(repeat), Some(mut day)) = (item.repeat.clone(), item.day.clone()) else {
            return;
        };
        let zone = TimeZone::get(&item.zone).unwrap_or_else(|_| self.zone.clone());
        let mut due_at = item.due_at;
        loop {
            let Some(next) = schedule::following(&zone, &repeat, &day, due_at) else {
                item.done_at = Some(self.now);
                item.remind_at = None;
                return;
            };
            (day, due_at) = next;
            if day.as_str() >= today {
                break;
            }
        }
        if item.remind_at.is_some() {
            let warns = schedule::lead(kind.warns);
            item.remind_at = schedule::first_reminder(&zone, &day, due_at, warns, self.now);
        }
        (item.day, item.due_at) = (Some(day), due_at);
    }

    /// Puts off the reminder of a thing: by an hour, or to tomorrow at its hour.
    pub(crate) fn put_off(&self, mut item: Item, tomorrow: bool) -> Item {
        item.remind_at = if tomorrow {
            let hour = item
                .due_at
                .and_then(|due_at| schedule::local(&self.zone, due_at))
                .map_or_else(
                    || "09:00".to_owned(),
                    |local| local.strftime("%H:%M").to_string(),
                );
            self.today()
                .and_then(|today| today.tomorrow().ok())
                .and_then(|day| schedule::typed(&self.zone, &format!("{day}T{hour}")))
                .and_then(|(_, at)| at)
        } else {
            Some(self.now + HOUR)
        };
        item
    }

    /// A thing brought back must not be told of a time that passed: it goes to the next one.
    pub(crate) fn restored(&self, item: &mut Item) {
        if item.remind_at.is_none_or(|at| at > self.now) {
            return;
        }
        let warns = kinds::of(&item.kind).map_or(0, |kind| schedule::lead(kind.warns));
        item.remind_at = item
            .day
            .as_deref()
            .and_then(|day| schedule::next_of(&self.zone, item, day, item.due_at, warns))
            .map(|(.., at)| at)
            .filter(|at| *at > self.now);
    }
}

/// The dose a medicine stands on, as its marks are written: `YYYY-MM-DD HH:MM`.
pub(super) fn dose_of(item: &Item, day: Option<&str>, due_at: Option<i64>) -> Option<String> {
    let zone = TimeZone::get(&item.zone).ok()?;
    let time = schedule::local(&zone, due_at?)?
        .strftime("%H:%M")
        .to_string();
    Some(format!("{} {time}", day?))
}

/// Whether the dose a medicine stands on was already marked as taken.
pub(super) fn taken(item: &Item, day: Option<&str>, due_at: Option<i64>) -> bool {
    let Some(dose) = dose_of(item, day, due_at) else {
        return false;
    };
    let marks = item.data.get(MARKS).and_then(Value::as_array);
    marks.is_some_and(|marks| marks.iter().any(|one| one.as_str() == Some(&dose)))
}

/// What is written of a task as a card of the board.
fn card(kind: &Kind, input: &ItemInput, item: &mut Item) -> Result<(), StoreError> {
    let said = input.stage.is_some()
        || input.agent.is_some()
        || input.progress.is_some()
        || input.priority.is_some();
    if !said {
        return Ok(());
    }
    if !kind.staged {
        return Err(refused(
            "only a task has a stage, a priority, an agent and steps",
        ));
    }
    item.stage = input.stage.or(item.stage);
    if let Some(agent) = &input.agent_id {
        item.agent_id.clone_from(agent);
    }
    item.progress = input.progress.or(item.progress);
    item.priority = input.priority.unwrap_or(item.priority);
    Ok(())
}

/// Puts the fields written over the ones there are, and checks the result.
fn fill(
    kind: &Kind,
    data: &mut Map<String, Value>,
    written: Option<&Map<String, Value>>,
) -> Result<(), StoreError> {
    for (name, value) in written.into_iter().flatten() {
        if kind.marks && name == MARKS {
            return Err(refused("marks are written by marking it done"));
        }
        if value.is_null() {
            data.remove(name);
        } else {
            data.insert(name.clone(), value.clone());
        }
    }
    kind.check(data).map_err(refused)
}
