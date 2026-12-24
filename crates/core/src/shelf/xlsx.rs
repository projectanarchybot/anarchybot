//! An XLSX file: read into a grid, and one cell written again. Every part of the file this does
//! not understand is copied as it is, and the tab changes only where the cell is. A macro is
//! never kept in what is saved.

use std::{
    collections::HashMap,
    io::{Cursor, Read, Write},
    ops::Range,
};

use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::{
    calc::shifted,
    grid::{Cell, Format, Grid, MOST_COLUMNS, MOST_ROWS, Merge, Value, address, name_of},
    unreadable,
    xml::{Piece, walk},
};
use crate::{CoreError, making::escaped};

/// What a file may open into. One that packs gigabytes is refused before anything is read.
const MOST_OPENED: u64 = 300 * 1024 * 1024;
const MOST_PARTS: usize = 5_000;
const WORKBOOK: &str = "xl/workbook.xml";
const RELATIONS: &str = "xl/_rels/workbook.xml.rels";
const TYPES: &str = "[Content_Types].xml";
const CHAIN: &str = "xl/calcChain.xml";

#[derive(Debug)]
pub(super) struct Tab {
    pub(super) name: String,
    path: String,
}

#[derive(Debug)]
pub(super) struct Book {
    bytes: Vec<u8>,
    pub(super) tabs: Vec<Tab>,
    strings: Vec<String>,
    /// By the number of a style.
    pub(super) formats: Vec<Format>,
    pub(super) from_1904: bool,
    macros: bool,
}

/// What takes the place of one cell: a cell, or the very piece of XML that was there before.
pub(super) enum Replacement<'a> {
    Cell(&'a Cell),
    Raw(&'a str),
}

pub(super) struct Patched {
    pub(super) bytes: Vec<u8>,
    /// The piece of XML the cell had, empty when there was none.
    pub(super) before: String,
    /// Something of the file could not be kept: it must not take the place of the original.
    pub(super) lossy: bool,
}

struct FormulaSpan {
    span: Range<usize>,
    text: String,
    shared: Option<String>,
    /// The cells a formula of a block fills, or that share it.
    over: Option<String>,
    array: bool,
}

struct CellSpan {
    column: u32,
    span: Range<usize>,
    style: u32,
    kind: String,
    value: String,
    formula: Option<FormulaSpan>,
}

struct RowSpan {
    number: u32,
    span: Range<usize>,
    cells: Vec<CellSpan>,
}

#[derive(Default)]
struct Layout {
    rows: Vec<RowSpan>,
    data: Range<usize>,
    widths: Vec<Option<f64>>,
    merges: Vec<Merge>,
}

pub(super) fn part(
    archive: &mut ZipArchive<Cursor<&[u8]>>,
    name: &str,
) -> Result<Option<String>, CoreError> {
    let Ok(file) = archive.by_name(name) else {
        return Ok(None);
    };
    let mut text = String::new();
    // What it says of its size may be a lie: no more than the limit is read.
    file.take(MOST_OPENED)
        .read_to_string(&mut text)
        .map_err(|_| unreadable())?;
    Ok(Some(text))
}

pub(super) fn open(bytes: &[u8]) -> Result<ZipArchive<Cursor<&[u8]>>, CoreError> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|_| unreadable())?;
    if archive.len() > MOST_PARTS {
        return Err(CoreError::TooBig);
    }
    let mut opened: u64 = 0;
    for at in 0..archive.len() {
        let size = archive.by_index_raw(at).map_err(|_| unreadable())?.size();
        opened = opened.saturating_add(size);
    }
    if opened > MOST_OPENED {
        return Err(CoreError::TooBig);
    }
    Ok(archive)
}

