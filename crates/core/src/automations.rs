//! When something happens, bots act. The event was noted in the change that caused it; here it
//! becomes a conversation and a run of its steps, as a flow runs, so that the queue, the
//! permissions, the limits and stopping work as they always do.

use std::sync::{Arc, atomic::Ordering};

use anarchy_store::{
    AFTER, Attachment, AttachmentId, Automation, AutomationId, AutomationPlan, BEFORE, Condition,
    ConversationId, ITEM_DUE, ITEM_LATE, ITEM_MADE, ItemFilter, MessageId, NewMessage, Opened,
    Pending, PersonId, ProjectId, Sight, StoreError, Taken, Timed, item_data,
};
use jiff::{ToSpan, civil::Date, tz::TimeZone};
use serde_json::{Map, Value};

use crate::{
    Core, CoreError, Event, Inner, items::schedule, log, named, notices::Happened, now,
    routines::with_data, triggers::Trigger,
};

const LONGEST_CONDITION: usize = 500;
const LONGEST_FIELD: usize = 120;
/// Hours after its time at which a thing is late, when an automation does not say.
const LATE_AFTER: i64 = 1;
/// The hour at which a thing with a date and no hour is due.
const MORNING: i8 = 9;
const HOUR: i64 = 60 * 60 * 1000;
/// Of what an event carries, what is for the server and not for the bot to read.
const INTERNAL: [&str; 3] = ["item", "bot", "file"];

impl Core {
    /// The automations of whom the sight is of. Whoever only reads has none.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn automations(&self, sight: Sight) -> Result<Vec<Automation>, CoreError> {
        match sight {
            Some(person) => Ok(self.inner.store.automations(person).await?),
            None => Ok(Vec::new()),
        }
    }

    /// Creates an automation of a person, or changes one of theirs.
    ///
    /// # Errors
    ///
    /// Fails when the plan is not valid, or it is of someone else.
    pub async fn save_automation(
        &self,
        project_id: ProjectId,
        plan: AutomationPlan,
        by: PersonId,
    ) -> Result<(), CoreError> {
        let plan = self.inner.checked_automation(plan).await?;
        self.inner
            .store
            .save_automation(plan, project_id, by, None, now())
            .await?;
        self.inner.automations_changed();
        Ok(())
    }

    /// Turns an automation on or off. Turning on is how a proposal is accepted.
    ///
    /// # Errors
    ///
    /// Fails when the person has no such automation.
    pub async fn set_automation(
        &self,
        by: PersonId,
        id: AutomationId,
        on: bool,
    ) -> Result<(), CoreError> {
        self.inner.store.set_automation(by, id, on, now()).await?;
        self.inner.automations_changed();
        // One turned on may have taken the place of a routine.
        if on {
            self.inner.tell(Event::Routines);
        }
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when the database cannot be written.
    pub async fn remove_automation(&self, by: PersonId, id: AutomationId) -> Result<(), CoreError> {
        self.inner.store.remove_automation(by, id).await?;
        self.inner.automations_changed();
        Ok(())
    }

    /// Runs a plan, saved or not, on the last event of its kind, or on an example: a bot that can
    /// only read says what it would do.
    ///
    /// # Errors
    ///
    /// Fails when the plan is not valid.
    pub async fn test_automation(
        &self,
        project_id: ProjectId,
        by: PersonId,
        plan: AutomationPlan,
        conversation_id: ConversationId,
    ) -> Result<(), CoreError> {
        let inner = &self.inner;
        let mut plan = inner.checked_automation(plan).await?;
        for step in &mut plan.steps {
            step.wait = false;
        }
        let data = inner.event_to_test(&by, &plan).await?;
        let opened = inner
            .opened(project_id, by, plan, conversation_id.clone(), &data)
            .await?;
        let order = inner.order.lock().await;
        let message = opened.message.clone();
        let name = opened.plan.name.clone();
        let team = inner.store.test_automation(opened).await?;
        inner.tell_message(&conversation_id, message, (None, Some(name)), Some(team));
        drop(order);
        inner.after_step(&conversation_id).await;
        inner.follow_up(&conversation_id).await;
        Ok(())
    }

    /// Does what the automations have to do by a time. The server does it by itself.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read or written.
    pub async fn run_automations(&self, at: i64) -> Result<(), CoreError> {
        self.inner.run_automations(at).await
    }
}

impl Inner {
    /// Tells the pages, and lets the clock see what there is to fire.
    pub(crate) fn automations_changed(&self) {
        self.rescheduled.notify_one();
        self.tell(Event::Automations);
    }

