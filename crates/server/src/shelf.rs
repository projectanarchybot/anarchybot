//! The commands of the app of files. What each may reach is decided by the core.

use anarchy_core::{CellSaved, Content, Core, CoreError, Hand, SheetView, TextView, Who};
use anarchy_store::{FileId, FileList, FilesAsked, FolderId, Role, ShelfChange};
use serde::Deserialize;

use crate::wire::Payload;

#[derive(Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum FilesCommand {
    /// Answered with the folders of the person and the files asked for.
    Files {
        folder: Option<FolderId>,
        search: Option<String>,
    },
    PutFileFolder {
        id: FolderId,
        name: String,
        parent: Option<FolderId>,
    },
    RemoveFileFolder {
        id: FolderId,
    },
    MoveFile {
        file_id: FileId,
        folder_id: Option<FolderId>,
    },
    /// Some rows of a tab of a sheet.
    Sheet {
        file_id: FileId,
        tab: u32,
        from: u32,
        count: u32,
        /// The person writes decimals with a comma.
        comma: bool,
    },
    SetCell {
        file_id: FileId,
        tab: u32,
        row: u32,
        column: u32,
        value: String,
        /// What the cell showed when they began.
        seen: Option<String>,
        comma: bool,
    },
    UndoCell {
        file_id: FileId,
        comma: bool,
    },
    FileText {
        file_id: FileId,
    },
    SaveText {
        file_id: FileId,
        text: String,
        base: i64,
    },
    RestoreText {
        file_id: FileId,
        seq: i64,
    },
    FileChanges {
        file_id: FileId,
    },
}

impl FilesCommand {
    pub(crate) fn role(&self) -> Role {
        match self {
            // Reading, and one's own folders, which change nothing of the others.
            Self::Files { .. }
            | Self::PutFileFolder { .. }
            | Self::RemoveFileFolder { .. }
            | Self::MoveFile { .. }
            | Self::Sheet { .. }
            | Self::FileText { .. }
            | Self::FileChanges { .. } => Role::Viewer,
            Self::SetCell { .. }
            | Self::UndoCell { .. }
            | Self::SaveText { .. }
            | Self::RestoreText { .. } => Role::Member,
        }
    }
}

/// What one answers with.
pub(crate) enum Done {
    List(FileList),
    Sheet(SheetView),
    Cell(CellSaved),
    Text(TextView),
    Changes(Vec<ShelfChange>),
    Nothing,
}

impl From<Done> for Option<Payload> {
    fn from(done: Done) -> Self {
        Some(match done {
            Done::List(list) => Payload::FileList(list),
            Done::Sheet(sheet) => Payload::Sheet(sheet),
            Done::Cell(saved) => Payload::CellSaved(saved),
            Done::Text(text) => Payload::TextFile(text),
            Done::Changes(changes) => Payload::FileChanges(changes),
            Done::Nothing => return None,
        })
    }
}

pub(crate) async fn run(core: &Core, who: &Who, command: FilesCommand) -> Result<Done, CoreError> {
    let (person, sight) = (who.person.clone(), who.sight());
    let hand = Hand::person(person.clone());
    Ok(match command {
        FilesCommand::Files { folder, search } => {
            let asked = FilesAsked { folder, search };
            Done::List(core.files(person, sight, asked).await?)
        }
        FilesCommand::PutFileFolder { id, name, parent } => {
            core.put_file_folder(person, id, &name, parent).await?;
            Done::Nothing
        }
        FilesCommand::RemoveFileFolder { id } => {
            core.remove_file_folder(person, id).await?;
            Done::Nothing
        }
        FilesCommand::MoveFile { file_id, folder_id } => {
            core.move_file(person, sight, file_id, folder_id).await?;
            Done::Nothing
        }
        FilesCommand::Sheet {
            file_id,
            tab,
            from,
            count,
            comma,
        } => Done::Sheet(
            core.sheet(&hand, sight, file_id, tab, (from, count), comma)
                .await?,
        ),
        FilesCommand::SetCell {
            file_id,
            tab,
            row,
            column,
            value,
            seen,
            comma,
        } => {
            let cell = ((row, column), Content::Typed(value));
            let saved = core
                .set_cells(
                    &hand,
                    sight,
                    file_id,
                    tab,
                    vec![cell],
                    seen.as_deref(),
                    comma,
                )
                .await?;
            Done::Cell(saved)
        }
        FilesCommand::UndoCell { file_id, comma } => {
            core.undo_cell(&hand, sight, file_id, comma).await?;
            Done::Nothing
        }
        FilesCommand::FileText { file_id } => {
            Done::Text(core.file_text(&person, sight, file_id).await?)
        }
        FilesCommand::SaveText {
            file_id,
            text,
            base,
        } => Done::Text(core.save_text(hand, sight, file_id, &text, base).await?),
        FilesCommand::RestoreText { file_id, seq } => {
            Done::Text(core.restore_text(hand, sight, file_id, seq).await?)
        }
        FilesCommand::FileChanges { file_id } => {
            Done::Changes(core.file_history(&person, sight, file_id).await?)
        }
    })
}