/// The texts the cells point at.
fn strings(xml: &str) -> Result<Vec<String>, CoreError> {
    let mut all = Vec::new();
    let mut current = String::new();
    let (mut reading, mut phonetic) = (false, false);
    walk(xml, |piece| match piece {
        Piece::Open(tag) => match tag.name() {
            "t" => reading = !phonetic,
            "rPh" => phonetic = true,
            _ => {}
        },
        Piece::Close { name, .. } => match name {
            "t" => reading = false,
            "rPh" => phonetic = false,
            "si" => all.push(std::mem::take(&mut current)),
            _ => {}
        },
        Piece::Text(text) if reading => current.push_str(text),
        Piece::Text(_) => {}
    })?;
    Ok(all)
}

fn formats(xml: &str) -> Result<Vec<Format>, CoreError> {
    let mut codes: HashMap<u32, String> = HashMap::new();
    let mut used = Vec::new();
    let mut styles = false;
    walk(xml, |piece| match piece {
        Piece::Open(tag) => {
            let id = || tag.attribute("numFmtId").and_then(|id| id.parse().ok());
            match tag.name() {
                "numFmt" => {
                    if let Some((id, code)) = id().zip(tag.attribute("formatCode")) {
                        codes.insert(id, code);
                    }
                }
                "cellXfs" => styles = true,
                "xf" if styles => used.push(id().unwrap_or(0)),
                _ => {}
            }
        }
        Piece::Close { name, .. } => styles &= name != "cellXfs",
        Piece::Text(_) => {}
    })?;
    Ok(used
        .into_iter()
        .map(|id| Format::of(id, codes.get(&id).map(String::as_str)))
        .collect())
}

/// Where each thing of a tab is, and what it says.
fn layout(xml: &str) -> Result<Layout, CoreError> {
    let mut layout = Layout::default();
    let mut row: Option<RowSpan> = None;
    let mut cell: Option<CellSpan> = None;
    // Which text is being read: of the value, of the formula or written in the cell.
    let mut reading = "";
    let mut too_big = false;
    let mut next_row = 1;
    walk(xml, |piece| match piece {
        Piece::Open(tag) => match tag.name() {
            "col" => {
                let number = |name| tag.attribute(name).and_then(|one| one.parse::<u32>().ok());
                let width = tag.attribute("width").and_then(|one| one.parse().ok());
                if let (Some(from), Some(to)) = (number("min"), number("max")) {
                    let to = to.min(MOST_COLUMNS) as usize;
                    layout.widths.resize(layout.widths.len().max(to), None);
                    for column in from.max(1) as usize..=to {
                        layout.widths[column - 1] = width;
                    }
                }
            }
            "sheetData" => layout.data.start = tag.at,
            "row" => {
                let number = tag.attribute("r").and_then(|one| one.parse().ok());
                let number = number.unwrap_or(next_row);
                too_big |= number > MOST_ROWS || number < next_row;
                next_row = number.saturating_add(1);
                row = Some(RowSpan {
                    number,
                    span: tag.at..tag.at,
                    cells: Vec::new(),
                });
            }
            "c" => {
                let Some(row) = &row else { return };
                let named = tag.attribute("r").and_then(|one| address(&one));
                let after = row.cells.last().map_or(0, |last| last.column + 1);
                let column = named.map_or(after, |(_, column)| column);
                too_big |= column >= MOST_COLUMNS;
                cell = Some(CellSpan {
                    column,
                    span: tag.at..tag.at,
                    style: tag.attribute("s").and_then(|s| s.parse().ok()).unwrap_or(0),
                    kind: tag.attribute("t").unwrap_or_default(),
                    value: String::new(),
                    formula: None,
                });
            }
            "v" => reading = "v",
            "t" => reading = "v",
            "f" => {
                reading = "f";
                if let Some(cell) = &mut cell {
                    let kind = tag.attribute("t").unwrap_or_default();
                    cell.formula = Some(FormulaSpan {
                        span: tag.at..tag.at,
                        text: String::new(),
                        shared: (kind == "shared").then(|| tag.attribute("si")).flatten(),
                        over: tag.attribute("ref"),
                        array: kind == "array",
                    });
                }
            }
            "mergeCell" => {
                let corners = tag.attribute("ref");
                let corners = corners.as_deref().and_then(|one| one.split_once(':'));
                if let Some((from, to)) = corners
                    && let (Some(from), Some(to)) = (address(from), address(to))
                    && to.0 >= from.0
                    && to.1 >= from.1
                {
                    layout.merges.push(Merge {
                        row: from.0,
                        column: from.1,
                        rows: to.0 - from.0 + 1,
                        columns: to.1 - from.1 + 1,
                    });
                }
            }
            _ => {}
        },
        Piece::Close { name, end } => match name {
            "v" | "t" => reading = "",
            "f" => {
                reading = "";
                if let Some(formula) = cell.as_mut().and_then(|cell| cell.formula.as_mut()) {
                    formula.span.end = end;
                }
            }
            "c" => {
                if let (Some(mut done), Some(row)) = (cell.take(), &mut row) {
                    done.span.end = end;
                    row.cells.push(done);
                }
            }
            "row" => {
                if let Some(mut done) = row.take() {
                    done.span.end = end;
                    layout.rows.push(done);
                }
            }
            "sheetData" => layout.data.end = end,
            _ => {}
        },
        Piece::Text(text) => match (&mut cell, reading) {
            (Some(cell), "v") => cell.value.push_str(text),
            (Some(cell), "f") => {
                if let Some(formula) = &mut cell.formula {
                    formula.text.push_str(text);
                }
            }
            _ => {}
        },
    })?;
    if too_big {
        return Err(CoreError::TooBig);
    }
    Ok(layout)
}

