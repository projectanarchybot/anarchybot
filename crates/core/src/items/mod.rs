//! The things of the assistant: tasks, bills, medicines and the rest. One table holds them all,
//! and everyone sees their own and everybody's, on the page and through the tools alike.

pub(crate) mod change;
pub(crate) mod clock;
pub(crate) mod kinds;
pub(crate) mod schedule;
pub(crate) mod tools;
mod views;

use anarchy_store::{
    AgentId, ConversationId, Item, ItemChange, ItemFilter, ItemId, MessageId, NewMessage, PersonId,
    ProjectId, Quiet, Sealed, Sight, Stage, Start, StoreError, Undo, Undone,
};
use std::{
    slice,
    sync::{Arc, PoisonError},
};

use jiff::tz::TimeZone;
use serde_json::{Map, Value, json};

use crate::{
    Core, CoreError, Event, Inner,
    day::zone_named,
    items::{
        change::Writing,
        kinds::{Kind, Type},
    },
    now, title,
    vault::{Secret, from_hex, hex},
};

pub use change::ItemInput;
pub(crate) use clock::keep_time;

/// Things in a page of the screen.
const PAGE: u32 = 100;

impl Core {
    /// The things the sight reaches that pass the filter, a page at a time.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn items(
        &self,
        sight: Sight,
        mut filter: ItemFilter,
        page: u32,
    ) -> Result<Vec<Item>, CoreError> {
        filter.limit = PAGE;
        filter.offset = page.saturating_mul(PAGE);
        let items = self.inner.store.items(sight, filter).await?;
        Ok(items.into_iter().map(masked).collect())
    }

    /// Makes a thing of the person, or changes one they reach.
    ///
    /// # Errors
    ///
    /// Fails when what is written cannot be, or the thing changed since it was read.
    pub async fn save_item(&self, by: PersonId, input: ItemInput) -> Result<Item, CoreError> {
        let writing = self.inner.writing_of(by).await?;
        let changed = input.id.clone();
        let saved = self.inner.put_items(writing, vec![input]).await?;
        // A part added to a task under way begins at once.
        self.inner.advance_parts().await;
        let item = saved
            .into_iter()
            .next()
            .ok_or(StoreError::NotFound("item"))?;
        if let Some(changed) = changed {
            self.inner.changed_for_waiting(changed.to_string()).await;
        }
        Ok(masked(item))
    }

    /// Marks a thing done, or not done.
    ///
    /// # Errors
    ///
    /// Fails when there is no such thing.
    pub async fn finish_item(&self, by: PersonId, id: ItemId, done: bool) -> Result<(), CoreError> {
        let writing = self.inner.writing_of(by).await?;
        self.inner
            .finish_items(writing, vec![id.clone()], done)
            .await?;
        self.inner.advance_parts().await;
        if done {
            self.inner.changed_for_waiting(id.to_string()).await;
        }
        Ok(())
    }

    /// Marks the dose of a medicine of this hour (`HH:MM`) as taken today, or not taken.
    ///
    /// # Errors
    ///
    /// Fails when there is no such medicine or hour.
    pub async fn finish_dose(
        &self,
        by: PersonId,
        id: ItemId,
        time: String,
        done: bool,
    ) -> Result<(), CoreError> {
        if !schedule::is_time(&time) {
            return Err(CoreError::Invalid("an hour is HH:MM"));
        }
        let writing = self.inner.writing_of(by).await?;
        let (sight, author, at) = (writing.sight.clone(), writing.author(), writing.now);
        self.inner
            .store
            .change_items(sight, vec![id], author, at, move |_, before| {
                before
                    .map(|item| writing.mark(item, done, Some(&time)))
                    .transpose()
            })
            .await?;
        self.inner.items_changed();
        Ok(())
    }

    /// # Errors
    ///
    /// Fails when there is no such thing.
    pub async fn remove_item(&self, by: PersonId, id: ItemId) -> Result<(), CoreError> {
        let writing = self.inner.writing_of(by).await?;
        self.inner.remove_items(writing, vec![id]).await
    }

    /// Puts a card in a stage, above `before` or at the end. Done is done as anywhere else. The
    /// bots that were on a card taken out of its stage, or on its parts, are stopped.
    ///
    /// # Errors
    ///
    /// Fails when there is no such task, or `before` is not in that stage.
    pub async fn move_item(
        &self,
        by: PersonId,
        id: ItemId,
        stage: Stage,
        before: Option<ItemId>,
    ) -> Result<(), CoreError> {
        let writing = self.inner.writing_of(by).await?;
        let (sight, author, at) = (writing.sight.clone(), writing.author(), writing.now);
        let busy = self.inner.at_work(&sight, slice::from_ref(&id)).await?;
        self.inner
            .store
            .move_item(sight, id.clone(), before, author, at, move |mut item| {
                if item.stage.is_none() {
                    return Err(StoreError::Refused("only a task is moved".to_owned()));
                }
                if stage == Stage::Done && item.stage != Some(Stage::Done) {
                    return writing.done(item, true);
                }
                item.stage = Some(stage);
                Ok(item)
            })
            .await?;
        self.inner.stop_left(busy, &[id]).await?;
        self.inner.advance_parts().await;
        self.inner.items_changed();
        Ok(())
    }

    /// Gives a task to its agent, in a conversation of the project made for it, as a routine
    /// runs one. A task done in parts has its parts set going.
    ///
    /// # Errors
    ///
    /// Fails when there is no such task, nobody is free to take it or it is already being done.
    pub async fn start_item(
        &self,
        project_id: ProjectId,
        by: PersonId,
        id: ItemId,
    ) -> Result<(), CoreError> {
        if !self.begin_item(project_id, by, id).await? {
            self.inner.advance_parts().await;
        }
        Ok(())
    }

    /// Gives one task or part to its bot. `false` for a task done in parts, which the caller
    /// begins.
    pub(crate) async fn begin_item(
        &self,
        project_id: ProjectId,
        by: PersonId,
        id: ItemId,
    ) -> Result<bool, CoreError> {
        let inner = &self.inner;
        let sight = Some(by.clone());
        let item = inner.store.item(sight.clone(), id.clone()).await?;
        let message = NewMessage {
            id: MessageId::random(),
            at: now(),
            text: format!("{}\n\n{}", item.title, item.text)
                .trim_end()
                .to_owned(),
            answered: None,
            by: (!by.is_owner()).then_some(by),
            quotes: Vec::new(),
            uses: Vec::new(),
        };
        let conversation_id = ConversationId::random();
        let start = Start {
            id,
            project_id,
            conversation_id: conversation_id.clone(),
            title: title(&message.text),
            message: message.clone(),
        };
        let order = inner.order.lock().await;
        let Some(agent) = inner.store.start_item(sight, start).await? else {
            drop(order);
            inner.items_changed();
            return Ok(false);
        };
        inner.tell_message(&conversation_id, message, (None, None), Some(vec![agent]));
        drop(order);
        inner.follow_up(&conversation_id).await;
        inner.items_changed();
        Ok(true)
    }

    /// Takes back the latest change of a thing.
    ///
    /// # Errors
    ///
    /// Fails when there is nothing of the person to take back.
    pub async fn undo_item(&self, by: PersonId, id: ItemId) -> Result<(), CoreError> {
        let writing = self.inner.writing_of(by).await?;
        self.inner.undo(writing, Undo::Item(id)).await?;
        Ok(())
    }

    /// The changes of a thing, the latest first.
    ///
    /// # Errors
    ///
    /// Fails when there is no such thing.
    pub async fn item_history(
        &self,
        sight: Sight,
        id: ItemId,
    ) -> Result<Vec<ItemChange>, CoreError> {
        let mut changes = self.inner.store.item_history(sight, id).await?;
        for change in &mut changes {
            change.before = change.before.take().map(masked);
        }
        Ok(changes)
    }

    /// What a sealed field of a thing holds, asked for on purpose.
    ///
    /// # Errors
    ///
    /// Fails when there is no such thing or field, or there is no vault.
    pub async fn reveal_item_field(
        &self,
        sight: Sight,
        id: ItemId,
        field: &str,
    ) -> Result<Secret, CoreError> {
        let item = self.inner.store.item(sight, id.clone()).await?;
        let sealed = item
            .data
            .get(field)
            .and_then(sealed)
            .ok_or(StoreError::NotFound("field"))?;
        let vault = self.inner.accounts.vault()?;
        vault.unseal(&vault_id(&id, field), &sealed)
    }

    /// Another number whenever a card changed stage, whatever moved it.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn board_rev(&self) -> Result<u32, CoreError> {
        Ok(self.inner.store.board_rev().await?)
    }

    /// When the person does not want to be disturbed.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be read.
    pub async fn quiet(&self, person: PersonId) -> Result<Option<Quiet>, CoreError> {
        Ok(self.inner.store.person_time(person).await?.quiet)
    }

    /// Sets the quiet hours of the person, or ends them when no day is left.
    ///
    /// # Errors
    ///
    /// Fails when the hours, the days or the time zone cannot be used.
    pub async fn set_quiet(&self, person: PersonId, mut quiet: Quiet) -> Result<(), CoreError> {
        quiet.days.sort_unstable();
        quiet.days.dedup();
        let possible = schedule::is_time(&quiet.from)
            && schedule::is_time(&quiet.to)
            && quiet.from != quiet.to
            && quiet.days.iter().all(|day| (1..=7).contains(day))
            && TimeZone::get(&quiet.zone).is_ok();
        if !possible {
            return Err(CoreError::Invalid("these quiet hours cannot be used"));
        }
        let quiet = Some(quiet).filter(|quiet| !quiet.days.is_empty());
        self.inner.store.set_quiet(person.clone(), quiet).await?;
        // What the old hours held is looked at again.
        self.inner.store.release_held(person, now()).await?;
        self.inner.rescheduled.notify_one();
        Ok(())
    }

    /// Notes the time zone the person is in, as their browser says it.
    ///
    /// # Errors
    ///
    /// Fails when there is no such zone, or the database cannot be written.
    pub async fn set_zone(&self, person: PersonId, zone: String) -> Result<(), CoreError> {
        if TimeZone::get(&zone).is_err() {
            return Err(CoreError::Invalid("there is no such time zone"));
        }
        Ok(self.inner.store.set_zone(person, zone).await?)
    }
}

