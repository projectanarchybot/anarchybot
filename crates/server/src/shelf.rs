//! The commands of the app of files. What each may reach is decided by the core.

use anarchy_core::{
    BoardPiece, BoardView, CellSaved, Content, Core, CoreError, Hand, Secret, SheetView, ShownLink,
    SlidesView, TextView, Who,
};
use anarchy_store::{
    FileId, FileList, FileSharing, FilesAsked, FolderId, Mark, ProjectId, Role, Shared,
    ShelfChange, Thing,
};
use serde::{Deserialize, Serialize};

use crate::{public, wire::Payload};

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
    /// From now on what is written in a text waits for the yes of who asks.
    AskApproval {
        file_id: FileId,
    },
    /// Yes to the version whose latest change is `seq`, which was read.
    ApproveFile {
        file_id: FileId,
        seq: i64,
    },
    AskAdjustment {
        file_id: FileId,
        note: String,
    },
    DropApproval {
        file_id: FileId,
    },
    /// How far down a text the person was, from 0 to 1.
    KeepPlace {
        file_id: FileId,
        place: f64,
    },
    /// A text as slides; `waiting`, the version that waits for a yes.
    FileSlides {
        file_id: FileId,
        #[serde(default)]
        waiting: bool,
    },
    /// A board, or what of it changed since a version. `at` is where the pointer is.
    FileBoard {
        file_id: FileId,
        since: Option<u64>,
        at: Option<(i32, i32)>,
    },
    ChangeBoard {
        file_id: FileId,
        #[serde(default)]
        put: Vec<BoardPiece>,
        #[serde(default)]
        removed: Vec<String>,
    },
    /// The folder where every bot of a project puts and takes.
    MakeCommonFolder {
        project_id: ProjectId,
    },
    TakeFromCommon {
        file_id: FileId,
        folder_id: FolderId,
    },
    /// Makes a file or a folder a favourite of who asks, or no longer one.
    MarkFile {
        id: FileId,
        folder: bool,
        favourite: bool,
    },
    OpenedFile {
        id: FileId,
        folder: bool,
    },
    /// Who sees and who changes a file or a folder.
    FileAccess {
        id: FileId,
        folder: bool,
    },
    SetFileAccess {
        id: FileId,
        folder: bool,
        entries: Vec<Shared>,
    },
    /// The link of a file or a folder, when whoever asks made one.
    FileLink {
        id: FileId,
        folder: bool,
    },
    LinkFile {
        id: FileId,
        folder: bool,
        /// Zero does not end. Absent leaves what there is, and a new one lasts 7.
        days: Option<u32>,
        /// Absent leaves what there is, and empty takes it away.
        password: Option<Secret>,
    },
    UnlinkFile {
        id: FileId,
        folder: bool,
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
            | Self::FileChanges { .. }
            | Self::KeepPlace { .. }
            | Self::FileSlides { .. }
            | Self::FileBoard { .. }
            | Self::MarkFile { .. }
            | Self::OpenedFile { .. }
            | Self::FileAccess { .. } => Role::Viewer,
            Self::SetCell { .. }
            | Self::UndoCell { .. }
            | Self::SaveText { .. }
            | Self::RestoreText { .. }
            | Self::AskApproval { .. }
            | Self::ApproveFile { .. }
            | Self::AskAdjustment { .. }
            | Self::DropApproval { .. }
            | Self::ChangeBoard { .. }
            | Self::MakeCommonFolder { .. }
            | Self::TakeFromCommon { .. }
            | Self::SetFileAccess { .. }
            | Self::FileLink { .. }
            | Self::LinkFile { .. }
            | Self::UnlinkFile { .. } => Role::Member,
        }
    }
}

/// Whether a link can be made here, and the one there is.
#[derive(Debug, Serialize)]
pub(crate) struct LinkState {
    /// False while the program is reached from this machine alone.
    linkable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    link: Option<SentLink>,
}

/// A link to a file or a folder, as who made it sees it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SentLink {
    link: String,
    /// Absent for one that does not end.
    #[serde(skip_serializing_if = "Option::is_none")]
    until: Option<i64>,
    password: bool,
    /// Times it was opened, and when last.
    opened: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    opened_at: Option<i64>,
}

impl SentLink {
    fn new(outside: &str, shown: ShownLink) -> Self {
        Self {
            link: format!("{outside}{}/{}", public::PUBLIC, shown.token.expose()),
            until: shown.until,
            password: shown.password,
            opened: shown.opened,
            opened_at: shown.opened_at,
        }
    }
}

