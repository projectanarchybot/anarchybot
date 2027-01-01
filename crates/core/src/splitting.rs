//! One message that asks for several things becomes a row for each under the answer. A row is a
//! task of the board, with its own bot and conversation, so that none waits for another.

use anarchy_engine::{OfferedTool, ToolReply};
use anarchy_store::{
    ConversationId, Item, ItemId, MessageId, PersonId, ProjectId, SplitRow, TurnId,
};
use serde::Deserialize;
use serde_json::json;

use crate::{
    Core, CoreError, Event, Inner,
    prompt::cut_line,
    team::Mates,
    toolbox::{OneTurn, asker_of, own_reply},
};

pub(crate) const SPLIT: &str = "split_request";

const FEWEST_ROWS: usize = 2;
const MOST_ROWS: usize = 6;
const LONGEST_WHAT: usize = 80;
const LONGEST_DETAIL: usize = 2_000;
const LONGEST_MISSING: usize = 120;

#[derive(Debug, Deserialize)]
pub(crate) enum SplitRequest {
    #[serde(rename = "split_request")]
    Split { rows: Vec<Row> },
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Row {
    what: String,
    #[serde(default)]
    detail: String,
    bot: Option<String>,
    missing: Option<String>,
}

pub(crate) fn split_tool() -> OfferedTool {
    let text = || json!({"type": "string"});
    OfferedTool::new(
        SPLIT,
        "When one message asks for two or more things that do not wait on each other, splits it \
         in rows under your answer, each worked apart at once; one thing is never split. Give \
         each a short title, all it needs to be done, the bot that does it (a teammate's name; \
         left out, you) and, when only the person can say something first, the question. Then say \
         in one line that you split it, and do none of them yourself.",
        &[(
            "rows",
            json!({"type": "array", "minItems": FEWEST_ROWS, "maxItems": MOST_ROWS,
                "items": {"type": "object", "properties": {"what": text(), "detail": text(),
                    "bot": text(), "missing": text()}, "required": ["what"]}}),
        )],
        &["rows"],
    )
}

/// Characters of the answer of a row shown as how it ended.
const LONGEST_SAID: usize = 80;

impl Core {
    /// The rows under one answer, of the person who asked for them.
    ///
    /// # Errors
    ///
    /// Fails when the person may not read the conversation.
    pub async fn split_rows(
        &self,
        person: PersonId,
        conversation_id: ConversationId,
        message_id: MessageId,
    ) -> Result<Vec<SplitRow>, CoreError> {
        self.reach(&person, &conversation_id).await?;
        let mut rows = self
            .inner
            .store
            .split_rows(conversation_id, message_id, Some(person))
            .await?;
        for row in &mut rows {
            let first = row.said.as_deref().and_then(|said| said.lines().next());
            row.said = first.map(|line| cut_line(line, LONGEST_SAID));
        }
        Ok(rows)
    }
}

impl Core {
    /// Puts what the person said in the task of a row that never began, and begins it.
    ///
    /// # Errors
    ///
    /// Fails when the person may not change the task or there is nothing said.
    pub async fn answer_row(
        &self,
        project_id: ProjectId,
        person: PersonId,
        id: ItemId,
        said: &str,
    ) -> Result<(), CoreError> {
        let said = said.trim();
        if said.is_empty() {
            return Err(CoreError::Invalid("say what is missing"));
        }
        let sight = Some(person.clone());
        let item = self.inner.store.item(sight, id.clone()).await?;
        let text = format!("{}\n{}", item.text, cut_line(said, LONGEST_DETAIL));
        let input = json!({"id": id, "text": text.trim()});
        let input = serde_json::from_value(input)
            .map_err(|_| CoreError::Invalid("the answer could not be written"))?;
        self.save_item(person.clone(), input).await?;
        self.start_item(project_id, person, id).await?;
        Ok(())
    }
}

/// A row about to be made.
struct Planned {
    what: String,
    detail: String,
    /// The name of its bot, and whether that is another one.
    bot: String,
    other: bool,
    missing: Option<String>,
}

impl OneTurn {
    pub(crate) async fn split(&self, request: SplitRequest) -> ToolReply {
        let SplitRequest::Split { rows } = request;
        own_reply(
            self.make_rows(rows).await,
            "an agent could not split a request",
            "Nothing was split.",
        )
    }