impl Inner {
    /// What the history of a thing calls a person.
    fn name_of(&self, person: &PersonId) -> String {
        let names = self.people.read().unwrap_or_else(PoisonError::into_inner);
        let found = names.iter().find(|one| one.id == *person);
        found.map_or_else(|| person.to_string(), |one| one.name.clone())
    }

    /// A button of a reminder, pressed by the person: it holds only while the thing still is at the
    /// time it told of.
    pub(crate) async fn press_item(
        &self,
        by: PersonId,
        id: ItemId,
        stamp: String,
        answer: Pressed,
    ) -> Result<(), CoreError> {
        let writing = self.writing_of(by).await?;
        let (sight, author, at) = (writing.sight.clone(), writing.author(), writing.now);
        self.store
            .change_items(sight, vec![id], author, at, move |_, before| {
                let Some(item) = before.filter(|item| stamp_of(item) == stamp) else {
                    return Err(StoreError::Changed);
                };
                match answer {
                    Pressed::Done => writing.done(item, true),
                    Pressed::InAnHour => Ok(writing.put_off(item, false)),
                    Pressed::Tomorrow => Ok(writing.put_off(item, true)),
                }
                .map(Some)
            })
            .await?;
        self.items_changed();
        Ok(())
    }

    /// The zone a person reads times in, or the one of this computer.
    pub(crate) async fn zone_of(&self, sight: Sight) -> Result<(TimeZone, String), StoreError> {
        let person = sight.unwrap_or_else(PersonId::owner);
        let kept = self.store.person_time(person).await?.zone;
        Ok(zone_named(kept))
    }

