//! A sheet at the side: the rows on the screen, one cell written at a time, and going back.

use std::{sync::Arc, time::SystemTime};

use anarchy_store::{FileId, KeptFile, ShelfChange, Sight, StoreError};
use serde::Serialize;

use super::{
    Hand, Opened,
    calc::Counting,
    csv::Table,
    grid::{Cell, Format, Grid, Merge, Value, Written, name_of},
    unreadable,
    xlsx::{Book, Replacement},
};
use crate::{Core, CoreError, Inner, making};

/// Rows of one request, and cells of a row.
const MOST_ROWS_SHOWN: u32 = 500;
const MOST_COLUMNS_SHOWN: u32 = 100;
/// A file beyond this is not opened as a sheet.
const LARGEST_SHEET: u64 = 50 * 1024 * 1024;
/// Rows the preview of a made sheet shows.
const PREVIEW_ROWS: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Xlsx,
    Csv,
}

/// Whether a file is a sheet, by how its name ends. Its content is told when it is opened.
pub(super) fn kind_of(name: &str) -> Option<Kind> {
    let (_, ending) = name.rsplit_once('.')?;
    match ending.to_ascii_lowercase().as_str() {
        "xlsx" | "xlsm" => Some(Kind::Xlsx),
        "csv" => Some(Kind::Csv),
        _ => None,
    }
}

#[derive(Debug)]
enum Source {
    Xlsx(Book),
    Csv(Table),
}

fn read_source(
    kind: Kind,
    bytes: Vec<u8>,
    tab: u32,
    comma: bool,
) -> Result<(Source, Grid), CoreError> {
    Ok(match kind {
        Kind::Xlsx => {
            let book = Book::open(bytes)?;
            let grid = book.grid(tab)?;
            (Source::Xlsx(book), grid)
        }
        Kind::Csv => {
            let table = Table::open(bytes)?;
            let grid = table.grid(Written { comma });
            (Source::Csv(table), grid)
        }
    })
}

/// The rows of the first tab of a sheet that is held in memory, and how many it has.
pub(super) fn rows_held(
    kind: Kind,
    bytes: Vec<u8>,
    (from, count): (u32, u32),
) -> Result<(u32, Vec<Vec<CellView>>), CoreError> {
    let (source, grid) = read_source(kind, bytes, 0, false)?;
    let loaded = Loaded {
        id: FileId::random(),
        tab: 0,
        comma: false,
        stamp: (0, None),
        source,
        grid,
    };
    Ok(loaded.rows(from, count))
}

/// One tab of one file, as it was read.
#[derive(Debug)]
pub(super) struct Loaded {
    id: FileId,
    tab: u32,
    comma: bool,
    stamp: (u64, Option<SystemTime>),
    source: Source,
    pub(super) grid: Grid,
}

impl Loaded {
    fn tabs(&self) -> Vec<String> {
        match &self.source {
            Source::Xlsx(book) => book.tabs.iter().map(|tab| tab.name.clone()).collect(),
            Source::Csv(_) => Vec::new(),
        }
    }

    fn format(&self, style: u32) -> Format {
        match &self.source {
            Source::Xlsx(book) => book.format(style),
            Source::Csv(_) => Format::default(),
        }
    }

    /// Its rows from `from`, at most `count`, and how many it has.
    fn rows(&self, from: u32, count: u32) -> (u32, Vec<Vec<CellView>>) {
        let total = u32::try_from(self.grid.rows.len()).unwrap_or(u32::MAX);
        let end = from.saturating_add(count.min(MOST_ROWS_SHOWN)).min(total);
        let columns = self.grid.columns().min(MOST_COLUMNS_SHOWN);
        let mut counting = Counting::new(&self.grid);
        let rows = (from.min(end)..end)
            .map(|row| {
                (0..columns)
                    .map(|column| self.view(&mut counting, row, column))
                    .collect()
            })
            .collect();
        (total, rows)
    }

    fn dates_from_1904(&self) -> bool {
        matches!(&self.source, Source::Xlsx(book) if book.from_1904)
    }

