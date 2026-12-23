//! A stream of server-sent events, read only as far as needed: a server may keep it open after
//! the answer came.

use http_body_util::BodyExt;
use hyper::body::Incoming;

use crate::http::Unanswered;

/// Hands the data of each event to `take` until it returns something. `None` when the stream ended
/// or grew past `limit` bytes first.
pub(crate) async fn find<T>(
    mut body: Incoming,
    limit: usize,
    mut take: impl FnMut(&str) -> Option<T>,
) -> Result<Option<T>, Unanswered> {
    let mut events = Events::default();
    let mut read = 0;
    while let Some(frame) = body.frame().await {
        let frame = frame.map_err(|_| Unanswered::BrokenOff)?;
        let Some(data) = frame.data_ref() else {
            continue;
        };
        read += data.len();
        if read > limit {
            return Ok(None);
        }
        if let Some(found) = events.push(data, &mut take) {
            return Ok(Some(found));
        }
    }
    // A last event the stream did not close.
    Ok(events.push(b"\n\n", &mut take))
}

/// Lines put back together across the pieces they arrive in.
#[derive(Default)]
pub(crate) struct Events {
    line: Vec<u8>,
    data: String,
}

impl Events {
    /// The bytes of what has not ended yet.
    pub(crate) fn held(&self) -> usize {
        self.line.len() + self.data.len()
    }

    pub(crate) fn push<T>(
        &mut self,
        piece: &[u8],
        take: &mut impl FnMut(&str) -> Option<T>,
    ) -> Option<T> {
        for &byte in piece {
            if byte != b'\n' {
                self.line.push(byte);
                continue;
            }
            let line = String::from_utf8_lossy(&self.line);
            let line = line.strip_suffix('\r').unwrap_or(&line);
            if let Some(data) = line.strip_prefix("data:") {
                if !self.data.is_empty() {
                    self.data.push('\n');
                }
                self.data.push_str(data.strip_prefix(' ').unwrap_or(data));
            } else if line.is_empty() && !self.data.is_empty() {
                let found = take(&self.data);
                self.data.clear();
                if found.is_some() {
                    return found;
                }
            }
            self.line.clear();
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puts_events_back_together_however_they_are_cut() {
        let stream = b": hi\r\nevent: message\r\ndata: one\r\n\r\ndata:two\ndata: three\n\n";

        for size in 1..stream.len() {
            let mut events = Events::default();
            let mut seen = Vec::new();
            for piece in stream.chunks(size) {
                events.push(piece, &mut |data| {
                    seen.push(data.to_owned());
                    None::<()>
                });
            }
            assert_eq!(seen, ["one", "two\nthree"], "pieces of {size}");
        }
    }
}
