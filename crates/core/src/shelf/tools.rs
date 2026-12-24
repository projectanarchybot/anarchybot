//! The two tools by which a bot reads and changes a file of its conversation. What it writes is a
//! change like the person's: listed, and taken back the same way.

use std::{fmt::Write as _, sync::Arc};

use anarchy_engine::{OfferedTool, ToolReply, text_property};
use anarchy_store::{Attachment, ConversationId, FileId, StoreError, TurnId};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{CellView, Content, Hand, grid, sheets, zipped};
use crate::{
    CoreError, Inner,
    prompt::marked,
    toolbox::{asker_of, own_reply, own_use},
};

const OPEN: &str = "file_open";
const CHANGE: &str = "file_change";
/// Rows of a sheet one call reads.
pub(super) const ROWS_AT_ONCE: u32 = 100;

pub(crate) fn shelf_tools() -> [OfferedTool; 2] {
    [
        OfferedTool::new(
            OPEN,
            "Reads a file of this conversation: a sheet (xlsx, csv) as cells, from a row, or a \
             text (txt, md) with its version. Of a .zip: what is in it, or with `inside` one of \
             its files.",
            &[
                ("name", text_property("The name of the file")),
                (
                    "from",
                    json!({"type": "integer", "description": "First row, or file of a .zip"}),
                ),
                (
                    "inside",
                    text_property("The name of a file inside the .zip"),
                ),
            ],
            &["name"],
        ),
        OfferedTool::new(
            CHANGE,
            "Changes a file of this conversation that the person sees. For a sheet give cells: \
             {\"at\": \"B3\", \"value\": a text, a number or {\"formula\": \"SUM(B2:B9)\"}}. For \
             a text give the whole text and the version you read; what the person wrote meanwhile \
             stays.",
            &[
                ("name", text_property("The name of the file")),
                (
                    "cells",
                    json!({"type": "array", "items": {"type": "object"}}),
                ),
                ("text", text_property("The whole new text")),
                ("version", json!({"type": "integer"})),
            ],
            &["name"],
        ),
    ]
}

#[derive(Debug, Deserialize)]
pub(crate) struct Opening {
    name: String,
    #[serde(default)]
    from: u32,
    inside: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Changing {
    name: String,
    #[serde(default)]
    cells: Vec<Cell>,
    text: Option<String>,
    #[serde(default)]
    version: i64,
}

#[derive(Debug, Deserialize)]
struct Cell {
    at: String,
    value: Given,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Given {
    Number(f64),
    Formula { formula: String },
    Text(String),
}

impl From<Given> for Content {
    fn from(given: Given) -> Self {
        match given {
            Given::Number(number) => Self::Number(number),
            Given::Formula { formula } => Self::Formula(formula),
            Given::Text(text) => Self::Text(text),
        }
    }
}

#[derive(Debug, Deserialize)]
pub(crate) enum ShelfRequest {
    #[serde(rename = "file_open")]
    Open(Opening),
    #[serde(rename = "file_change")]
    Change(Changing),
}

impl ShelfRequest {
    /// `None` for another tool.
    pub(crate) fn parse(tool: &str, input: &Value) -> Option<Result<Self, String>> {
        own_use(&[OPEN, CHANGE], tool, input)
    }

    pub(crate) fn about(&self) -> String {
        match self {
            Self::Open(opening) => opening.name.clone(),
            Self::Change(changing) => changing.name.clone(),
        }
    }
}

/// Where the files of one turn are.
#[derive(Debug)]
pub(crate) struct Bench {
    pub(crate) inner: Arc<Inner>,
    pub(crate) turn: Option<TurnId>,
    pub(crate) conversation_id: ConversationId,
    pub(crate) agent: anarchy_store::AgentId,
}

impl Bench {
    pub(crate) async fn run(&self, request: ShelfRequest) -> ToolReply {
        own_reply(
            self.done(request).await,
            "an agent could not use a file",
            "It could not be done.",
        )
    }

    /// The newest file of the conversation called so.
    async fn file(&self, name: &str) -> Result<Attachment, CoreError> {
        let attachments = self
            .inner
            .store
            .attachments(self.conversation_id.clone())
            .await?;
        attachments
            .into_iter()
            .rev()
            .find(|file| file.name.eq_ignore_ascii_case(name))
            .ok_or(CoreError::Invalid(
                "there is no file of this name in the conversation",
            ))
    }