/// What one answers with.
pub(crate) enum Done {
    List(FileList),
    Sharing(FileSharing),
    Link(LinkState),
    Sheet(SheetView),
    Cell(CellSaved),
    Text(TextView),
    Changes(Vec<ShelfChange>),
    Slides(SlidesView),
    Board(BoardView),
    Nothing,
}

impl From<Done> for Option<Payload> {
    fn from(done: Done) -> Self {
        Some(match done {
            Done::List(list) => Payload::FileList(list),
            Done::Sharing(sharing) => Payload::FileSharing(sharing),
            Done::Link(link) => Payload::FileLink(link),
            Done::Sheet(sheet) => Payload::Sheet(sheet),
            Done::Cell(saved) => Payload::CellSaved(saved),
            Done::Text(text) => Payload::TextFile(text),
            Done::Changes(changes) => Payload::FileChanges(changes),
            Done::Slides(slides) => Payload::Slides(slides),
            Done::Board(board) => Payload::Board(board),
            Done::Nothing => return None,
        })
    }
}

pub(crate) async fn run(
    core: &Core,
    who: &Who,
    command: FilesCommand,
    outside: Option<String>,
) -> Result<Done, CoreError> {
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
        FilesCommand::AskApproval { file_id } => {
            core.ask_approval(person, sight, file_id).await?;
            Done::Nothing
        }
        FilesCommand::ApproveFile { file_id, seq } => {
            core.approve_file(person, sight, file_id, seq).await?;
            Done::Nothing
        }
        FilesCommand::AskAdjustment { file_id, note } => {
            core.ask_adjustment(person, sight, file_id, &note).await?;
            Done::Nothing
        }
        FilesCommand::DropApproval { file_id } => {
            core.drop_approval(person, sight, file_id).await?;
            Done::Nothing
        }
        FilesCommand::KeepPlace { file_id, place } => {
            core.keep_place(person, sight, file_id, place).await?;
            Done::Nothing
        }
        FilesCommand::FileSlides { file_id, waiting } => {
            Done::Slides(core.slides(person, sight, file_id, waiting).await?)
        }
        FilesCommand::FileBoard { file_id, since, at } => {
            Done::Board(core.board(person, sight, file_id, since, at).await?)
        }
        FilesCommand::ChangeBoard {
            file_id,
            put,
            removed,
        } => {
            core.change_board(hand, sight, file_id, put, removed)
                .await?;
            Done::Nothing
        }
        FilesCommand::MakeCommonFolder { project_id } => {
            core.make_common_folder(person, project_id).await?;
            Done::Nothing
        }
        FilesCommand::TakeFromCommon { file_id, folder_id } => {
            core.take_from_common(person, file_id, folder_id).await?;
            Done::Nothing
        }
        FilesCommand::MarkFile {
            id,
            folder,
            favourite,
        } => {
            let thing = Thing { id, folder };
            core.mark_file(person, sight, thing, Mark::Favourite(favourite))
                .await?;
            Done::Nothing
        }
        FilesCommand::OpenedFile { id, folder } => {
            core.mark_file(person, sight, Thing { id, folder }, Mark::Opened)
                .await?;
            Done::Nothing
        }
        FilesCommand::FileAccess { id, folder } => {
            let thing = Thing { id, folder };
            Done::Sharing(core.file_sharing(person, sight, thing).await?)
        }
        FilesCommand::SetFileAccess {
            id,
            folder,
            entries,
        } => {
            let thing = Thing { id, folder };
            core.share_file(person, sight, thing, entries).await?;
            Done::Nothing
        }
        // With no address of the web there is no link to tell of.
        FilesCommand::FileLink { id, folder } => Done::Link(LinkState {
            linkable: outside.is_some(),
            link: match outside {
                Some(outside) => core
                    .file_link(person, sight, Thing { id, folder })
                    .await?
                    .map(|shown| SentLink::new(&outside, shown)),
                None => None,
            },
        }),
        FilesCommand::LinkFile {
            id,
            folder,
            days,
            password,
        } => {
            let Some(outside) = outside else {
                return Err(CoreError::Invalid("the program is only on this machine"));
            };
            let thing = Thing { id, folder };
            let shown = core.link_file(person, sight, thing, days, password).await?;
            Done::Link(LinkState {
                linkable: true,
                link: Some(SentLink::new(&outside, shown)),
            })
        }
        FilesCommand::UnlinkFile { id, folder } => {
            core.unlink_file(person, Thing { id, folder }).await?;
            Done::Nothing
        }
    })
}