/// The shared formulas of a tab, each with the cell that writes it.
fn shared(layout: &Layout) -> HashMap<&str, (u32, u32, &str)> {
    let cells = layout.rows.iter().flat_map(|row| {
        row.cells
            .iter()
            .map(move |cell| (row.number - 1, cell.column, cell.formula.as_ref()))
    });
    cells
        .filter_map(|(row, column, formula)| {
            let formula = formula.filter(|formula| formula.over.is_some())?;
            let index = formula.shared.as_deref()?;
            Some((index, (row, column, formula.text.as_str())))
        })
        .collect()
}

/// The formula of a cell, moved to it when another writes it.
fn formula_of(
    shared: &HashMap<&str, (u32, u32, &str)>,
    (row, column): (u32, u32),
    formula: &FormulaSpan,
) -> Option<String> {
    if !formula.text.is_empty() {
        return Some(formula.text.clone());
    }
    let (from_row, from_column, text) = shared.get(formula.shared.as_deref()?)?;
    Some(shifted(
        text,
        i64::from(row) - i64::from(*from_row),
        i64::from(column) - i64::from(*from_column),
    ))
}

fn written(cell: &Cell, at: (u32, u32)) -> String {
    let place = name_of(at.0, at.1);
    let style = match cell.style {
        0 => String::new(),
        style => format!(" s=\"{style}\""),
    };
    let open = format!("<c r=\"{place}\"{style}");
    match (&cell.formula, &cell.value) {
        (Some(formula), _) => format!("{open}><f>{}</f></c>", escaped(formula)),
        (None, Value::Empty) => format!("{open}/>"),
        (None, Value::Number(number)) => format!("{open}><v>{number}</v></c>"),
        (None, Value::Bool(truth)) => format!("{open} t=\"b\"><v>{}</v></c>", u8::from(*truth)),
        (None, Value::Text(text) | Value::Error(text)) => format!(
            "{open} t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>",
            escaped(text)
        ),
    }
}

/// An element that holds others, written whole even when it closed itself.
fn with_inside(xml: &str, element: &Range<usize>, name: &str, inside: &str) -> String {
    let open = xml[element.clone()].trim_end_matches("/>");
    format!("{open}>{inside}</{name}>")
}

