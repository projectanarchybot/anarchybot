//! The XML of a sheet, piece by piece and with where each piece is, so that one cell can be
//! written again and every other byte stays as it was. No document type, no entity of its own.

use std::borrow::Cow;

use quick_xml::{
    Reader, XmlVersion,
    events::{BytesStart, Event},
};

use super::unreadable;
use crate::CoreError;

/// A tag as it opens.
pub(super) struct Tag<'a> {
    start: &'a BytesStart<'a>,
    /// Where its `<` is.
    pub(super) at: usize,
}

impl Tag<'_> {
    /// Without its prefix.
    pub(super) fn name(&self) -> &str {
        self.start.local_name().into_inner()
    }

    pub(super) fn attribute(&self, name: &str) -> Option<String> {
        self.start.attributes().flatten().find_map(|one| {
            (one.key.local_name().into_inner() == name)
                .then(|| one.normalized_value(XmlVersion::Implicit1_0).ok())
                .flatten()
                .map(Cow::into_owned)
        })
    }

    /// The attributes with their prefix, as they are written.
    pub(super) fn attributes(&self) -> Vec<(String, String)> {
        self.start
            .attributes()
            .flatten()
            .filter_map(|one| {
                let value = one.normalized_value(XmlVersion::Implicit1_0).ok()?;
                Some((one.key.into_inner().to_owned(), value.into_owned()))
            })
            .collect()
    }
}

pub(super) enum Piece<'a> {
    Open(Tag<'a>),
    /// With where its `>` ends. A tag that closes itself opens and closes.
    Close {
        name: &'a str,
        end: usize,
    },
    Text(&'a str),
}

/// Hands every piece of a document to `seen`.
pub(super) fn walk(xml: &str, mut seen: impl FnMut(Piece<'_>)) -> Result<(), CoreError> {
    let mut reader = Reader::from_str(xml);
    loop {
        let at = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
        let event = reader.read_event().map_err(|_| unreadable())?;
        let end = usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX);
        match event {
            Event::Start(start) => seen(Piece::Open(Tag { start: &start, at })),
            Event::Empty(start) => {
                seen(Piece::Open(Tag { start: &start, at }));
                seen(Piece::Close {
                    name: start.local_name().into_inner(),
                    end,
                });
            }
            Event::End(close) => seen(Piece::Close {
                name: close.local_name().into_inner(),
                end,
            }),
            Event::Text(text) => seen(Piece::Text(&text.xml10_content())),
            Event::CData(data) => seen(Piece::Text(&data.xml10_content())),
            Event::GeneralRef(entity) => {
                let found = match entity.resolve_char_ref().map_err(|_| unreadable())? {
                    Some(found) => found,
                    None => match entity.xml10_content().as_ref() {
                        "amp" => '&',
                        "lt" => '<',
                        "gt" => '>',
                        "quot" => '"',
                        "apos" => '\'',
                        _ => return Err(unreadable()),
                    },
                };
                seen(Piece::Text(found.encode_utf8(&mut [0; 4])));
            }
            Event::DocType(_) => return Err(unreadable()),
            Event::Eof => return Ok(()),
            Event::Decl(_) | Event::PI(_) | Event::Comment(_) => {}
        }
    }
}
