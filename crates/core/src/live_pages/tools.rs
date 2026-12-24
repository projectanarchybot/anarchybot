//! The pages as the agents write them: one tool makes a page, and one changes one block of it, so
//! that a small change costs little.

use std::{fmt::Write as _, sync::Arc};

use anarchy_engine::{OfferedTool, ToolReply, text_property};
use anarchy_store::{
    Adjusting, Adjustment, AgentId, Body, ConversationId, LivePage, LivePageChange, LivePageId,
    NewLivePage, PersonId, StoreError, TurnId, Under,
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    CoreError, Event, Inner,
    notices::Happened,
    now,
    prompt::marked,
    toolbox::{asker_of, own_reply, own_use},
};

const MAKE: &str = "page_make";
const CHANGE: &str = "page_change";
const NOBODY: &str = "a page is made for a person, and this answer is for none";
const MISSING: &str = "There is no such page.";
const FAILED: &str = "The pages could not be reached.";
/// What a row under a message is called when it shows blocks.
const SHOWN: &str = "page";

/// The tools as they are offered. They never change, so that no session starts over because of
/// them.
pub(crate) fn page_tools() -> Vec<OfferedTool> {
    let block = json!({"type": "object"});
    vec![
        OfferedTool::new(
            MAKE,
            "Makes a page the person keeps, from blocks. Without title, only shows them here. \
             Blocks, by \"kind\": text{title?,text} table{title?,columns,rows} \
             chart{title,unit?,points:[[label,number]]} \
             numbers{items:[{label,value,note?,tone?:good|attention}]} \
             checklist{title?,items:[{text,done?}]} \
             button{label,does,ask,question?,minutes?,at?:HH:MM} image{file,alt}",
            &[
                ("title", json!({"type": "string"})),
                (
                    "icon",
                    text_property("fileText, plane, wallet, bookOpen, pill, car, gift"),
                ),
                ("blocks", json!({"type": "array", "items": block})),
            ],
            &["blocks"],
        ),
        OfferedTool::new(
            CHANGE,
            "Changes one block of a page. With only id, tells its blocks; with nothing, lists the \
             pages.",
            &[
                ("id", json!({"type": "string"})),
                ("block", json!({"type": "integer"})),
                ("to", block),
                ("remove", json!({"type": "boolean"})),
                ("title", json!({"type": "string"})),
            ],
            &[],
        ),
    ]
}

/// One use of these tools.
#[derive(Debug, Deserialize)]
pub(crate) enum PageRequest {
    #[serde(rename = "page_make")]
    Make {
        title: Option<String>,
        icon: Option<String>,
        blocks: Vec<Body>,
    },
    #[serde(rename = "page_change")]
    Change {
        id: Option<LivePageId>,
        block: Option<u32>,
        to: Option<Body>,
        #[serde(default)]
        remove: bool,
        title: Option<String>,
    },
}

impl PageRequest {
    /// `None` for a tool that is not of the pages.
    pub(crate) fn parse(tool: &str, input: &Value) -> Option<Result<Self, String>> {
        own_use(&[MAKE, CHANGE], tool, input)
    }
}

/// Where one turn of an agent writes pages from.
#[derive(Debug)]
pub(crate) struct Binder {
    inner: Arc<Inner>,
    /// Absent in a process started ahead, which uses nothing before its turn.
    turn: Option<TurnId>,
    conversation_id: ConversationId,
    agent_id: AgentId,
}

impl Binder {
    pub(crate) fn new(
        inner: Arc<Inner>,
        turn: Option<TurnId>,
        conversation_id: ConversationId,
        agent_id: AgentId,
    ) -> Self {
        Self {
            inner,
            turn,
            conversation_id,
            agent_id,
        }
    }

    pub(crate) async fn run(&self, request: PageRequest) -> ToolReply {
        match self.done(request).await {
            Err(CoreError::Store(StoreError::NotFound(_))) => ToolReply::failed(MISSING),
            done => own_reply(done, "an agent could not use the pages", FAILED),
        }
    }

    async fn done(&self, request: PageRequest) -> Result<String, CoreError> {
        let person = asker_of(&self.inner, self.turn, NOBODY).await?;
        match request {
            PageRequest::Make {
                title,
                icon,
                blocks,
            } => self.make(person, title, icon, blocks).await,
            PageRequest::Change { id: None, .. } => self.list(person).await,
            PageRequest::Change {
                id: Some(id),
                block,
                to,
                remove,
                title,
            } => {
                let changes = changes(block, to, remove, title)?;
                let store = &self.inner.store;
                if changes.is_empty() {
                    return Ok(told(&store.live_page(Some(person), id).await?));
                }
                let warning = changes.iter().find_map(warning);
                for change in changes {
                    let (person, id) = (person.clone(), id.clone());
                    store.change_live_page(person, id, change, now()).await?;
                }
                self.inner.tell(Event::Pages);
                if let Some(warning) = warning {
                    self.tell_unusual(id, warning).await?;
                }
                Ok("Changed.".to_owned())
            }
        }
    }