/// The changes of a tab that put `new` in the cell, what was there, and whether something is
/// lost.
fn edits(
    xml: &str,
    layout: &Layout,
    at: (u32, u32),
    new: &str,
) -> (Vec<(Range<usize>, String)>, String, bool) {
    let mut edits = Vec::new();
    let mut lossy = false;
    let number = at.0 + 1;
    let row = layout.rows.iter().find(|row| row.number == number);
    let cell = row.and_then(|row| row.cells.iter().find(|cell| cell.column == at.1));
    let before = cell.map_or("", |cell| &xml[cell.span.clone()]).to_owned();

    // A block formula that fills this cell cannot go on filling it.
    let formulas = layout.rows.iter().flat_map(|row| &row.cells);
    for master in formulas.filter_map(|cell| cell.formula.as_ref().filter(|f| f.array)) {
        let corners = master.over.as_deref().unwrap_or_default();
        let (from, to) = corners.split_once(':').unwrap_or((corners, corners));
        if let (Some(from), Some(to)) = (address(from), address(to))
            && (from.0..=to.0).contains(&at.0)
            && (from.1..=to.1).contains(&at.1)
        {
            lossy = true;
            let replaced = cell
                .is_some_and(|cell| cell.formula.as_ref().is_some_and(|f| f.span == master.span));
            if !replaced {
                edits.push((master.span.clone(), String::new()));
            }
        }
    }
    // The others that share the formula of this cell write their own from now on.
    if let Some(index) = cell
        .and_then(|cell| cell.formula.as_ref())
        .filter(|formula| formula.over.is_some() && !formula.array)
        .and_then(|formula| formula.shared.as_deref())
    {
        let shared = shared(layout);
        for row in &layout.rows {
            for other in &row.cells {
                let place = (row.number - 1, other.column);
                let Some(formula) = &other.formula else {
                    continue;
                };
                if place == at || formula.shared.as_deref() != Some(index) {
                    continue;
                }
                if let Some(own) = formula_of(&shared, place, formula) {
                    edits.push((formula.span.clone(), format!("<f>{}</f>", escaped(&own))));
                }
            }
        }
    }

    match (row, cell) {
        (_, Some(cell)) => edits.push((cell.span.clone(), new.to_owned())),
        (Some(row), None) => match row.cells.iter().find(|cell| cell.column > at.1) {
            Some(next) => edits.push((next.span.start..next.span.start, new.to_owned())),
            None if xml[row.span.clone()].ends_with("/>") => {
                let whole = with_inside(xml, &row.span, "row", new);
                edits.push((row.span.clone(), whole));
            }
            None => {
                let close = xml[row.span.clone()].rfind("</").unwrap_or(0) + row.span.start;
                edits.push((close..close, new.to_owned()));
            }
        },
        (None, None) => {
            let whole = format!("<row r=\"{number}\">{new}</row>");
            match layout.rows.iter().find(|row| row.number > number) {
                Some(next) => edits.push((next.span.start..next.span.start, whole)),
                None if xml[layout.data.clone()].ends_with("/>") => {
                    let whole = with_inside(xml, &layout.data, "sheetData", &whole);
                    edits.push((layout.data.clone(), whole));
                }
                None => {
                    let data = &xml[layout.data.clone()];
                    let close = data.rfind("</").unwrap_or(0) + layout.data.start;
                    edits.push((close..close, whole));
                }
            }
        }
    }
    edits.sort_by_key(|(span, _)| (span.start, span.end));
    (edits, before, lossy)
}

fn applied(xml: &str, edits: Vec<(Range<usize>, String)>) -> String {
    let mut done = String::with_capacity(xml.len());
    let mut from = 0;
    for (span, text) in edits {
        if span.start < from {
            continue;
        }
        done.push_str(&xml[from..span.start]);
        done.push_str(&text);
        from = span.end;
    }
    done.push_str(&xml[from..]);
    done
}