    /// When the clock has something to do for the automations.
    pub(crate) async fn next_automation_at(&self) -> Result<Option<i64>, CoreError> {
        let (waiting, timed) = self.store.automation_clock().await?;
        if waiting {
            return Ok(Some(0));
        }
        if !timed {
            return Ok(None);
        }
        let through = self.noted_through.load(Ordering::Relaxed);
        let request = self.store.next_wait(through).await?;
        let items = self.store.timed_items().await?;
        let item = items.iter().filter_map(time_of).filter(|at| *at > through);
        let event = self.next_event_soon(through).await?;
        Ok(request.into_iter().chain(item).chain(event).min())
    }

    pub(crate) async fn run_automations(self: &Arc<Self>, at: i64) -> Result<(), CoreError> {
        let (_, timed) = self.store.automation_clock().await?;
        if timed {
            self.note_times(at).await?;
        }
        for pending in self.store.pending_events().await? {
            let seq = pending.seq;
            if let Err(error) = self.fire_automation(pending).await {
                log("could not run an automation", &error);
                self.store.fail_event(seq).await?;
                self.tell(Event::Automations);
            }
        }
        for conversation_id in self.store.skipped_conversations().await? {
            self.remove_conversation(conversation_id).await?;
            self.tell(Event::Automations);
        }
        Ok(())
    }

    /// Notes what only time brings: a thing that is due or late, a request that waits and an
    /// event about to start.
    async fn note_times(&self, at: i64) -> Result<(), CoreError> {
        self.store.note_waits(at).await?;
        for timed in self.store.timed_items().await? {
            let due = time_of(&timed).is_some_and(|time| time <= at && time >= timed.since);
            if !due {
                continue;
            }
            let item = &timed.item;
            let stamp = item
                .due_at
                .map(|due_at| due_at.to_string())
                .or_else(|| item.day.clone())
                .unwrap_or_default();
            let key = format!("{}:{stamp}", item.id);
            self.store
                .note_for(
                    timed.id,
                    item.conversation_id.clone(),
                    Some(key),
                    item_data(item),
                    at,
                )
                .await?;
        }
        self.note_events_soon(at).await?;
        self.noted_through.fetch_max(at, Ordering::Relaxed);
        Ok(())
    }

    async fn fire_automation(&self, pending: Pending) -> Result<(), CoreError> {
        let Pending {
            seq,
            automation,
            data,
        } = pending;
        let Automation {
            plan,
            project_id,
            person_id,
            ..
        } = automation;
        let (id, name) = (plan.id.clone(), plan.name.clone());
        // Collected first: a mapping held over the wait is one the compiler cannot prove sendable.
        let agents: Vec<_> = plan.steps.iter().map(|step| &step.agent_id).collect();
        if let Some(reason) = self.gone(agents, &project_id).await? {
            self.store.turn_off_automation(id, reason).await?;
            self.automation_off(name, false, person_id);
            return Ok(());
        }
        let conversation_id = ConversationId::random();
        let owner = person_id.clone();
        let opened = self
            .opened(project_id, person_id, plan, conversation_id.clone(), &data)
            .await?;
        let message = opened.message.clone();
        let order = self.order.lock().await;
        match self.store.fire_automation(seq, opened).await? {
            Taken::Started(team) => {
                self.tell_message(&conversation_id, message, (None, Some(name)), Some(team));
                drop(order);
                self.after_step(&conversation_id).await;
                self.follow_up(&conversation_id).await;
                self.tell(Event::Automations);
            }
            Taken::Gone => {}
            Taken::TooOften => {
                drop(order);
                self.automation_off(name, true, owner);
            }
        }
        Ok(())
    }

    fn automation_off(&self, name: String, too_often: bool, person: PersonId) {
        self.tell(Event::Automations);
        self.notices.happened(Happened::AutomationOff {
            name,
            too_often,
            person,
        });
    }

    /// A run about to begin: its message, and a copy of the file the event is about.
    async fn opened(
        &self,
        project_id: ProjectId,
        person_id: PersonId,
        plan: AutomationPlan,
        conversation_id: ConversationId,
        data: &Map<String, Value>,
    ) -> Result<Opened, CoreError> {
        let attachment = match data.get("file").and_then(Value::as_str) {
            Some(file) => self.copy_file(file, &conversation_id).await?,
            None => None,
        };
        let message = NewMessage {
            id: MessageId::random(),
            at: now(),
            text: told(&plan.name, data),
            answered: None,
            by: (!person_id.is_owner()).then(|| person_id.clone()),
            quotes: Vec::new(),
            uses: Vec::new(),
        };
        Ok(Opened {
            project_id,
            person_id,
            plan,
            conversation_id,
            message,
            attachment,
        })
    }