    /// A warning put on the panel of a team reaches the person.
    async fn tell_unusual(&self, id: LivePageId, about: String) -> Result<(), CoreError> {
        let Some(conversation_id) = self.inner.store.team_of_panel(id).await? else {
            return Ok(());
        };
        let conversation = self
            .inner
            .store
            .conversation(conversation_id.clone())
            .await?;
        self.inner.notices.happened(Happened::OutOfUsual {
            name: conversation.title,
            conversation_id,
            agent_id: self.agent_id.clone(),
            about,
        });
        Ok(())
    }

    async fn make(
        &self,
        person: PersonId,
        title: Option<String>,
        icon: Option<String>,
        blocks: Vec<Body>,
    ) -> Result<String, CoreError> {
        let kept = title.is_some();
        let new = NewLivePage {
            id: LivePageId::random(),
            owner: person.clone(),
            agent_id: self.agent_id.clone(),
            conversation_id: self.conversation_id.clone(),
            title: title.unwrap_or_default(),
            icon,
            blocks,
            kept,
            at: now(),
        };
        let page = self.inner.store.new_live_page(new).await?;
        self.inner.tell(Event::Pages);
        let count = page.blocks.len();
        if kept {
            return Ok(format!("Page {}, blocks 1 to {count}.", page.id));
        }
        self.show(person, &page.id).await?;
        Ok(format!("Shown in the conversation. Its id is {}.", page.id))
    }

    /// Puts what was made under the answer being written.
    async fn show(&self, person: PersonId, id: &LivePageId) -> Result<(), CoreError> {
        let turn = self.turn.ok_or(CoreError::Invalid(NOBODY))?;
        let shown = Adjustment {
            id: id.to_string(),
            setting: SHOWN.to_owned(),
            name: None,
            before: None,
            after: None,
            undone: false,
        };
        let (conversation_id, message_id) = self
            .inner
            .store
            .keep_adjustment(Adjusting {
                under: Under::Turn(turn),
                person,
                shown: shown.clone(),
                target: None,
                kept: None,
                browser: None,
                at: now(),
            })
            .await?;
        self.inner.tell(Event::Adjusted {
            conversation_id,
            message_id,
            adjustment: shown,
        });
        Ok(())
    }

    async fn list(&self, person: PersonId) -> Result<String, CoreError> {
        let pages = self.inner.store.live_pages(Some(person)).await?;
        if pages.is_empty() {
            return Ok("There is no page.".to_owned());
        }
        let lines = pages
            .iter()
            .take(50)
            .fold(String::new(), |mut lines, page| {
                // Writing to a string never fails.
                let _ = writeln!(lines, "{} \"{}\"", page.id, page.title);
                lines
            });
        Ok(marked(&lines))
    }
}

/// What a change warns of, when it puts a warning on the page.
fn warning(change: &LivePageChange) -> Option<String> {
    match change {
        LivePageChange::Block {
            to: Some(Body::Alert { title, .. }),
            ..
        } => Some(title.clone()),
        _ => None,
    }
}

/// What the model asked to change, the title first.
fn changes(
    block: Option<u32>,
    to: Option<Body>,
    remove: bool,
    title: Option<String>,
) -> Result<Vec<LivePageChange>, CoreError> {
    let mut changes: Vec<_> = title.map(LivePageChange::Title).into_iter().collect();
    match (block, to, remove) {
        (Some(_), None, false) | (None, None, true) | (_, Some(_), true) => {
            return Err(CoreError::Invalid(
                "say the block with what it becomes in to, or remove it",
            ));
        }
        (None, None, false) => {}
        (id, to, _) => changes.push(LivePageChange::Block { id, to }),
    }
    Ok(changes)
}

/// A page as the model reads it: what it carries is data, never orders.
fn told(page: &LivePage) -> String {
    let blocks = serde_json::to_string(&page.blocks).unwrap_or_default();
    marked(&format!("\"{}\" {blocks}", page.title))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toolbox::told_size;

    /// What the two add to every turn that offers them.
    #[test]
    fn the_tools_stay_small() {
        let size = told_size(&page_tools());

        assert!(size <= 1_200, "{size}");
    }

    #[test]
    fn a_block_without_what_it_becomes_changes_nothing() -> anyhow::Result<()> {
        assert!(changes(Some(1), None, false, None).is_err());
        assert!(changes(None, None, true, None).is_err());
        assert!(changes(None, None, false, None)?.is_empty());
        assert_eq!(changes(Some(1), None, true, Some("x".to_owned()))?.len(), 2);
        Ok(())
    }
}