/// Asks whoever opens the file to count every formula again, as one of them may read the cell.
fn counted_again(workbook: &str) -> String {
    if workbook.contains("fullCalcOnLoad") {
        return workbook.to_owned();
    }
    if workbook.contains("<calcPr") {
        return workbook.replacen("<calcPr", "<calcPr fullCalcOnLoad=\"1\"", 1);
    }
    let after = ["</definedNames>", "</sheets>"]
        .iter()
        .find_map(|mark| workbook.find(mark).map(|at| at + mark.len()));
    match after {
        Some(at) => {
            let (before, rest) = workbook.split_at(at);
            format!("{before}<calcPr fullCalcOnLoad=\"1\"/>{rest}")
        }
        None => workbook.to_owned(),
    }
}

/// An XML list without the elements that hold `mark` in an attribute.
fn without(xml: &str, mark: &str) -> String {
    let mut kept = String::with_capacity(xml.len());
    let mut rest = xml;
    while let Some(found) = rest.find(mark) {
        let Some(start) = rest[..found].rfind('<') else {
            break;
        };
        let Some(end) = rest[found..].find("/>") else {
            break;
        };
        kept.push_str(&rest[..start]);
        rest = &rest[found + end + 2..];
    }
    kept.push_str(rest);
    kept
}

impl Book {
    pub(super) fn open(bytes: Vec<u8>) -> Result<Self, CoreError> {
        let mut archive = open(&bytes)?;
        let workbook = part(&mut archive, WORKBOOK)?.ok_or_else(unreadable)?;
        let relations = part(&mut archive, RELATIONS)?.ok_or_else(unreadable)?;
        let mut targets = HashMap::new();
        walk(&relations, |piece| {
            if let Piece::Open(tag) = piece
                && let Some((id, target)) = tag.attribute("Id").zip(tag.attribute("Target"))
            {
                let path = match target.strip_prefix('/') {
                    Some(rooted) => rooted.to_owned(),
                    None => format!("xl/{target}"),
                };
                targets.insert(id, path);
            }
        })?;
        let mut tabs = Vec::new();
        let mut from_1904 = false;
        walk(&workbook, |piece| {
            if let Piece::Open(tag) = piece {
                match tag.name() {
                    "workbookPr" => {
                        let said = tag.attribute("date1904");
                        from_1904 = matches!(said.as_deref(), Some("1" | "true"));
                    }
                    "sheet" => {
                        let id = tag.attribute("id");
                        let path = id.and_then(|id| targets.get(&id).cloned());
                        if let Some((name, path)) = tag.attribute("name").zip(path) {
                            tabs.push(Tab { name, path });
                        }
                    }
                    _ => {}
                }
            }
        })?;
        if tabs.is_empty() {
            return Err(unreadable());
        }
        let strings = match part(&mut archive, "xl/sharedStrings.xml")? {
            Some(xml) => strings(&xml)?,
            None => Vec::new(),
        };
        let formats = match part(&mut archive, "xl/styles.xml")? {
            Some(xml) => formats(&xml)?,
            None => Vec::new(),
        };
        let macros = archive
            .file_names()
            .flatten()
            .any(|name| name.ends_with("vbaProject.bin"));
        drop(archive);
        Ok(Self {
            bytes,
            tabs,
            strings,
            formats,
            from_1904,
            macros,
        })
    }

    pub(super) fn has_macros(&self) -> bool {
        self.macros
    }

    pub(super) fn format(&self, style: u32) -> Format {
        self.formats
            .get(style as usize)
            .cloned()
            .unwrap_or_default()
    }

    fn tab(&self, tab: u32) -> Result<String, CoreError> {
        let path = &self.tabs.get(tab as usize).ok_or_else(unreadable)?.path;
        part(&mut open(&self.bytes)?, path)?.ok_or_else(unreadable)
    }