    /// What is shown of a cell, its formula counted.
    fn view(&self, counting: &mut Counting<'_>, row: u32, column: u32) -> CellView {
        let written = Written { comma: self.comma };
        let Some(cell) = self.grid.cell(row, column) else {
            return CellView::default();
        };
        let value = match &cell.formula {
            Some(_) => counting.value(row, column),
            None => cell.value.clone(),
        };
        let format = self.format(cell.style);
        let shown = match &cell.formula {
            // A formula nothing counted says itself.
            Some(formula) if value == Value::Empty => format!("={formula}"),
            _ => written.shown(&value, &format, self.dates_from_1904()),
        };
        let number = matches!(value, Value::Number(_));
        // A file of text keeps its numbers written as they were.
        let shown = match (&self.source, &cell.formula) {
            (Source::Csv(table), None) => {
                let raw = table.raw((row, column));
                let raw = raw.trim_matches('"').trim_start_matches('\u{feff}');
                raw.replace("\"\"", "\"")
            }
            _ => shown,
        };
        let typed = written.typed_back(cell, &format, self.dates_from_1904());
        CellView {
            typed: (typed != shown).then_some(typed),
            shown,
            number,
        }
    }
}

/// The last tab read, so that scrolling a long one reads the file once.
#[derive(Debug, Default)]
pub(crate) struct Cache(Option<Arc<Loaded>>);

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CellView {
    pub shown: String,
    /// What would be typed to get it, when that is not what is shown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub typed: Option<String>,
    /// Numbers sit at the right.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub number: bool,
}

/// The rows of a tab that were asked for, and what surrounds them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SheetView {
    pub id: FileId,
    pub name: String,
    /// The tabs, when the file has several.
    pub tabs: Vec<String>,
    pub tab: u32,
    pub total: u32,
    pub from: u32,
    /// In pixels, one for each column.
    pub widths: Vec<usize>,
    pub merges: Vec<Merge>,
    pub rows: Vec<Vec<CellView>>,
    /// The latest change.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changed: Option<ShelfChange>,
    /// A change cannot take the place of the file: it is saved as a copy.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub copies: bool,
}

/// What a save did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CellSaved {
    /// The file that now holds the change: another one when the original could not be kept whole.
    pub id: FileId,
    pub copy: bool,
    /// What another had written there since the person looked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub over: Option<String>,
}

/// What a cell is to hold.
#[derive(Debug, Clone)]
pub enum Content {
    /// As the person typed it.
    Typed(String),
    /// A text, whatever it begins with.
    Text(String),
    Number(f64),
    Formula(String),
}

fn content_of(
    content: &Content,
    written: Written,
    style: u32,
) -> Result<(Cell, String), CoreError> {
    let cell = match content {
        Content::Typed(text) => written.typed(text, style)?,
        Content::Text(text) => Cell {
            value: Value::Text(text.clone()),
            style,
            ..Cell::default()
        },
        Content::Number(number) => Cell {
            value: Value::Number(*number),
            style,
            ..Cell::default()
        },
        Content::Formula(formula) => {
            making::check_formula(formula)?;
            Cell {
                formula: Some(formula.clone()),
                style,
                ..Cell::default()
            }
        }
    };
    let said = written.typed_back(&cell, &Format::default(), false);
    Ok((cell, said))
}

impl Inner {
    /// One tab of a sheet, read again only when the file changed.
    pub(super) async fn load(
        &self,
        cache: &mut Cache,
        opened: &Opened,
        tab: u32,
        comma: bool,
    ) -> Result<Arc<Loaded>, CoreError> {
        let kind = kind_of(&opened.kept.name).ok_or_else(unreadable)?;
        let found = tokio::fs::metadata(&opened.path).await?;
        if found.len() > LARGEST_SHEET {
            return Err(CoreError::TooBig);
        }
        let stamp = (found.len(), found.modified().ok());
        if let Some(loaded) = &cache.0
            && loaded.id == opened.kept.id
            && (loaded.tab, loaded.comma, loaded.stamp) == (tab, comma, stamp)
        {
            return Ok(Arc::clone(loaded));
        }
        let bytes = tokio::fs::read(&opened.path).await?;
        let id = opened.kept.id.clone();
        let loaded = tokio::task::spawn_blocking(move || {
            let (source, grid) = read_source(kind, bytes, tab, comma)?;
            Ok::<_, CoreError>(Loaded {
                id,
                tab,
                comma,
                stamp,
                source,
                grid,
            })
        })
        .await
        .map_err(|_| StoreError::Stopped)??;
        let loaded = Arc::new(loaded);
        cache.0 = Some(Arc::clone(&loaded));
        Ok(loaded)
    }