    /// What a person writes from the screen or the chat.
    pub(crate) async fn writing_of(&self, person: PersonId) -> Result<Writing, StoreError> {
        let name = self.name_of(&person);
        self.writing(Some(person), name, None).await
    }

    async fn writing(
        &self,
        sight: Sight,
        by: String,
        conversation_id: Option<ConversationId>,
    ) -> Result<Writing, StoreError> {
        let (zone, zone_name) = self.zone_of(sight.clone()).await?;
        let divides = match &sight {
            Some(person) => Some(self.store.shares(person.clone()).await?),
            None => None,
        };
        Ok(Writing {
            sight,
            divides,
            zone,
            zone_name,
            now: now(),
            by,
            conversation_id,
        })
    }

    /// Writes several things, all or none.
    pub(crate) async fn put_items(
        &self,
        writing: Writing,
        mut inputs: Vec<ItemInput>,
    ) -> Result<Vec<Item>, CoreError> {
        let mut ids = Vec::with_capacity(inputs.len());
        for input in &mut inputs {
            let id = input.id.clone().unwrap_or_else(ItemId::random);
            self.seal(&writing.sight, &id, input).await?;
            self.find_agent(&writing.sight, input).await?;
            ids.push(id);
        }
        let (sight, author, at) = (writing.sight.clone(), writing.author(), writing.now);
        let saved = self
            .store
            .change_items(sight, ids.clone(), author, at, move |index, before| {
                let (Some(input), Some(id)) = (inputs.get(index), ids.get(index)) else {
                    return Err(StoreError::NotFound("item"));
                };
                writing.apply(input, id, before).map(Some)
            })
            .await?;
        self.items_changed();
        Ok(saved.into_iter().flatten().collect())
    }