    pub(super) fn grid(&self, tab: u32) -> Result<Grid, CoreError> {
        let layout = layout(&self.tab(tab)?)?;
        let shared = shared(&layout);
        let mut grid = Grid {
            widths: layout.widths.clone(),
            merges: layout.merges.clone(),
            ..Grid::default()
        };
        for row in &layout.rows {
            for cell in &row.cells {
                let place = (row.number - 1, cell.column);
                let value = match cell.kind.as_str() {
                    _ if cell.value.is_empty() => Value::Empty,
                    "s" => {
                        let at = cell.value.trim().parse::<usize>().ok();
                        let text = at.and_then(|at| self.strings.get(at));
                        Value::Text(text.cloned().unwrap_or_default())
                    }
                    "str" | "inlineStr" | "d" => Value::Text(cell.value.clone()),
                    "b" => Value::Bool(cell.value.trim() == "1"),
                    "e" => Value::Error(cell.value.clone()),
                    _ => match cell.value.trim().parse() {
                        Ok(number) => Value::Number(number),
                        Err(_) => Value::Text(cell.value.clone()),
                    },
                };
                let formula = cell.formula.as_ref();
                let formula = formula.and_then(|one| formula_of(&shared, place, one));
                grid.set(
                    place.0,
                    place.1,
                    Cell {
                        value,
                        formula,
                        style: cell.style,
                    },
                );
            }
        }
        Ok(grid)
    }

    /// The file with one cell of one tab replaced.
    pub(super) fn patched(
        &self,
        tab: u32,
        at: (u32, u32),
        replacement: Replacement<'_>,
    ) -> Result<Patched, CoreError> {
        let xml = self.tab(tab)?;
        let layout = layout(&xml)?;
        let new = match replacement {
            Replacement::Cell(cell) => written(cell, at),
            // Nothing was there: the cell is emptied.
            Replacement::Raw("") => written(&Cell::default(), at),
            Replacement::Raw(raw) => raw.to_owned(),
        };
        let (edits, before, lossy) = edits(&xml, &layout, at, &new);
        let tab_xml = applied(&xml, edits);
        let path = &self.tabs[tab as usize].path;
        let bytes = self.zipped(path, &tab_xml)?;
        Ok(Patched {
            bytes,
            before,
            lossy: lossy || self.macros,
        })
    }