    /// The file with one cell replaced, what was there and whether something is lost.
    /// Puts `bytes` in place of the file and reads it again, for its size and its words.
    async fn rewritten(
        &self,
        cache: &mut Cache,
        opened: &Opened,
        tab: u32,
        comma: bool,
        bytes: &[u8],
    ) -> Result<(i64, String), CoreError> {
        self.replace(opened, bytes).await?;
        let loaded = self.load(cache, opened, tab, comma).await?;
        self.refresh_preview(opened, &loaded).await?;
        let size = i64::try_from(bytes.len()).map_err(|_| CoreError::TooBig)?;
        Ok((size, Inner::sheet_words(&loaded.grid)))
    }

    fn patched(
        loaded: &Loaded,
        at: (u32, u32),
        replacement: Replacement<'_>,
    ) -> Result<(Vec<u8>, String, bool), CoreError> {
        Ok(match &loaded.source {
            Source::Xlsx(book) => {
                let done = book.patched(loaded.tab, at, replacement)?;
                (done.bytes, done.before, done.lossy)
            }
            Source::Csv(table) => {
                let raw = match replacement {
                    Replacement::Cell(cell) => {
                        let text = Written {
                            comma: loaded.comma,
                        }
                        .typed_back(cell, &Format::default(), false);
                        table.field(&text)
                    }
                    Replacement::Raw(raw) => raw.to_owned(),
                };
                let before = table.raw(at).to_owned();
                (table.patched(at, &raw), before, table.foreign)
            }
        })
    }

    /// The words of a sheet, and what a made one shows of itself on the screen.
    fn sheet_words(grid: &Grid) -> String {
        let mut words = String::new();
        for row in &grid.rows {
            for cell in row {
                if let Value::Text(text) = &cell.value {
                    words.push_str(text);
                    words.push(' ');
                }
            }
            if words.len() > super::INDEXED {
                break;
            }
        }
        words
    }

    /// The preview of a made sheet goes on saying what is in it.
    async fn refresh_preview(&self, opened: &Opened, loaded: &Loaded) -> Result<(), CoreError> {
        if !opened.kept.made || !matches!(loaded.source, Source::Xlsx(_)) {
            return Ok(());
        }
        let mut counting = Counting::new(&loaded.grid);
        let rows = (0..loaded.grid.rows.len().min(PREVIEW_ROWS))
            .map(|row| {
                (0..loaded.grid.columns())
                    .map(|column| {
                        let row = u32::try_from(row).unwrap_or(0);
                        loaded.view(&mut counting, row, column).shown
                    })
                    .collect()
            })
            .collect();
        let preview = opened.path.with_extension("md");
        tokio::fs::write(&preview, making::table_preview(rows)).await?;
        Ok(())
    }
}

impl Core {
    /// The rows of a tab from `from`.
    ///
    /// # Errors
    ///
    /// Fails when there is no such file, or it cannot be read as a sheet.
    pub async fn sheet(
        &self,
        hand: &Hand,
        sight: Sight,
        id: FileId,
        tab: u32,
        (from, count): (u32, u32),
        comma: bool,
    ) -> Result<SheetView, CoreError> {
        let opened = self.file_of(&hand.person, sight, id, None).await?;
        let mut cache = self.inner.shelf.lock().await;
        let loaded = self.inner.load(&mut cache, &opened, tab, comma).await?;
        let history = self
            .inner
            .store
            .shelf_changes(opened.kept.id.clone())
            .await?;
        let grid = &loaded.grid;
        let (total, rows) = loaded.rows(from, count);
        let end = from.saturating_add(count.min(MOST_ROWS_SHOWN)).min(total);
        let columns = grid.columns().min(MOST_COLUMNS_SHOWN);
        let merges = grid.merges.iter().filter(|merge| {
            merge.row < end && merge.row + merge.rows > from && merge.column < columns
        });
        let copies = match &loaded.source {
            Source::Xlsx(book) => book.has_macros(),
            Source::Csv(table) => table.foreign,
        };
        Ok(SheetView {
            id: opened.kept.id.clone(),
            name: opened.kept.name.clone(),
            tabs: loaded.tabs(),
            tab,
            total,
            from,
            widths: grid.pixels().into_iter().take(columns as usize).collect(),
            merges: merges.copied().collect(),
            rows,
            changed: history.into_iter().next(),
            copies,
        })
    }

