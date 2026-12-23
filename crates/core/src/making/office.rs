//! What documents and sheets share: an archive of XML files, with no macro and nothing outside
//! it, and the document itself (DOCX).

use std::{
    fmt::Write as _,
    io::{Cursor, Write as _},
};

use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use super::Block;
use crate::CoreError;

const DECLARATION: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>";
const TYPES: &str = "application/vnd.openxmlformats-officedocument.";
const MAIN_NAMESPACE: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

/// A text as XML carries it, without the characters XML cannot.
pub(crate) fn escaped(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for one in text.chars() {
        match one {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\t' | '\n' => escaped.push(one),
            '\u{fffe}' | '\u{ffff}' => {}
            _ if one < ' ' => {}
            _ => escaped.push(one),
        }
    }
    escaped
}

/// The archive of a file of office: `main` is its main part, of the type `kind`. Each part is a
/// name, its type when its ending does not say it, and its XML.
pub(super) fn zipped(
    main: &str,
    kind: &str,
    parts: &[(&str, Option<&str>, &str)],
) -> Result<Vec<u8>, CoreError> {
    let mut types = format!(
        "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
         <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
         <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
         <Override PartName=\"/{main}\" ContentType=\"{TYPES}{kind}+xml\"/>"
    );
    for (name, kind, _) in parts {
        if let Some(kind) = kind {
            // Writing to a string never fails.
            let _ = write!(
                types,
                "<Override PartName=\"/{name}\" ContentType=\"{TYPES}{kind}+xml\"/>"
            );
        }
    }
    types.push_str("</Types>");
    let relations = format!(
        "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
         <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"{main}\"/>\
         </Relationships>"
    );
    let first = [
        ("[Content_Types].xml", types.as_str()),
        ("_rels/.rels", relations.as_str()),
    ];
    let all = first
        .into_iter()
        .chain(parts.iter().map(|(name, _, xml)| (*name, *xml)));

    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, xml) in all {
        archive.start_file(name, options).map_err(unwritten)?;
        archive.write_all(DECLARATION.as_bytes())?;
        archive.write_all(xml.as_bytes())?;
    }
    Ok(archive.finish().map_err(unwritten)?.into_inner())
}

fn unwritten(error: zip::result::ZipError) -> CoreError {
    CoreError::Files(std::io::Error::other(error))
}

/// One paragraph. A line break and a tab are said as a document says them.
fn paragraph(properties: &str, text: &str, bold: bool) -> String {
    let run = if bold { "<w:rPr><w:b/></w:rPr>" } else { "" };
    let words = escaped(text)
        .replace('\n', "</w:t><w:br/><w:t xml:space=\"preserve\">")
        .replace('\t', "</w:t><w:tab/><w:t xml:space=\"preserve\">");
    format!(
        "<w:p><w:pPr>{properties}</w:pPr><w:r>{run}<w:t xml:space=\"preserve\">{words}</w:t></w:r></w:p>"
    )
}

fn table(rows: &[Vec<super::Cell>]) -> String {
    let border = |side: &str| {
        format!("<w:{side} w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"A0A0A0\"/>")
    };
    let borders: String = ["top", "left", "bottom", "right", "insideH", "insideV"]
        .into_iter()
        .map(border)
        .collect();
    let columns = rows.iter().map(Vec::len).max().unwrap_or_default().max(1);
    let grid = "<w:gridCol/>".repeat(columns);
    let mut written = format!(
        "<w:tbl><w:tblPr><w:tblW w:w=\"5000\" w:type=\"pct\"/><w:tblBorders>{borders}</w:tblBorders>\
         </w:tblPr><w:tblGrid>{grid}</w:tblGrid>"
    );
    for (at, row) in rows.iter().enumerate() {
        written.push_str("<w:tr>");
        for column in 0..columns {
            let text = row.get(column).map(super::Cell::shown).unwrap_or_default();
            let _ = write!(written, "<w:tc>{}</w:tc>", paragraph("", &text, at == 0));
        }
        written.push_str("</w:tr>");
    }
    written + "</w:tbl>"
}

/// A level of a list: its marker, with the indent of one step.
fn level(format: &str, marker: &str) -> String {
    format!(
        "<w:lvl w:ilvl=\"0\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{format}\"/>\
         <w:lvlText w:val=\"{marker}\"/><w:pPr><w:ind w:left=\"720\" w:hanging=\"360\"/></w:pPr></w:lvl>"
    )
}