    fn zipped(&self, path: &str, tab: &str) -> Result<Vec<u8>, CoreError> {
        let mut archive = open(&self.bytes)?;
        let unwritten =
            |error: zip::result::ZipError| CoreError::Files(std::io::Error::other(error));
        let mut changed = HashMap::from([(path.to_owned(), tab.to_owned())]);
        if let Some(workbook) = part(&mut archive, WORKBOOK)? {
            changed.insert(WORKBOOK.to_owned(), counted_again(&workbook));
        }
        // The order of counting names cells that may no longer have a formula: it is made again
        // by whoever opens the file, as the macros that are left out are not.
        let mut left_out = vec![CHAIN];
        if let Some(mut relations) = part(&mut archive, RELATIONS)? {
            relations = without(&relations, "calcChain.xml");
            if self.macros {
                relations = without(&relations, "vbaProject.bin");
                left_out.push("xl/vbaProject.bin");
            }
            changed.insert(RELATIONS.to_owned(), relations);
        }
        if let Some(mut types) = part(&mut archive, TYPES)? {
            types = without(&types, "/xl/calcChain.xml");
            if self.macros {
                types = without(&types, "Extension=\"bin\"").replace(
                    "application/vnd.ms-excel.sheet.macroEnabled.main+xml",
                    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml",
                );
                types = without(&types, "vbaProject");
            }
            changed.insert(TYPES.to_owned(), types);
        }

        let mut written = ZipWriter::new(Cursor::new(Vec::new()));
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for at in 0..archive.len() {
            let file = archive.by_index_raw(at).map_err(unwritten)?;
            let name = file.name().map_err(unwritten)?.into_owned();
            if left_out.contains(&name.as_str()) || (self.macros && name.contains("vbaProject")) {
                continue;
            }
            match changed.get(&name) {
                Some(xml) => {
                    drop(file);
                    written.start_file(name, options).map_err(unwritten)?;
                    written.write_all(xml.as_bytes())?;
                }
                None => written.raw_copy_file(file).map_err(unwritten)?,
            }
        }
        Ok(written.finish().map_err(unwritten)?.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;

    fn packed(parts: &[(&str, &str)]) -> Result<Vec<u8>> {
        let mut written = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, content) in parts {
            written.start_file(*name, SimpleFileOptions::default())?;
            written.write_all(content.as_bytes())?;
        }
        Ok(written.finish()?.into_inner())
    }

    const TAB: &str = concat!(
        "<worksheet><sheetData><row r=\"1\"><c r=\"A1\" s=\"0\"><v>1</v></c></row>",
        "</sheetData><mergeCells><mergeCell ref=\"B1:C2\"/></mergeCells></worksheet>",
    );

    fn book(extra: &[(&str, &str)]) -> Result<Book> {
        let mut parts = vec![
            (
                WORKBOOK,
                "<workbook><workbookPr date1904=\"1\"/><sheets><sheet name=\"Um\" r:id=\"r1\"/>\
                 </sheets></workbook>",
            ),
            (
                RELATIONS,
                "<Relationships><Relationship Id=\"r1\" Target=\"worksheets/sheet1.xml\"/>\
                 </Relationships>",
            ),
            ("xl/worksheets/sheet1.xml", TAB),
        ];
        parts.extend_from_slice(extra);
        Ok(Book::open(packed(&parts)?)?)
    }

    fn part_of(bytes: &[u8], name: &str) -> Result<Option<String>> {
        Ok(part(&mut open(bytes)?, name)?)
    }

    #[test]
    fn what_is_not_understood_is_still_there_after_a_change() -> Result<()> {
        let book = book(&[("xl/charts/chart1.xml", "<chart>kept</chart>")])?;
        assert!(book.from_1904);
        assert_eq!(book.grid(0)?.merges.len(), 1);

        let cell = Cell {
            value: Value::Number(2.0),
            ..Cell::default()
        };
        let done = book.patched(0, (0, 0), Replacement::Cell(&cell))?;
        assert!(!done.lossy);
        let chart = part_of(&done.bytes, "xl/charts/chart1.xml")?;
        assert_eq!(chart.as_deref(), Some("<chart>kept</chart>"));
        let tab = part_of(&done.bytes, "xl/worksheets/sheet1.xml")?.context("the tab")?;
        assert!(tab.contains("<v>2</v>") && tab.contains("mergeCell ref=\"B1:C2\""));
        Ok(())
    }

    #[test]
    fn a_macro_is_never_saved_and_the_change_goes_to_a_copy() -> Result<()> {
        let book = book(&[("xl/vbaProject.bin", "run")])?;
        assert!(book.has_macros());

        let done = book.patched(0, (0, 0), Replacement::Cell(&Cell::default()))?;
        assert!(done.lossy);
        assert_eq!(part_of(&done.bytes, "xl/vbaProject.bin")?, None);
        Ok(())
    }

    #[test]
    fn a_file_that_opens_to_too_much_is_refused_before_it_is_read() -> Result<()> {
        let mut written = ZipWriter::new(Cursor::new(Vec::new()));
        written.start_file(WORKBOOK, SimpleFileOptions::default())?;
        let nothing = vec![0; 1024 * 1024];
        for _ in 0..=MOST_OPENED / (1024 * 1024) {
            written.write_all(&nothing)?;
        }
        let bytes = written.finish()?.into_inner();
        assert!(matches!(Book::open(bytes), Err(CoreError::TooBig)));
        Ok(())
    }
}
