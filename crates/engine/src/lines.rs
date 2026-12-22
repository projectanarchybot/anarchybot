use serde::Serialize;
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader},
    sync::mpsc,
};

use crate::{EngineError, ExitInfo};

const READ_BUFFER: usize = 64 * 1024;
/// A line buffer larger than this is released after use instead of being kept around.
const KEPT_LINE_CAPACITY: usize = 1024 * 1024;
const WRITE_QUEUE: usize = 256;

/// Reads newline-separated messages, refusing lines above a size limit.
#[derive(Debug)]
pub(crate) struct LineReader<R> {
    input: BufReader<R>,
    line: Vec<u8>,
    /// Whether `line` was already handed out and must be cleared before the next read.
    delivered: bool,
    limit: usize,
}

impl<R: AsyncRead + Unpin> LineReader<R> {
    pub(crate) fn new(input: R, limit: usize) -> Self {
        Self {
            input: BufReader::with_capacity(READ_BUFFER, input),
            line: Vec::new(),
            delivered: false,
            limit,
        }
    }

    /// Returns the next non-empty line, or `None` at the end of the input.
    ///
    /// Safe to cancel: a partly read line stays in `self` for the next call.
    pub(crate) async fn next_line(&mut self) -> Result<Option<&[u8]>, EngineError> {
        if self.delivered {
            self.delivered = false;
            self.line.clear();
            self.line.shrink_to(KEPT_LINE_CAPACITY);
        }
        loop {
            let chunk = self.input.fill_buf().await?;
            if chunk.is_empty() {
                if self.line.is_empty() {
                    return Ok(None);
                }
                self.delivered = true;
                return Ok(Some(&self.line));
            }
            let newline = memchr::memchr(b'\n', chunk);
            let content = &chunk[..newline.unwrap_or(chunk.len())];
            if self.line.len() + content.len() > self.limit {
                return Err(EngineError::LineTooLong { limit: self.limit });
            }
            self.line.extend_from_slice(content);
            let used = content.len() + usize::from(newline.is_some());
            self.input.consume(used);
            if newline.is_some() && !self.line.is_empty() {
                self.delivered = true;
                return Ok(Some(&self.line));
            }
        }
    }
}

/// Encodes a message as one line.
pub(crate) fn encode(message: &impl Serialize) -> Result<Vec<u8>, EngineError> {
    let mut line = serde_json::to_vec(message).map_err(EngineError::Encode)?;
    line.push(b'\n');
    Ok(line)
}

/// Writes whole lines from any number of tasks.
///
/// A task owns the pipe, so a caller that is cancelled can never leave half a line behind.
#[derive(Debug, Clone)]
pub(crate) struct LineWriter {
    queue: mpsc::Sender<Outgoing>,
}

#[derive(Debug)]
enum Outgoing {
    Line(Vec<u8>),
    Close,
}

impl LineWriter {
    pub(crate) fn start(mut output: impl AsyncWrite + Unpin + Send + 'static) -> Self {
        let (queue, mut pending) = mpsc::channel(WRITE_QUEUE);
        tokio::spawn(async move {
            while let Some(Outgoing::Line(line)) = pending.recv().await {
                let written = async {
                    output.write_all(&line).await?;
                    output.flush().await
                };
                if let Err(error) = written.await {
                    // The reading side reports why the process is gone.
                    tracing::debug!(%error, "engine stopped reading its input");
                    break;
                }
            }
        });
        Self { queue }
    }

    pub(crate) async fn send(&self, line: Vec<u8>) -> Result<(), EngineError> {
        let sent = self.queue.send(Outgoing::Line(line)).await;
        sent.map_err(|_| EngineError::Exited(ExitInfo::default()))
    }

    /// Queues a line without waiting. Returns whether there was room for it.
    pub(crate) fn try_send(&self, line: Vec<u8>) -> bool {
        self.queue.try_send(Outgoing::Line(line)).is_ok()
    }

    /// Closes the pipe once everything already queued is written.
    pub(crate) async fn close(&self) {
        // An error means the pipe is already closed.
        let _ = self.queue.send(Outgoing::Close).await;
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::io::AsyncWriteExt;

    use super::*;

    async fn read_all(input: &[u8], limit: usize) -> Result<Vec<String>, EngineError> {
        let mut reader = LineReader::new(input, limit);
        let mut lines = Vec::new();
        while let Some(line) = reader.next_line().await? {
            lines.push(String::from_utf8_lossy(line).into_owned());
        }
        Ok(lines)
    }

    #[tokio::test]
    async fn skips_blank_lines_and_keeps_an_unterminated_last_line() -> Result<(), EngineError> {
        let lines = read_all(b"one\n\n\ntwo\nthree", 64).await?;

        assert_eq!(lines, ["one", "two", "three"]);
        Ok(())
    }

    #[tokio::test]
    async fn refuses_a_line_above_the_limit() -> Result<(), EngineError> {
        assert_eq!(read_all(b"12345678\n", 8).await?, ["12345678"]);

        let refused = read_all(b"123456789\n", 8).await;

        assert!(matches!(
            refused,
            Err(EngineError::LineTooLong { limit: 8 })
        ));
        Ok(())
    }

    #[tokio::test]
    async fn keeps_a_partial_line_when_the_read_is_cancelled() -> Result<(), EngineError> {
        let (mut near, far) = tokio::io::duplex(64);
        let mut reader = LineReader::new(far, 64);
        near.write_all(b"hel").await?;

        let cancelled = tokio::time::timeout(Duration::from_millis(20), reader.next_line()).await;
        assert!(cancelled.is_err());
        near.write_all(b"lo\n").await?;

        assert_eq!(reader.next_line().await?, Some(&b"hello"[..]));
        Ok(())
    }
}