    /// The file of an event, in the conversation of the run. One removed meanwhile is left out.
    async fn copy_file(
        &self,
        file: &str,
        to: &ConversationId,
    ) -> Result<Option<Attachment>, CoreError> {
        let Ok(id) = file.parse::<AttachmentId>() else {
            return Ok(None);
        };
        let (from, attachment) = match self.store.attachment(id).await {
            Ok(found) => found,
            Err(StoreError::NotFound(_)) => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        let copy = Attachment {
            id: AttachmentId::random(),
            ..attachment.clone()
        };
        self.files.copy((&from, &attachment), (to, &copy)).await?;
        Ok(Some(copy))
    }

    /// What a test runs on: the last such event, or else the last such thing, or an example.
    async fn event_to_test(
        &self,
        by: &PersonId,
        plan: &AutomationPlan,
    ) -> Result<Map<String, Value>, CoreError> {
        let event = plan.event.clone();
        if let Some(data) = self.store.last_event(by.clone(), event.clone()).await? {
            return Ok(data);
        }
        if [ITEM_MADE, ITEM_DUE, ITEM_LATE].contains(&event.as_str()) {
            let filter = ItemFilter {
                kind: plan.with.get("kind").cloned(),
                list: plan.with.get("list").cloned(),
                limit: 1,
                ..ItemFilter::default()
            };
            let found = self.store.items(Some(by.clone()), filter).await?;
            if let Some(item) = found.first() {
                return Ok(item_data(item));
            }
        }
        Ok(Trigger::of(&event)
            .map(Trigger::example)
            .unwrap_or_default())
    }

    /// The plan as it is kept.
    pub(crate) async fn checked_automation(
        &self,
        mut plan: AutomationPlan,
    ) -> Result<AutomationPlan, CoreError> {
        checked_event(&mut plan)?;
        self.check_steps(&mut plan.steps).await?;
        Ok(plan)
    }
}

/// Everything of a plan but its steps, whose bots may not be there yet.
pub(crate) fn checked_event(plan: &mut AutomationPlan) -> Result<(), CoreError> {
    plan.name = named(&plan.name)?;
    let trigger =
        Trigger::of(&plan.event).ok_or(CoreError::Invalid("nothing is set off by this"))?;
    plan.with.retain(|_, value| {
        *value = value.trim().to_owned();
        !value.is_empty()
    });
    for (name, value) in &plan.with {
        if !trigger.fields.contains(&name.as_str()) || value.len() > LONGEST_FIELD {
            return Err(CoreError::Invalid("this event does not carry that"));
        }
        if [AFTER, BEFORE].contains(&name.as_str()) && value.parse::<u32>().is_err() {
            return Err(CoreError::Invalid("say how long with a number"));
        }
    }
    match &mut plan.only_if {
        Some(Condition::Sentence { text }) => {
            *text = text.split_whitespace().collect::<Vec<_>>().join(" ");
            if text.is_empty() || text.len() > LONGEST_CONDITION {
                return Err(CoreError::Invalid("say what has to be so, in fewer words"));
            }
        }
        Some(Condition::Compare { field, value, .. })
            if field.is_empty() || value.len() > LONGEST_FIELD =>
        {
            return Err(CoreError::Invalid("this comparison cannot be used"));
        }
        Some(Condition::Compare { .. }) => {}
        None => {}
    }
    Ok(())
}

/// What the event brought, as the message that opens the run: the name, then the data marked as
/// what came from outside.
fn told(name: &str, data: &Map<String, Value>) -> String {
    let lines: Vec<_> = data
        .iter()
        .filter(|(field, _)| !INTERNAL.contains(&field.as_str()))
        .map(|(field, value)| match value {
            Value::String(text) => format!("{field}: {text}"),
            other => format!("{field}: {other}"),
        })
        .collect();
    with_data(name, lines.join("\n").as_bytes())
}

/// When a thing is due, or late, for an automation that listens for it.
fn time_of(timed: &Timed) -> Option<i64> {
    let item = &timed.item;
    let zone = TimeZone::get(&item.zone).unwrap_or_else(|_| TimeZone::system());
    let day: Date = item.day.as_deref()?.parse().ok()?;
    let at = |date: Date, hour| schedule::instant(&zone, date.at(hour, 0, 0, 0));
    if timed.event != ITEM_LATE {
        return item.due_at.or_else(|| at(day, MORNING));
    }
    let after = timed.with.get(AFTER);
    let after = after.and_then(|after| after.parse().ok());
    let passed = match item.due_at {
        Some(due_at) => Some(due_at),
        // A day is over at the start of the next one.
        None => at(day.checked_add(1.day()).ok()?, 0),
    };
    passed.map(|passed| passed.saturating_add(after.unwrap_or(LATE_AFTER).saturating_mul(HOUR)))
}
