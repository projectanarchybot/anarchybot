//! The tools by which a bot reads and changes a file of its conversation, or one the person who
//! asks was given, and puts one in the common folder of the project. What it writes is a change
//! like the person's: listed, and taken back the same way.

use std::{fmt::Write as _, sync::Arc};

use anarchy_engine::{OfferedTool, ToolReply, text_property};
use anarchy_store::{
    Attachment, BotFiles, ConversationId, FileId, PersonId, Sight, StoreError, TurnId,
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{BoardPiece, CellView, Content, Hand, board, grid, sheets, zipped};
use crate::{
    CoreError, Event, Inner, log, now,
    prompt::marked,
    toolbox::{asker_of, own_reply, own_use},
};

const OPEN: &str = "file_open";
const CHANGE: &str = "file_change";
const FOLDER: &str = "folder_files";
const DRAW: &str = "board_draw";
/// Pieces one call draws or takes off.
const PIECES_AT_ONCE: usize = 60;
/// Pieces of a board one call reads.
const BOARD_AT_ONCE: usize = 200;
/// The numbers of a drawing that are worth reading.
const POINTS_TOLD: usize = 8;
/// Rows of a sheet one call reads.
pub(super) const ROWS_AT_ONCE: u32 = 100;

pub(crate) fn shelf_tools() -> [OfferedTool; 2] {
    [
        OfferedTool::new(
            OPEN,
            "Reads a file of this conversation: a sheet (xlsx, csv) as cells, from a row, or a \
             text (txt, md, slides) with its version, the pieces of a .board. Of a .zip: what is \
             in it, or with `inside` one of its files.",
            &[
                ("name", text_property("The name of the file")),
                (
                    "from",
                    json!({"type": "integer", "description": "First row, piece or file of a .zip"}),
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
             stays. `ask`: from now on what is written waits for the person's approval.",
            &[
                ("name", text_property("The name of the file")),
                (
                    "cells",
                    json!({"type": "array", "items": {"type": "object"}}),
                ),
                ("text", text_property("The whole new text")),
                ("version", json!({"type": "integer"})),
                ("ask", json!({"type": "boolean"})),
            ],
            &["name"],
        ),
    ]
}

pub(crate) fn board_tool() -> OfferedTool {
    OfferedTool::new(
        DRAW,
        "Draws on a whiteboard (.board). `put`: new pieces, or with the id of one there what \
         changes in it: {\"kind\": note|box|line|draw, \"x\", \"y\", \"w\", \"h\", \"tone\": \
         amber|pink|blue|green|violet|orange|plain, \"text\", \"points\": [x, y, ...] from x, y}. \
         A new note needs only its text.",
        &[
            ("name", text_property("The name of the board")),
            ("put", json!({"type": "array", "items": {"type": "object"}})),
            (
                "remove",
                json!({"type": "array", "items": {"type": "string"}}),
            ),
        ],
        &["name"],
    )
}

pub(crate) fn folder_tool() -> OfferedTool {
    OfferedTool::new(
        FOLDER,
        "Names the files of the project's common folder and those shared with the person, which \
         file_open reads. With `put`, puts a file of this conversation into the common folder.",
        &[(
            "put",
            text_property("The name of a file of this conversation"),
        )],
        &[],
    )
}

#[derive(Debug, Deserialize)]
pub(crate) struct Listing {
    put: Option<String>,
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
    #[serde(default)]
    ask: bool,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Drawing {
    name: String,
    #[serde(default)]
    put: Vec<board::Sketch>,
    #[serde(default)]
    remove: Vec<String>,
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
    #[serde(rename = "folder_files")]
    Folder(Listing),
    #[serde(rename = "board_draw")]
    Draw(Drawing),
}

impl ShelfRequest {
    /// `None` for another tool.
    pub(crate) fn parse(tool: &str, input: &Value) -> Option<Result<Self, String>> {
        own_use(&[OPEN, CHANGE, FOLDER, DRAW], tool, input)
    }

    pub(crate) fn about(&self) -> String {
        match self {
            Self::Open(opening) => opening.name.clone(),
            Self::Change(changing) => changing.name.clone(),
            Self::Folder(listing) => listing.put.clone().unwrap_or_default(),
            Self::Draw(drawing) => drawing.name.clone(),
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
    async fn here(&self, name: &str) -> Result<Option<Attachment>, CoreError> {
        let attachments = self
            .inner
            .store
            .attachments(self.conversation_id.clone())
            .await?;
        Ok(attachments
            .into_iter()
            .rev()
            .find(|file| file.name.eq_ignore_ascii_case(name)))
    }

    /// The file called so: of the conversation, or else one the bot reaches for this person.
    async fn id_called(&self, person: &PersonId, name: &str) -> Result<FileId, CoreError> {
        if let Some(attachment) = self.here(name).await? {
            return id_of(&attachment);
        }
        let reached = self.reached(person).await?;
        let found = reached
            .files
            .into_iter()
            .find(|(_, called)| called.eq_ignore_ascii_case(name));
        found.map(|(id, _)| id).ok_or_else(unknown)
    }

    async fn reached(&self, person: &PersonId) -> Result<BotFiles, CoreError> {
        let store = &self.inner.store;
        let (agent, conversation) = (self.agent.clone(), self.conversation_id.clone());
        let sight = Some(person.clone());
        Ok(store
            .bot_files(person.clone(), sight, agent, conversation)
            .await?)
    }

    /// Lists what is reached beyond the conversation, or puts a file of it in the common folder.
    async fn folder(&self, person: PersonId, put: Option<String>) -> Result<String, CoreError> {
        let Some(name) = put.filter(|name| !name.is_empty()) else {
            let reached = self.reached(&person).await?;
            let names: Vec<&str> = reached
                .files
                .iter()
                .map(|(_, name)| name.as_str())
                .collect();
            return Ok(match (names.is_empty(), reached.common) {
                (false, _) => marked(&names.join("\n")),
                (true, Some(_)) => "The common folder is empty.".to_owned(),
                (true, None) => "No file is shared here.".to_owned(),
            });
        };
        let id = id_of(&self.here(&name).await?.ok_or_else(unknown)?)?;
        let store = &self.inner.store;
        let conversation = self.conversation_id.clone();
        let folder = store.put_in_common(person, id, conversation, now()).await?;
        self.inner.tell(Event::Files);
        Ok(format!("Put in the folder \"{folder}\"."))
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
            ShelfRequest::Folder(Listing { put }) => self.folder(hand.person, put).await,
            ShelfRequest::Open(Opening { name, from, inside }) => {
                if zipped::is_zip(&name) {
                    let attachment = self.here(&name).await?.ok_or_else(unknown)?;
                    return self.in_zip(&attachment, inside, from).await;
                }
                let id = self.id_called(&hand.person, &name).await?;
                if board::is_named(&name) {
                    let board = core.board(hand.person, sight, id, None, None).await?;
                    return pieces_told(&board.pieces, from);
                }
                if sheets::kind_of(&name).is_none() {
                    let text = core.file_text(&hand.person, sight, id).await?;
                    let version = text.version;
                    // Who may change it goes on from what waits, not from what was approved.
                    let waiting = text.approval.and_then(|approval| approval.pending);
                    let said = match &waiting {
                        Some(_) => " Not approved yet.",
                        None => "",
                    };
                    let text = waiting.unwrap_or(text.text);
                    return Ok(format!("Version {version}.{said}\n{}", marked(&text)));
                }
                let from = from.saturating_sub(1);
                let sheet = core
                    .sheet(&hand, sight, id, 0, (from, ROWS_AT_ONCE), false)
                    .await?;
                Ok(cells_told(sheet.total, from, &sheet.rows))
            }
            ShelfRequest::Change(changing) => {
                let id = self.id_called(&hand.person, &changing.name).await?;
                if changing.ask {
                    let person = hand.person.clone();
                    core.ask_approval(person, sight.clone(), id.clone()).await?;
                }
                if let Some(text) = changing.text {
                    let saved = core
                        .save_text(hand, sight, id.clone(), &text, changing.version)
                        .await?;
                    let mut told = if saved.merged {
                        "Saved. The person had written meanwhile, and both are in it.".to_owned()
                    } else {
                        "Saved.".to_owned()
                    };
                    let approval = self.inner.store.file_approval(id).await?;
                    if approval.is_some_and(|approval| approval.waits()) {
                        told.push_str(" It waits for the person's approval.");
                    }
                    return Ok(told);
                }
                if changing.ask && changing.cells.is_empty() {
                    return Ok("What is written from now on waits for the person.".to_owned());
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
            ShelfRequest::Draw(Drawing { name, put, remove }) => {
                if put.len() + remove.len() > PIECES_AT_ONCE {
                    return Err(CoreError::Invalid("draw at most 60 pieces at a time"));
                }
                let id = self.id_called(&hand.person, &name).await?;
                core.sketch_board(hand, sight, id, put, remove).await?;
                Ok("Drawn.".to_owned())
            }
        }
    }
}

fn unknown() -> CoreError {
    CoreError::Invalid("there is no file of this name in the conversation or shared with it")
}

/// What a bot reaches beyond a conversation, for the person it is answering; nothing when it
/// answers nobody in particular.
pub(crate) async fn reach_of(
    inner: &Inner,
    sight: Sight,
    agent: anarchy_store::AgentId,
    conversation: ConversationId,
) -> BotFiles {
    let Some(person) = sight.clone() else {
        return BotFiles::default();
    };
    let found = inner
        .store
        .bot_files(person, sight, agent, conversation)
        .await;
    found.unwrap_or_else(|error| {
        log("could not read the files shared", &error);
        BotFiles::default()
    })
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

/// The pieces of a board from the one numbered `from`, as they are written.
fn pieces_told(pieces: &[BoardPiece], from: u32) -> Result<String, CoreError> {
    let from = usize::try_from(from.saturating_sub(1)).unwrap_or(usize::MAX);
    let some: Vec<BoardPiece> = pieces
        .iter()
        .skip(from)
        .take(BOARD_AT_ONCE)
        .map(|piece| {
            let mut piece = piece.clone();
            if piece.points.len() > POINTS_TOLD {
                piece.points.clear();
            }
            piece
        })
        .collect();
    let written = board::written(&some)?;
    Ok(format!("{} pieces.\n{}", pieces.len(), marked(&written)))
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
        let size = told_size(&[folder_tool()]);
        assert!(size < 500, "{size}");
        let size = told_size(&[board_tool()]);
        assert!(size < 900, "{size}");

        let input = json!({"name": "a.csv", "cells": [{"at": "B3", "value": 640}]});
        let request = ShelfRequest::parse(CHANGE, &input)
            .context("another tool")?
            .map_err(anyhow::Error::msg)?;
        assert_eq!(request.about(), "a.csv");
        Ok(())
    }

    /// Pieces are numbered from 1, as rows are: asking from the first passes over none.
    #[test]
    fn a_board_is_told_from_its_first_piece() -> Result<()> {
        let pieces = board::parse("{\"id\":\"a\",\"kind\":\"note\",\"x\":0,\"y\":0}");
        for from in [0, 1] {
            assert!(pieces_told(&pieces, from)?.contains("\"a\""), "{from}");
        }
        assert!(!pieces_told(&pieces, 2)?.contains("\"a\""));
        Ok(())
    }
}