    /// Finds the agent a task is given to by its name.
    async fn find_agent(&self, sight: &Sight, input: &mut ItemInput) -> Result<(), CoreError> {
        let Some(name) = input.agent.as_deref() else {
            return Ok(());
        };
        input.agent_id = Some(match name {
            "none" => None,
            name => {
                let agents = self.team_of(sight.clone()).await?;
                let found = agents
                    .into_iter()
                    .find(|agent| !agent.removed && same_name(&agent.profile.name, name));
                let Some(agent) = found else {
                    let why = format!("there is no agent called {name}");
                    return Err(StoreError::Refused(why).into());
                };
                Some(agent.id)
            }
        });
        Ok(())
    }

    /// Seals the secrets written, so that they reach the database no other way.
    async fn seal(
        &self,
        sight: &Sight,
        id: &ItemId,
        input: &mut ItemInput,
    ) -> Result<(), CoreError> {
        let Some(data) = &mut input.data else {
            return Ok(());
        };
        let kind: Option<&Kind> = match &input.kind {
            Some(kind) => kinds::of(kind).ok(),
            None => match &input.id {
                Some(id) => {
                    let item = self.store.item(sight.clone(), id.clone()).await?;
                    kinds::of(&item.kind).ok()
                }
                None => None,
            },
        };
        let secrets = kind
            .into_iter()
            .flat_map(|kind| kind.fields)
            .filter(|field| field.holds == Type::Secret);
        for field in secrets {
            match data.get(field.name) {
                Some(Value::String(typed)) if field.holds.takes(&json!(typed)) => {
                    let secret = Secret::new(typed.clone());
                    let vault = self.accounts.vault()?;
                    let sealed = vault.seal(&vault_id(id, field.name), &secret)?;
                    let kept = json!({
                        "nonce": hex(&sealed.nonce),
                        "value": hex(&sealed.value),
                        "ends": sealed.tail,
                    });
                    data.insert(field.name.to_owned(), kept);
                }
                // What was shown of it, written back: it stays as it is.
                Some(Value::Object(shown)) if shown.len() == 1 && shown.contains_key("ends") => {
                    data.remove(field.name);
                }
                None | Some(Value::Null) => {}
                Some(_) => {
                    let why = format!("{} takes a text", field.name);
                    return Err(StoreError::Refused(why).into());
                }
            }
        }
        Ok(())
    }

    async fn finish_items(
        self: &Arc<Self>,
        writing: Writing,
        ids: Vec<ItemId>,
        done: bool,
    ) -> Result<Vec<Item>, CoreError> {
        let (sight, author, at) = (writing.sight.clone(), writing.author(), writing.now);
        let busy = self.at_work(&sight, &ids).await?;
        let saved = self
            .store
            .change_items(sight, ids.clone(), author, at, move |_, before| {
                before.map(|item| writing.done(item, done)).transpose()
            })
            .await?;
        self.stop_left(busy, &ids).await?;
        self.items_changed();
        Ok(saved.into_iter().flatten().collect())
    }

