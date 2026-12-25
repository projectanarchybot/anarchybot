//! A frame: what kind it is, which connection it is of, how much follows, and that.

use std::io;

use bytes::{Buf, BufMut, Bytes, BytesMut};

/// The most that follows the header. A TLS record holds as much.
pub const MAX_PAYLOAD: usize = 16 * 1024;
const HEADER: usize = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// One of [`crate::Message`], of the line as a whole.
    Message,
    /// The bridge opens a connection; what follows is the address of the visitor.
    Open,
    /// Bytes of a connection.
    Data,
    /// How many more bytes of a connection may be sent to who says it.
    Window,
    /// Nothing more comes from who says it.
    End,
    /// The connection is gone, both ways.
    Reset,
    Ping,
    Pong,
}

const KINDS: [Kind; 8] = [
    Kind::Message,
    Kind::Open,
    Kind::Data,
    Kind::Window,
    Kind::End,
    Kind::Reset,
    Kind::Ping,
    Kind::Pong,
];

impl Kind {
    fn of_the_line(self) -> bool {
        matches!(self, Self::Message | Self::Ping | Self::Pong)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub kind: Kind,
    /// The connection, or zero for the line itself.
    pub stream: u32,
    pub payload: Bytes,
}

impl Frame {
    #[must_use]
    pub fn new(kind: Kind, stream: u32, payload: impl Into<Bytes>) -> Self {
        Self {
            kind,
            stream,
            payload: payload.into(),
        }
    }

    /// Writes it at the end of `into`. A payload over [`MAX_PAYLOAD`] is the mistake of who made
    /// the frame, and the other side refuses it.
    pub fn encode(&self, into: &mut BytesMut) {
        into.reserve(HEADER + self.payload.len());
        into.put_u8(self.kind as u8);
        into.put_u32(self.stream);
        into.put_u16(u16::try_from(self.payload.len()).unwrap_or(u16::MAX));
        into.put_slice(&self.payload);
    }

    /// Takes the frame at the start of `from`, when all of it is there.
    ///
    /// # Errors
    ///
    /// Fails on what no side of this protocol sends, after which nothing that follows can be read.
    pub fn decode(from: &mut BytesMut) -> io::Result<Option<Self>> {
        let Some(mut header) = from.get(..HEADER) else {
            return Ok(None);
        };
        let kind = header.get_u8();
        let stream = header.get_u32();
        let length = usize::from(header.get_u16());
        let Some(kind) = KINDS.get(usize::from(kind)).copied() else {
            return Err(broken("an unknown kind of frame"));
        };
        if length > MAX_PAYLOAD {
            return Err(broken("a frame too long"));
        }
        if kind.of_the_line() != (stream == 0) {
            return Err(broken("a frame of the wrong connection"));
        }
        if from.len() < HEADER + length {
            return Ok(None);
        }
        from.advance(HEADER);
        // Its own copy, so that a small piece waiting to be read does not keep a large buffer.
        let payload = Bytes::copy_from_slice(&from[..length]);
        from.advance(length);
        Ok(Some(Self {
            kind,
            stream,
            payload,
        }))
    }
}

pub(crate) fn broken(why: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why)
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;

    /// Numbers that repeat from one run to the next, to make up input with.
    struct Random(u64);

    impl Random {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }

        fn below(&mut self, most: usize) -> usize {
            usize::try_from(self.next() % u64::try_from(most.max(1)).unwrap_or(1)).unwrap_or(0)
        }
    }

    #[test]
    fn a_frame_is_read_as_it_was_written_however_it_is_cut() -> Result<()> {
        let frames = [
            Frame::new(Kind::Message, 0, &b"{}"[..]),
            Frame::new(Kind::Open, 7, &b"203.0.113.5:1"[..]),
            Frame::new(Kind::Data, 7, vec![9; MAX_PAYLOAD]),
            Frame::new(Kind::End, u32::MAX, Bytes::new()),
        ];
        let mut written = BytesMut::new();
        for frame in &frames {
            frame.encode(&mut written);
        }
        let mut random = Random(1);
        for _ in 0..200 {
            let (mut left, mut held, mut read) = (&written[..], BytesMut::new(), Vec::new());
            while !left.is_empty() {
                let cut = 1 + random.below(left.len().min(5000));
                let (now, later) = left.split_at(cut);
                held.extend_from_slice(now);
                left = later;
                while let Some(frame) = Frame::decode(&mut held)? {
                    read.push(frame);
                }
            }
            assert_eq!(read, frames);
            assert!(held.is_empty());
        }
        Ok(())
    }

    #[test]
    fn whatever_comes_is_read_or_refused_and_never_taken_from_beyond() -> Result<()> {
        let mut random = Random(2);
        for _ in 0..20_000 {
            let length = random.below(64);
            let mut held: BytesMut = (0..length)
                .map(|_| u8::try_from(random.next() % 256).unwrap_or(0))
                .collect();
            // Small kinds and lengths too, so that whole frames come up.
            if length > HEADER && random.next().is_multiple_of(2) {
                held[0] %= 9;
                held[5] = 0;
                held[6] %= 16;
            }
            while !held.is_empty() {
                let before = held.len();
                match Frame::decode(&mut held) {
                    Ok(Some(frame)) => {
                        assert_eq!(before - held.len(), HEADER + frame.payload.len());
                        let mut again = BytesMut::new();
                        frame.encode(&mut again);
                        let same = Frame::decode(&mut again)?.context("not read back")?;
                        assert_eq!(same, frame);
                    }
                    Ok(None) | Err(_) => break,
                }
            }
        }
        Ok(())
    }

    #[test]
    fn a_frame_too_long_or_of_no_kind_is_refused_before_it_all_comes() {
        for header in [
            [2, 0, 0, 0, 1, 0x40, 0x01],
            [8, 0, 0, 0, 1, 0, 0],
            [2, 0, 0, 0, 0, 0, 0],
            [6, 0, 0, 0, 1, 0, 0],
        ] {
            assert!(Frame::decode(&mut BytesMut::from(&header[..])).is_err());
        }
    }
}