    /// Writes some cells of a tab, one change each. `seen` is what the person was looking at in
    /// the only one, to say when another wrote there meanwhile.
    ///
    /// # Errors
    ///
    /// Fails when there is no such file or cell, or it cannot be written.
    #[expect(clippy::too_many_arguments, reason = "where, what and who")]
    pub async fn set_cells(
        &self,
        hand: &Hand,
        sight: Sight,
        id: FileId,
        tab: u32,
        cells: Vec<((u32, u32), Content)>,
        seen: Option<&str>,
        comma: bool,
    ) -> Result<CellSaved, CoreError> {
        let agent = hand.agent.as_ref();
        let mut opened = self.file_of(&hand.person, sight.clone(), id, agent).await?;
        opened.writable()?;
        let mut cache = self.inner.shelf.lock().await;
        let mut saved = CellSaved {
            id: opened.kept.id.clone(),
            copy: false,
            over: None,
        };
        for (at, content) in cells {
            let loaded = self.inner.load(&mut cache, &opened, tab, comma).await?;
            if loaded
                .grid
                .merges
                .iter()
                .any(|merge| merge.covers(at.0, at.1))
            {
                return Err(CoreError::Invalid(
                    "this cell is part of a joined one: write in its first",
                ));
            }
            let style = loaded.grid.cell(at.0, at.1).map_or(0, |cell| cell.style);
            if let Some(seen) = seen {
                let mut counting = Counting::new(&loaded.grid);
                let now = loaded.view(&mut counting, at.0, at.1);
                if now.shown != seen {
                    saved.over = Some(now.shown);
                }
            }
            let written = Written { comma };
            let (cell, said) = content_of(&content, written, style)?;
            let (bytes, before, lossy) = Inner::patched(&loaded, at, Replacement::Cell(&cell))?;
            if lossy {
                let name = copy_name(&opened.kept, comma);
                let id = self.keep_copy(hand, &opened, name, &bytes).await?;
                opened = self
                    .file_of(&hand.person, sight.clone(), id.clone(), agent)
                    .await?;
                saved.id = id;
                saved.copy = true;
            }
            let mut change = hand.change(opened.kept.id.clone(), before, said);
            change.tab = tab;
            change.cell = Some(name_of(at.0, at.1));
            let (size, words) = self
                .inner
                .rewritten(&mut cache, &opened, tab, comma, &bytes)
                .await?;
            self.inner
                .store
                .record_change(change, size, Some(words), crate::now())
                .await?;
        }
        self.inner
            .told_file(opened.kept.conversation_id.clone())
            .await?;
        Ok(saved)
    }

    /// Takes back the latest change to a cell.
    ///
    /// # Errors
    ///
    /// Fails when there is nothing to take back, or it cannot be written.
    pub async fn undo_cell(
        &self,
        hand: &Hand,
        sight: Sight,
        id: FileId,
        comma: bool,
    ) -> Result<(), CoreError> {
        let agent = hand.agent.as_ref();
        let opened = self.file_of(&hand.person, sight, id, agent).await?;
        opened.writable()?;
        let mut cache = self.inner.shelf.lock().await;
        let history = self
            .inner
            .store
            .shelf_changes(opened.kept.id.clone())
            .await?;
        let (change, at) = history
            .iter()
            .find_map(|change| {
                let at = change.cell.as_deref().and_then(super::grid::address)?;
                Some((change, at))
            })
            .ok_or(StoreError::NotFound("change"))?;
        let loaded = self
            .inner
            .load(&mut cache, &opened, change.tab, comma)
            .await?;
        let (bytes, ..) = Inner::patched(&loaded, at, Replacement::Raw(&change.before))?;
        let (size, words) = self
            .inner
            .rewritten(&mut cache, &opened, change.tab, comma, &bytes)
            .await?;
        self.inner
            .store
            .record_undone(opened.kept.id.clone(), change.seq, size, Some(words))
            .await?;
        self.inner
            .told_file(opened.kept.conversation_id.clone())
            .await
    }
}

/// The name of the copy a change is saved in.
fn copy_name(kept: &KeptFile, comma: bool) -> String {
    let (stem, ending) = kept.name.rsplit_once('.').unwrap_or((&kept.name, "xlsx"));
    let ending = if ending.eq_ignore_ascii_case("xlsm") {
        "xlsx"
    } else {
        ending
    };
    let copy = if comma { "cópia" } else { "copy" };
    format!("{stem} ({copy}).{ending}")
}