pub(super) fn docx(blocks: &[Block]) -> Result<Vec<u8>, CoreError> {
    let mut body = String::new();
    // Each numbered list counts from 1 again.
    let mut numbered_lists = String::new();
    let mut list_number = 1;
    for block in blocks {
        match block {
            Block::Heading(text) => {
                body.push_str(&paragraph("<w:pStyle w:val=\"Heading1\"/>", text, false));
            }
            Block::Text(text) => body.push_str(&paragraph("", text, false)),
            Block::List { items, numbered } => {
                let number = if *numbered {
                    list_number += 1;
                    let _ = write!(
                        numbered_lists,
                        "<w:num w:numId=\"{list_number}\"><w:abstractNumId w:val=\"1\"/>\
                         <w:lvlOverride w:ilvl=\"0\"><w:startOverride w:val=\"1\"/></w:lvlOverride></w:num>"
                    );
                    list_number
                } else {
                    1
                };
                let properties = format!(
                    "<w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"{number}\"/></w:numPr>"
                );
                for item in items {
                    body.push_str(&paragraph(&properties, item, false));
                }
            }
            Block::Table(rows) => {
                body.push_str(&table(rows));
                // Two tables with nothing between them become one.
                body.push_str("<w:p/>");
            }
        }
    }
    let document = format!(
        "<w:document xmlns:w=\"{MAIN_NAMESPACE}\"><w:body>{body}\
         <w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/>\
         <w:pgMar w:top=\"1134\" w:right=\"1134\" w:bottom=\"1134\" w:left=\"1134\"/></w:sectPr>\
         </w:body></w:document>"
    );
    let styles = format!(
        "<w:styles xmlns:w=\"{MAIN_NAMESPACE}\">\
         <w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val=\"22\"/></w:rPr></w:rPrDefault>\
         <w:pPrDefault><w:pPr><w:spacing w:after=\"120\"/></w:pPr></w:pPrDefault></w:docDefaults>\
         <w:style w:type=\"paragraph\" w:styleId=\"Heading1\"><w:name w:val=\"heading 1\"/>\
         <w:pPr><w:keepNext/><w:spacing w:before=\"240\"/><w:outlineLvl w:val=\"0\"/></w:pPr>\
         <w:rPr><w:b/><w:sz w:val=\"32\"/></w:rPr></w:style></w:styles>"
    );
    let numbering = format!(
        "<w:numbering xmlns:w=\"{MAIN_NAMESPACE}\">\
         <w:abstractNum w:abstractNumId=\"0\">{}</w:abstractNum>\
         <w:abstractNum w:abstractNumId=\"1\">{}</w:abstractNum>\
         <w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num>{numbered_lists}</w:numbering>",
        level("bullet", "•"),
        level("decimal", "%1."),
    );
    let relations = "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
        <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>\
        <Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering\" Target=\"numbering.xml\"/>\
        </Relationships>";
    zipped(
        "word/document.xml",
        "wordprocessingml.document.main",
        &[
            ("word/document.xml", None, &document),
            ("word/_rels/document.xml.rels", None, relations),
            ("word/styles.xml", Some("wordprocessingml.styles"), &styles),
            (
                "word/numbering.xml",
                Some("wordprocessingml.numbering"),
                &numbering,
            ),
        ],
    )
}

#[cfg(test)]
mod tests {
    use std::io::Read as _;

    use anyhow::Result;
    use zip::ZipArchive;

    use super::*;

    fn part(archive: &[u8], name: &str) -> Result<String> {
        let mut read = String::new();
        ZipArchive::new(Cursor::new(archive))?
            .by_name(name)?
            .read_to_string(&mut read)?;
        Ok(read)
    }

    #[test]
    fn a_document_says_what_was_given_and_nothing_runs_in_it() -> Result<()> {
        let docx = docx(&[
            Block::Heading("Currículo 🎓".to_owned()),
            Block::Text("Uma <linha>\ncom & \"aspas\"\u{1}".to_owned()),
            Block::List {
                items: vec!["um".to_owned()],
                numbered: true,
            },
        ])?;

        let document = part(&docx, "word/document.xml")?;
        assert!(document.contains("Currículo 🎓"));
        assert!(document.contains("Uma &lt;linha&gt;</w:t><w:br/>"));
        assert!(document.contains("com &amp; &quot;aspas&quot;</w:t>"));
        assert!(part(&docx, "[Content_Types].xml")?.contains("wordprocessingml.numbering+xml"));
        let names: Vec<_> = ZipArchive::new(Cursor::new(&docx))?
            .file_names()
            .map(|name| name.map(|name| name.into_owned()))
            .collect::<Result<_, _>>()?;
        assert!(!names.iter().any(|name| name.contains("vba")), "{names:?}");
        Ok(())
    }
}