    /// The bots at work on these tasks or their parts, as far as the writer sees them.
    async fn at_work(
        &self,
        sight: &Sight,
        ids: &[ItemId],
    ) -> Result<Vec<(ConversationId, AgentId)>, StoreError> {
        let mut busy = Vec::new();
        for id in ids {
            busy.extend(self.store.bots_on(sight.clone(), id.clone()).await?);
        }
        Ok(busy)
    }

    /// Stops those of `busy` whose card the change just made no longer follows.
    async fn stop_left(
        self: &Arc<Self>,
        busy: Vec<(ConversationId, AgentId)>,
        ids: &[ItemId],
    ) -> Result<(), CoreError> {
        if busy.is_empty() {
            return Ok(());
        }
        let mut still = Vec::new();
        for id in ids {
            still.extend(self.store.bots_on(None, id.clone()).await?);
        }
        for (conversation_id, agent_id) in busy {
            if !still.contains(&(conversation_id.clone(), agent_id.clone())) {
                self.stop_agent(conversation_id, agent_id).await?;
            }
        }
        Ok(())
    }

    async fn remove_items(
        self: &Arc<Self>,
        writing: Writing,
        ids: Vec<ItemId>,
    ) -> Result<(), CoreError> {
        let (sight, author, at) = (writing.sight.clone(), writing.author(), writing.now);
        let busy = self.at_work(&sight, &ids).await?;
        self.store
            .change_items(sight, ids.clone(), author, at, |_, _| Ok(None))
            .await?;
        self.stop_left(busy, &ids).await?;
        self.drop_gone_documents().await;
        self.items_changed();
        Ok(())
    }

    pub(crate) async fn undo(&self, writing: Writing, what: Undo) -> Result<Undone, CoreError> {
        let sight = writing.sight.clone();
        let undone = self
            .store
            .undo_items(sight, what, move |item| writing.restored(item))
            .await?;
        self.drop_gone_documents().await;
        self.items_changed();
        Ok(undone)
    }

    /// Tells the pages, and lets the clock see whether the next reminder is another.
    pub(crate) fn items_changed(&self) {
        self.rescheduled.notify_one();
        self.tell(Event::Items);
    }
}

/// What a reminder was about: the time of the thing it told of.
pub(crate) fn stamp_of(item: &Item) -> String {
    match item.due_at {
        Some(due_at) => (due_at / 1000).to_string(),
        None => item.day.clone().unwrap_or_default(),
    }
}

/// What the buttons of a reminder do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pressed {
    Done,
    InAnHour,
    Tomorrow,
}

/// The name of a list as it is kept.
fn title_of_list(name: &str) -> Result<String, CoreError> {
    let name = name.trim();
    if !(1..=change::LONGEST_LIST).contains(&name.chars().count()) {
        return Err(CoreError::Invalid("a list needs a short name"));
    }
    Ok(name.to_owned())
}

fn same_name(one: &str, other: &str) -> bool {
    one.to_lowercase() == other.trim().to_lowercase()
}

fn vault_id(id: &ItemId, field: &str) -> String {
    format!("item:{id}:{field}")
}

fn sealed(value: &Value) -> Option<Sealed> {
    let part = |name: &str| value.get(name)?.as_str();
    Some(Sealed {
        nonce: from_hex(part("nonce")?)?,
        value: from_hex(part("value")?)?,
        tail: part("ends")?.to_owned(),
    })
}

/// Takes the sealed fields away, for a copy that goes where the key of the vault does not. Says
/// whether there were any.
pub fn forget_sealed(data: &mut Map<String, Value>) -> bool {
    let before = data.len();
    data.retain(|_, value| sealed(value).is_none());
    data.len() < before
}

/// A thing as it is shown: of a sealed field only its end.
pub(crate) fn masked(mut item: Item) -> Item {
    mask(&mut item.data);
    item
}

fn mask(data: &mut Map<String, Value>) {
    for value in data.values_mut() {
        if let Some(sealed) = sealed(value) {
            *value = json!({ "ends": sealed.tail });
        }
    }
}