    async fn make_rows(&self, rows: Vec<Row>) -> Result<String, CoreError> {
        let turn = self
            .turn
            .ok_or(CoreError::Invalid("nothing is split here"))?;
        let inner = &self.inner;
        let asker = asker_of(inner, Some(turn), "nobody is known to have asked").await?;
        let planned = self.planned(turn, rows).await?;
        let conversation = inner
            .store
            .conversation(self.conversation_id.clone())
            .await?;
        let core = inner.as_core();
        for row in planned {
            let input = json!({"kind": "task", "title": row.what, "text": row.detail,
                "agent": row.bot});
            let input = serde_json::from_value(input)
                .map_err(|_| CoreError::Invalid("a row could not be written"))?;
            let item: Item = core.save_item(asker.clone(), input).await?;
            let ceiling = row.other.then(|| self.ceiling.clone()).flatten();
            let waits = row.missing.is_some();
            inner
                .store
                .put_split_row(turn, item.id.clone(), ceiling, row.missing)
                .await?;
            if !waits {
                core.begin_item(conversation.project_id.clone(), asker.clone(), item.id)
                    .await?;
            }
        }
        let put = inner.store.put_card_part(turn, "split", &true).await?;
        if let Some((conversation_id, message_id, card)) = put {
            inner.tell(Event::Carded {
                conversation_id,
                message_id,
                card: Box::new(card),
            });
        }
        Ok(
            "The rows are under your answer. Say in one line that you split it, and stop."
                .to_owned(),
        )
    }

    /// The rows that can be made, or why the whole cannot: nothing is half split.
    async fn planned(&self, turn: TurnId, rows: Vec<Row>) -> Result<Vec<Planned>, CoreError> {
        if !(FEWEST_ROWS..=MOST_ROWS).contains(&rows.len()) {
            return Err(CoreError::Invalid(
                "split two to six things; do a single one yourself",
            ));
        }
        let inner: &Inner = &self.inner;
        let agent = inner.store.agent(self.agent_id.clone()).await?;
        let asker = asker_of(inner, Some(turn), "nobody is known to have asked").await?;
        let team = inner.team_of(Some(asker)).await?;
        let mates = Mates::of(&agent, &team);
        let mut planned = Vec::new();
        for row in rows {
            if row.what.trim().is_empty() {
                return Err(CoreError::Invalid("give each row a short title"));
            }
            let name = row.bot.filter(|name| !name.trim().is_empty());
            let (bot, other) = match name {
                Some(name) if !name.eq_ignore_ascii_case(&agent.profile.name) => {
                    let mate = mates.name_of(&name).ok_or(CoreError::Invalid(
                        "a row is given to a bot you cannot ask; leave `bot` out to do it yourself",
                    ))?;
                    (mate, true)
                }
                _ => (agent.profile.name.clone(), false),
            };
            planned.push(Planned {
                what: cut_line(row.what.trim(), LONGEST_WHAT),
                detail: cut_line(&row.detail, LONGEST_DETAIL),
                bot,
                other,
                missing: row
                    .missing
                    .filter(|missing| !missing.trim().is_empty())
                    .map(|missing| cut_line(missing.trim(), LONGEST_MISSING)),
            });
        }
        Ok(planned)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toolbox::told_size;

    /// What it adds to each turn that offers it, in characters.
    #[test]
    fn the_tool_stays_small() {
        let size = told_size(&[split_tool()]);

        assert!(size < 900, "{size}");
    }
}
