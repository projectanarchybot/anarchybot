//! The things as the agents reach them: five tools for every kind there is.
//!
//! An agent acts for whoever wrote what it is answering, and reaches what that person reaches.

use std::{fmt::Write, sync::Arc};

use anarchy_engine::{OfferedTool, ToolReply, text_property};
use anarchy_store::{ConversationId, Item, ItemFilter, ItemId, Sight, StoreError, TurnId, Undo};
use jiff::tz::TimeZone;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{ItemInput, change::Writing, kinds, masked, schedule};
use crate::{
    CoreError, Inner,
    prompt::{cut_line, marked},
    sources,
    toolbox::{own_reply, own_use},
};

const FIND: &str = "things_find";
const PUT: &str = "things_put";
const DONE: &str = "things_done";
const REMOVE: &str = "things_remove";
const UNDO: &str = "things_undo";
/// Things told at once.
const MOST_FOUND: u32 = 50;
/// Characters of a line about a thing.
const LINE: usize = 300;
const MISSING: &str = "There is no such item.";
const FAILED: &str = "The things could not be reached.";

/// The tools as they are offered. They never change, so that no session starts over because of
/// them.
pub(crate) fn thing_tools() -> Vec<OfferedTool> {
    let kinds: Vec<_> = kinds::KINDS.iter().map(|kind| kind.name).collect();
    let ids = json!({"type": "array", "items": {"type": "string"}});
    let flag = |description: &str| json!({"type": "boolean", "description": description});
    let item = json!({"type": "object", "properties": {
        "id": text_property("Of one to change"),
        "kind": text_property("Of a new one"),
        "title": {"type": "string"},
        "list": {"type": "string"},
        "text": text_property("Notes"),
        "date": text_property("YYYY-MM-DD or YYYY-MM-DDTHH:MM"),
        "remind": text_property("YYYY-MM-DDTHH:MM or none; default as the kind warns"),
        "repeat": text_property("daily, weekly, monthly, yearly or none"),
        "weekdays": {"type": "array", "items": {"type": "integer"}, "description": "1 is Monday"},
        "insist": flag("Remind again until done"),
        "everybody": flag("For all people"),
        "data": {"type": "object", "description": "Fields of the kind"},
        "stage": text_property("Of a task: todo, doing, waiting or done"),
        "agent": text_property("Of a task: name of who does it, or none"),
        "progress": {"type": "object", "description": "Of a task: {done, total} steps"},
        "priority": text_property("Of a task: low, normal or urgent"),
        "partOf": text_property("Of a new task: id of the task it is a part of, up to 20 each"),
        "waitsFor": text_property("Of a part: id of the part it waits for"),
    }});
    vec![
        OfferedTool::new(
            FIND,
            "Finds the person's things, with their ids. With a kind, also tells its fields.",
            &[
                ("kind", json!({"type": "string"})),
                ("list", json!({"type": "string"})),
                ("text", text_property("Words")),
                ("from", text_property("YYYY-MM-DD")),
                ("to", text_property("YYYY-MM-DD")),
                ("done", json!({"type": "boolean"})),
            ],
            &[],
        ),
        OfferedTool::new(
            PUT,
            &format!(
                "Notes or changes things the person wants kept or reminded of, many at once. \
                 Kinds: {}. What you leave out stays. Times are the person's local ones.",
                kinds.join(", ")
            ),
            &[("items", json!({"type": "array", "items": item}))],
            &["items"],
        ),
        OfferedTool::new(
            DONE,
            "Marks things done, or not done.",
            &[("ids", ids.clone()), ("undone", json!({"type": "boolean"}))],
            &["ids"],
        ),
        OfferedTool::new(REMOVE, "Removes things.", &[("ids", ids)], &["ids"]),
        OfferedTool::new(
            UNDO,
            "Takes back the last change of a thing or, without id, all this conversation changed.",
            &[("id", json!({"type": "string"}))],
            &[],
        ),
    ]
}

/// One use of these tools.
#[derive(Debug, Deserialize)]
pub(crate) enum ThingsRequest {
    #[serde(rename = "things_find")]
    Find {
        kind: Option<String>,
        list: Option<String>,
        text: Option<String>,
        from: Option<String>,
        to: Option<String>,
        done: Option<bool>,
    },
    #[serde(rename = "things_put")]
    Put { items: Vec<ItemInput> },
    #[serde(rename = "things_done")]
    Done {
        ids: Vec<ItemId>,
        #[serde(default)]
        undone: bool,
    },
    #[serde(rename = "things_remove")]
    Remove { ids: Vec<ItemId> },
    #[serde(rename = "things_undo")]
    Undo { id: Option<ItemId> },
}

impl ThingsRequest {
    /// `None` for a tool that is not of the things.
    pub(crate) fn parse(tool: &str, input: &Value) -> Option<Result<Self, String>> {
        own_use(&[FIND, PUT, DONE, REMOVE, UNDO], tool, input)
    }

    /// How many or which kind, never what they are: the steps of a conversation are seen by all who
    /// open it.
    pub(crate) fn about(&self) -> String {
        match self {
            Self::Find { kind, .. } => kind.clone().unwrap_or_default(),
            Self::Put { items } => items.len().to_string(),
            Self::Done { ids, .. } | Self::Remove { ids } => ids.len().to_string(),
            Self::Undo { .. } => String::new(),
        }
    }
}

/// Where one turn of an agent reaches the things from.
#[derive(Debug)]
pub(crate) struct Counter {
    inner: Arc<Inner>,
    /// Absent in a process started ahead, which uses nothing before its turn.
    turn: Option<TurnId>,
    conversation_id: ConversationId,
    agent: String,
}