    /// What is in a `.zip` of the conversation, or one file of it.
    async fn in_zip(
        &self,
        attachment: &Attachment,
        inside: Option<String>,
        from: u32,
    ) -> Result<String, CoreError> {
        let files = &self.inner.files;
        let archive = files.path(&self.conversation_id, attachment);
        let folder = files.unpacked(&self.conversation_id, &attachment.id);
        let inside = inside.filter(|inside| !inside.is_empty());
        tokio::task::spawn_blocking(move || match inside {
            None => zipped::listing(&archive, from),
            Some(inside) => zipped::one(&archive, &folder, &inside, from),
        })
        .await
        .map_err(|_| StoreError::Stopped)?
    }

    async fn done(&self, request: ShelfRequest) -> Result<String, CoreError> {
        let person = asker_of(&self.inner, self.turn, "nobody is known to have asked").await?;
        let core = self.inner.as_core();
        let hand = Hand {
            person: person.clone(),
            agent: Some(self.agent.clone()),
        };
        // A conversation that is reached holds only what everybody who reaches it sees.
        let sight = Some(person);
        match request {
            ShelfRequest::Open(Opening { name, from, inside }) => {
                let attachment = self.file(&name).await?;
                if zipped::is_zip(&name) {
                    return self.in_zip(&attachment, inside, from).await;
                }
                let id = id_of(&attachment)?;
                if sheets::kind_of(&name).is_none() {
                    let text = core.file_text(&hand.person, sight, id).await?;
                    let version = text.version;
                    return Ok(format!("Version {version}.\n{}", marked(&text.text)));
                }
                let from = from.saturating_sub(1);
                let sheet = core
                    .sheet(&hand, sight, id, 0, (from, ROWS_AT_ONCE), false)
                    .await?;
                Ok(cells_told(sheet.total, from, &sheet.rows))
            }
            ShelfRequest::Change(changing) => {
                let id = id_of(&self.file(&changing.name).await?)?;
                if let Some(text) = changing.text {
                    let saved = core
                        .save_text(hand, sight, id, &text, changing.version)
                        .await?;
                    return Ok(if saved.merged {
                        "Saved. The person had written meanwhile, and both are in it.".to_owned()
                    } else {
                        "Saved.".to_owned()
                    });
                }
                if changing.cells.is_empty() {
                    return Err(CoreError::Invalid("give the cells or the text"));
                }
                let cells = changing
                    .cells
                    .into_iter()
                    .map(|cell| {
                        let at = grid::address(&cell.at)
                            .ok_or(CoreError::Invalid("a cell is named like B3"))?;
                        Ok((at, cell.value.into()))
                    })
                    .collect::<Result<_, CoreError>>()?;
                let saved = core
                    .set_cells(&hand, sight, id, 0, cells, None, false)
                    .await?;
                Ok(if saved.copy {
                    "Saved in a copy: the original has something that could not be kept.".to_owned()
                } else {
                    "Saved.".to_owned()
                })
            }
        }
    }
}

/// The cells of a sheet that hold something, by their names, from the row `from`.
pub(super) fn cells_told(total: u32, from: u32, rows: &[Vec<CellView>]) -> String {
    let mut cells = String::new();
    for (row, line) in (from..).zip(rows) {
        for (column, cell) in (0..).zip(line) {
            let said = cell.typed.as_ref().unwrap_or(&cell.shown);
            if !said.is_empty() {
                // Writing to a string never fails.
                let _ = writeln!(cells, "{}: {said}", grid::name_of(row, column));
            }
        }
    }
    format!("{total} rows.\n{}", marked(&cells))
}

fn id_of(attachment: &Attachment) -> Result<FileId, CoreError> {
    attachment
        .id
        .as_str()
        .parse()
        .map_err(|_| super::unreadable())
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;
    use crate::toolbox::told_size;

    /// What they add to each turn that offers them, in characters.
    #[test]
    fn the_tools_stay_small_and_are_understood() -> Result<()> {
        let size = told_size(&shelf_tools());
        assert!(size < 1_400, "{size}");

        let input = json!({"name": "a.csv", "cells": [{"at": "B3", "value": 640}]});
        let request = ShelfRequest::parse(CHANGE, &input)
            .context("another tool")?
            .map_err(anyhow::Error::msg)?;
        assert_eq!(request.about(), "a.csv");
        Ok(())
    }
}
