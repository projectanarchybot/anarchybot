//! One connection inside the line, read and written as any other. What it may hold unread, and what
//! it may send before the other side reads, are bounded.

use std::{
    io,
    pin::Pin,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    task::{Context, Poll, Waker, ready},
};

use bytes::{Bytes, BytesMut};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio_util::sync::PollSender;

use crate::{
    frame::{Frame, Kind, MAX_PAYLOAD},
    line::Shared,
};

/// What each side may send of a new connection before the other grants more.
pub const INITIAL_WINDOW: usize = 64 * 1024;

/// What the reader of the line and whoever uses the connection both see of it.
#[derive(Debug, Default)]
pub(crate) struct Flow {
    /// Came and not read yet.
    pub(crate) held: BytesMut,
    /// What the other side may still send.
    pub(crate) allowed: usize,
    /// What may still be sent to it.
    pub(crate) credit: usize,
    /// Nothing more comes from the other side.
    pub(crate) ended: bool,
    /// Reset, or the line is gone.
    pub(crate) broken: bool,
    reader: Option<Waker>,
    writer: Option<Waker>,
}

impl Flow {
    /// Of a new connection, which may take `allowed` bytes before they are read.
    pub(crate) fn new(allowed: usize) -> Self {
        Self {
            allowed,
            credit: INITIAL_WINDOW,
            ..Self::default()
        }
    }

    pub(crate) fn wake_reader(&mut self) {
        if let Some(waker) = self.reader.take() {
            waker.wake();
        }
    }

    pub(crate) fn wake_writer(&mut self) {
        if let Some(waker) = self.writer.take() {
            waker.wake();
        }
    }

    pub(crate) fn break_off(&mut self) {
        self.broken = true;
        self.wake_reader();
        self.wake_writer();
    }
}

/// Nothing done under this lock can panic halfway.
pub(crate) fn lock(flow: &Mutex<Flow>) -> MutexGuard<'_, Flow> {
    flow.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug)]
pub struct Stream {
    id: u32,
    flow: Arc<Mutex<Flow>>,
    line: Arc<Shared>,
    /// Frames that go in their order: bytes, and the end of them.
    out: PollSender<Frame>,
    /// Read since the other side was last granted more.
    taken: usize,
    /// The end was said.
    finished: bool,
}

impl Stream {
    pub(crate) fn new(id: u32, flow: Arc<Mutex<Flow>>, line: Arc<Shared>) -> Self {
        let out = PollSender::new(line.data());
        Self {
            id,
            flow,
            line,
            out,
            taken: 0,
            finished: false,
        }
    }

    /// Makes room in the queue of the line.
    fn poll_room(&mut self, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.out.poll_reserve(cx).map_err(|_| gone())
    }

    fn send(&mut self, kind: Kind, payload: Bytes) -> io::Result<()> {
        let frame = Frame::new(kind, self.id, payload);
        self.out.send_item(frame).map_err(|_| gone())
    }
}

fn gone() -> io::Error {
    io::ErrorKind::BrokenPipe.into()
}

impl AsyncRead for Stream {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        let mut flow = lock(&this.flow);
        if flow.held.is_empty() {
            // All of it came, whatever happened to the line after.
            if flow.ended {
                return Poll::Ready(Ok(()));
            }
            if flow.broken {
                return Poll::Ready(Err(io::ErrorKind::ConnectionReset.into()));
            }
            flow.reader = Some(cx.waker().clone());
            return Poll::Pending;
        }
        let length = flow.held.len().min(buf.remaining());
        let read = flow.held.split_to(length);
        buf.put_slice(&read);
        drop(read);
        // Given back once read, so that a connection that rests holds nothing.
        if flow.held.is_empty() {
            flow.held = BytesMut::new();
        }
        this.taken += length;
        // Granted a piece at a time: a grant for every read would be as many frames as reads.
        if this.taken >= this.line.window() / 4 && !flow.ended && !flow.broken {
            flow.allowed += this.taken;
            drop(flow);
            this.line.grant(this.id, this.taken);
            this.taken = 0;
        }
        Poll::Ready(Ok(()))
    }
}

impl AsyncWrite for Stream {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        if this.finished {
            return Poll::Ready(Err(gone()));
        }
        if buf.is_empty() {
            return Poll::Ready(Ok(0));
        }
        let credit = {
            let mut flow = lock(&this.flow);
            if flow.broken {
                return Poll::Ready(Err(gone()));
            }
            if flow.credit == 0 {
                flow.writer = Some(cx.waker().clone());
                return Poll::Pending;
            }
            flow.credit
        };
        ready!(this.poll_room(cx))?;
        let length = buf.len().min(credit).min(MAX_PAYLOAD);
        // Only this takes from the credit, so what was there is there.
        lock(&this.flow).credit -= length;
        this.send(Kind::Data, Bytes::copy_from_slice(&buf[..length]))?;
        Poll::Ready(Ok(length))
    }

    /// What was written is on its way: the line sends as fast as it can.
    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        if !this.finished && !lock(&this.flow).broken {
            ready!(this.poll_room(cx))?;
            this.send(Kind::End, Bytes::new())?;
            this.finished = true;
        }
        Poll::Ready(Ok(()))
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        let whole = {
            let flow = lock(&self.flow);
            flow.broken || self.finished && flow.ended
        };
        self.line.forget(self.id, !whole);
    }
}