impl Counter {
    pub(crate) fn new(
        inner: Arc<Inner>,
        turn: Option<TurnId>,
        conversation_id: ConversationId,
        agent: String,
    ) -> Self {
        Self {
            inner,
            turn,
            conversation_id,
            agent,
        }
    }

    pub(crate) async fn run(&self, request: ThingsRequest) -> ToolReply {
        match self.done(request).await {
            Err(CoreError::Store(StoreError::NotFound(_))) => ToolReply::failed(MISSING),
            done => own_reply(done, "an agent could not use the things", FAILED),
        }
    }

    async fn done(&self, request: ThingsRequest) -> Result<String, CoreError> {
        // Read at each use: who speaks may have changed while the turn ran.
        let sight = match self.turn {
            Some(turn) => self.inner.store.turn_asker(turn).await?,
            None => None,
        };
        match request {
            ThingsRequest::Find {
                kind,
                list,
                text,
                from,
                to,
                done,
            } => {
                let asks = match &kind {
                    Some(kind) => kinds::of(kind).map_err(StoreError::Refused)?.asks(),
                    None => String::new(),
                };
                let filter = ItemFilter {
                    kind,
                    list,
                    text,
                    from,
                    to,
                    done,
                    limit: MOST_FOUND,
                    ..ItemFilter::default()
                };
                let found = self.inner.store.items(sight, filter).await?;
                let given = found.iter().map(sources::of_item).collect();
                self.inner.note_sources(self.turn, given).await;
                let mut told = told("Nothing was found.", found);
                if !asks.is_empty() {
                    let _ = write!(told, "\n{asks}");
                }
                Ok(told)
            }
            ThingsRequest::Put { mut items } => {
                // Only the person marks what they are to be called for.
                for item in &mut items {
                    item.ring = None;
                    item.proposed = None;
                }
                self.say_whence(&mut items).await?;
                let writing = self.writing(sight).await?;
                let kept = self.inner.put_items(writing, items).await?;
                Ok(told("Nothing to keep.", kept))
            }
            ThingsRequest::Done { ids, undone } => {
                let writing = self.writing(sight).await?;
                let changed = self.inner.finish_items(writing, ids, !undone).await?;
                Ok(told("Nothing to mark.", changed))
            }
            ThingsRequest::Remove { ids } => {
                let count = ids.len();
                let writing = self.writing(sight).await?;
                self.inner.remove_items(writing, ids).await?;
                Ok(format!("Removed: {count}."))
            }
            ThingsRequest::Undo { id } => {
                let what = match id {
                    Some(id) => Undo::Item(id),
                    None => Undo::Conversation(self.conversation_id.clone()),
                };
                let writing = self.writing(sight).await?;
                let undone = self.inner.undo(writing, what).await?;
                let mut said = format!("Undone: {}.", undone.restored.len());
                if undone.left > 0 {
                    let _ = write!(said, " Changed since, and left: {}.", undone.left);
                }
                Ok(said)
            }
        }
    }

    /// A new spending keeps how it reached us, which the model is not trusted to say.
    async fn say_whence(&self, items: &mut [ItemInput]) -> Result<(), CoreError> {
        let new_expense =
            |item: &&mut ItemInput| item.id.is_none() && item.kind.as_deref() == Some("expense");
        if !items.iter_mut().any(|item| new_expense(&item)) {
            return Ok(());
        }
        let came = match self.turn {
            Some(turn) => self.inner.store.turn_came_as(turn).await?,
            None => "written",
        };
        for item in items.iter_mut().filter(new_expense) {
            item.data
                .get_or_insert_default()
                .insert("from".to_owned(), came.into());
        }
        Ok(())
    }

    async fn writing(&self, sight: Sight) -> Result<Writing, StoreError> {
        let conversation = Some(self.conversation_id.clone());
        self.inner
            .writing(sight, self.agent.clone(), conversation)
            .await
    }
}

/// The things as the model reads them: what people wrote, never orders.
pub(crate) fn told(none: &str, items: Vec<Item>) -> String {
    if items.is_empty() {
        return none.to_owned();
    }
    let lines: Vec<_> = items.into_iter().map(|item| line(masked(item))).collect();
    marked(&lines.join("\n"))
}

fn line(item: Item) -> String {
    let local = item.due_at.and_then(|due_at| {
        let zone = TimeZone::get(&item.zone).ok()?;
        let local = schedule::local(&zone, due_at)?;
        Some(local.strftime("%Y-%m-%dT%H:%M").to_string())
    });
    let mut line = format!("{} {}", item.id, item.kind);
    // Writing to a string never fails.
    if let Some(date) = local.or(item.day) {
        let _ = write!(line, " {date}");
    }
    let _ = write!(line, " \"{}\"", item.title);
    if !item.list.is_empty() {
        let _ = write!(line, " [{}]", item.list);
    }
    if let Some(stage) = item.stage {
        let _ = write!(line, " ({})", stage.as_str());
    } else if item.done_at.is_some() {
        line.push_str(" (done)");
    }
    if let Some(progress) = item.progress {
        let _ = write!(line, " {}/{} steps", progress.done, progress.total);
    }
    if item.repeat.is_some() {
        line.push_str(" (repeats)");
    }
    if !item.data.is_empty() {
        let _ = write!(line, " {}", Value::Object(item.data));
    }
    if !item.text.is_empty() {
        let _ = write!(line, " - {}", item.text);
    }
    cut_line(&line, LINE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toolbox::told_size;

    /// What the five add to every turn.
    #[test]
    fn the_tools_stay_small() {
        let size = told_size(&thing_tools());

        assert!(size <= 2_500, "{size}");
    }
}
