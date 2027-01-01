//! The line itself: one connection of bytes made into frames, and the frames into many
//! connections. The frames of the line go before those of the connections, and the connections
//! take turns, so that a large file of one does not hold back a word of another.

use std::{
    collections::{HashMap, VecDeque, hash_map::Entry},
    io,
    net::SocketAddr,
    pin::pin,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering},
    },
    time::Duration,
};

use bytes::{Bytes, BytesMut};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    sync::mpsc,
    time::{Instant, Interval, interval_at, timeout},
};
use tokio_util::sync::CancellationToken;

use crate::{
    frame::{Frame, Kind, MAX_PAYLOAD, broken},
    message::Message,
    stream::{Flow, INITIAL_WINDOW, Stream, lock},
};

/// Frames of bytes waiting to be written, of all connections: how much goes ahead of a new word.
const QUEUE: usize = 8;
/// Written at once.
const BATCH: usize = 4 * MAX_PAYLOAD;
/// Frames of the line waiting to be written, past which the other side is not reading.
const UNSAID: usize = 4096;
/// Events the user of the line has not taken yet.
const EVENTS: usize = 32;
/// Room to read into while little comes: what a quiet line holds.
const QUIET: usize = 1024;
/// The most a side may be granted of one connection.
const MOST_CREDIT: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Connections at once.
    pub streams: usize,
    /// Bytes of a connection that may come before they are read.
    pub window: usize,
    /// How often a quiet line is shown to be alive, by the side that does it.
    pub ping_every: Option<Duration>,
    /// Nothing heard for this long ends the line.
    pub silence: Duration,
}

/// What comes through the line besides the bytes of its connections.
#[derive(Debug)]
pub enum Event {
    Said(Message),
    /// The other side opened a connection, for a visitor at this address.
    Opened(Stream, SocketAddr),
}

#[derive(Debug)]
pub(crate) struct Shared {
    /// Frames of the line, which never wait behind bytes.
    control: mpsc::UnboundedSender<Frame>,
    unsaid: AtomicUsize,
    data: mpsc::Sender<Frame>,
    streams: Mutex<HashMap<u32, Arc<Mutex<Flow>>>>,
    limits: Limits,
    last: AtomicU32,
    closing: AtomicBool,
    /// The other side opens nothing more: it said goodbye, or closed its end.
    left: AtomicBool,
    /// Nothing more comes to be written: what waits is, and then the connection ends.
    done: CancellationToken,
    cut: CancellationToken,
}

impl Shared {
    pub(crate) fn data(&self) -> mpsc::Sender<Frame> {
        self.data.clone()
    }

    pub(crate) fn window(&self) -> usize {
        self.limits.window.max(INITIAL_WINDOW)
    }

    fn streams(&self) -> MutexGuard<'_, HashMap<u32, Arc<Mutex<Flow>>>> {
        // Nothing done under this lock can panic halfway.
        self.streams.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Queues a frame of the line. A side that does not read what it is told is let go.
    fn tell(&self, frame: Frame) -> bool {
        if self.unsaid.fetch_add(1, Ordering::Relaxed) >= UNSAID {
            self.cut.cancel();
            return false;
        }
        self.control.send(frame).is_ok()
    }

    pub(crate) fn grant(&self, stream: u32, bytes: usize) {
        let bytes = u32::try_from(bytes).unwrap_or(u32::MAX).to_be_bytes();
        self.tell(Frame::new(Kind::Window, stream, bytes.to_vec()));
    }

    pub(crate) fn forget(&self, stream: u32, reset: bool) {
        let had = self.streams().remove(&stream).is_some();
        if had && reset {
            self.tell(Frame::new(Kind::Reset, stream, Bytes::new()));
        }
        self.finish_if_over();
    }

    /// Told of the goodbye of the other side.
    fn leaves(&self) {
        self.left.store(true, Ordering::Relaxed);
        self.closing.store(true, Ordering::Relaxed);
        self.finish_if_over();
    }

    /// Who said goodbye first goes on writing until the other side has left too, to answer what it
    /// opened before it heard.
    fn finish_if_over(&self) {
        let both = self.closing.load(Ordering::Relaxed) && self.left.load(Ordering::Relaxed);
        if both && self.streams().is_empty() {
            self.done.cancel();
        }
    }

    /// A connection in the table, which `None` says there is no room for. `announced` is sent for
    /// it before a goodbye can be, so that nothing is opened after one.
    fn connection(self: &Arc<Self>, id: u32, announced: Option<Frame>) -> Option<Stream> {
        let flow = Arc::new(Mutex::new(Flow::new(self.window())));
        {
            let mut streams = self.streams();
            if self.closing.load(Ordering::Relaxed) || streams.len() >= self.limits.streams {
                return None;
            }
            match streams.entry(id) {
                Entry::Occupied(_) => return None,
                Entry::Vacant(place) => place.insert(Arc::clone(&flow)),
            };
            if let Some(frame) = announced {
                self.tell(frame);
            }
        }
        Some(Stream::new(id, flow, Arc::clone(self)))
    }

    /// Grants what the window holds beyond what every connection starts with.
    fn widen(&self, stream: u32) {
        let more = self.window() - INITIAL_WINDOW;
        if more > 0 {
            self.grant(stream, more);
        }
    }

    fn break_all(&self) {
        self.closing.store(true, Ordering::Relaxed);
        for (_, flow) in self.streams().drain() {
            lock(&flow).break_off();
        }
    }
}

/// The handle of a line that runs.
#[derive(Debug, Clone)]
pub struct Line(Arc<Shared>);

impl Line {
    /// Says it to the other side. `false` when the line is gone.
    pub fn say(&self, message: &Message) -> bool {
        let written = serde_json::to_vec(message).unwrap_or_default();
        self.0.tell(Frame::new(Kind::Message, 0, written))
    }

    /// Opens a connection for a visitor at `visitor`. `None` when the line takes no more.
    #[must_use]
    pub fn open(&self, visitor: SocketAddr) -> Option<Stream> {
        let id = self.0.last.fetch_add(1, Ordering::Relaxed) + 1;
        let address = visitor.to_string().into_bytes();
        let stream = self
            .0
            .connection(id, Some(Frame::new(Kind::Open, id, address)))?;
        self.0.widen(id);
        Some(stream)
    }

    /// Says goodbye: nothing new is opened, and the line ends once what is open does.
    pub fn close(&self) {
        {
            // Held so that no connection is announced between the goodbye and what it says.
            let _streams = self.0.streams();
            if !self.0.closing.swap(true, Ordering::Relaxed) {
                self.say(&Message::Bye {});
            }
        }
        self.0.finish_if_over();
    }

    /// Ends it at once, with all that is open in it.
    pub fn cut(&self) {
        self.0.cut.cancel();
    }

    /// Whether it was cut, which the side that drives it may not have seen yet.
    #[must_use]
    pub fn is_cut(&self) -> bool {
        self.0.cut.is_cancelled()
    }

    /// Connections open now.
    #[must_use]
    pub fn streams(&self) -> usize {
        self.0.streams().len()
    }
}

/// Runs the line over `io`, until the future given back ends: it has to be polled for anything to
/// move.
pub fn run<T>(
    io: T,
    limits: Limits,
) -> (
    Line,
    mpsc::Receiver<Event>,
    impl Future<Output = io::Result<()>> + Send,
)
where
    T: AsyncRead + AsyncWrite + Send + 'static,
{
    let (control, told) = mpsc::unbounded_channel();
    let (data, sent) = mpsc::channel(QUEUE);
    let (events, heard) = mpsc::channel(EVENTS);
    let shared = Arc::new(Shared {
        control,
        unsaid: AtomicUsize::new(0),
        data,
        streams: Mutex::default(),
        limits,
        last: AtomicU32::new(0),
        closing: AtomicBool::new(false),
        left: AtomicBool::new(false),
        done: CancellationToken::new(),
        cut: CancellationToken::new(),
    });
    let line = Line(Arc::clone(&shared));
    let driving = async move {
        let (from, to) = tokio::io::split(io);
        let both = async {
            let mut reading = pin!(read(from, events, &shared));
            let mut writing = pin!(write(to, told, sent, &shared));
            tokio::select! {
                // The other side said all and closed: what waits goes out as far as it takes it,
                // and that it does not is nothing wrong.
                ended = &mut reading => {
                    ended?;
                    let _ = timeout(limits.silence, writing).await;
                    Ok(())
                }
                // All was said: what the other side still has to say is heard before letting go,
                // or closing could take from it what it has not read.
                ended = &mut writing => match ended {
                    Ok(()) => reading.await,
                    error => error,
                },
            }
        };
        let ended = tokio::select! {
            ended = both => ended,
            () = shared.cut.cancelled() => Err(io::ErrorKind::ConnectionAborted.into()),
        };
        shared.break_all();
        ended
    };
    (line, heard, driving)
}

async fn read(
    mut from: impl AsyncRead + Unpin,
    events: mpsc::Sender<Event>,
    line: &Arc<Shared>,
) -> io::Result<()> {
    let mut held = BytesMut::new();
    let mut busy = false;
    loop {
        while let Some(frame) = Frame::decode(&mut held)? {
            take(frame, &events, line).await?;
        }
        // While much comes, a whole frame is read at once. After it, the room is given back.
        if busy {
            held.reserve(MAX_PAYLOAD);
        } else {
            if held.is_empty() {
                held = BytesMut::new();
            }
            held.reserve(QUIET);
        }
        let read = timeout(line.limits.silence, from.read_buf(&mut held))
            .await
            .map_err(|_| io::Error::from(io::ErrorKind::TimedOut))??;
        busy = read >= QUIET;
        if read == 0 {
            if !line.closing.load(Ordering::Relaxed) {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            line.done.cancel();
            return Ok(());
        }
    }
}

async fn take(frame: Frame, events: &mpsc::Sender<Event>, line: &Arc<Shared>) -> io::Result<()> {
    let flow = |id| line.streams().get(&id).map(Arc::clone);
    let deaf = || broken("nobody takes what comes");
    match frame.kind {
        Kind::Message => {
            let message: Message = serde_json::from_slice(&frame.payload)
                .map_err(|_| broken("a message that is not one"))?;
            // Who said goodbye needs none back.
            if message == (Message::Bye {}) {
                line.leaves();
            }
            events
                .send(Event::Said(message))
                .await
                .map_err(|_| deaf())?;
        }
        Kind::Open => {
            let visitor = std::str::from_utf8(&frame.payload)
                .ok()
                .and_then(|written| written.parse().ok())
                .ok_or_else(|| broken("a visitor with no address"))?;
            if flow(frame.stream).is_some() {
                return Err(broken("a connection opened twice"));
            }
            let Some(stream) = line.connection(frame.stream, None) else {
                line.tell(Frame::new(Kind::Reset, frame.stream, Bytes::new()));
                return Ok(());
            };
            line.widen(frame.stream);
            events
                .send(Event::Opened(stream, visitor))
                .await
                .map_err(|_| deaf())?;
        }
        // What is of a connection already let go is dropped.
        Kind::Data => {
            if let Some(flow) = flow(frame.stream) {
                let mut flow = lock(&flow);
                let Some(left) = flow.allowed.checked_sub(frame.payload.len()) else {
                    return Err(broken("more was sent than was granted"));
                };
                flow.allowed = left;
                if !flow.ended {
                    flow.held.extend_from_slice(&frame.payload);
                    flow.wake_reader();
                }
            }
        }
        Kind::Window => {
            let bytes = <[u8; 4]>::try_from(&frame.payload[..])
                .map_err(|_| broken("a grant of no size"))?;
            if let Some(flow) = flow(frame.stream) {
                let mut flow = lock(&flow);
                let granted = usize::try_from(u32::from_be_bytes(bytes)).unwrap_or(usize::MAX);
                flow.credit = flow.credit.saturating_add(granted);
                if flow.credit > MOST_CREDIT {
                    return Err(broken("more was granted than a connection may hold"));
                }
                flow.wake_writer();
            }
        }
        Kind::End => {
            if let Some(flow) = flow(frame.stream) {
                let mut flow = lock(&flow);
                flow.ended = true;
                flow.wake_reader();
            }
        }
        Kind::Reset => {
            if let Some(flow) = line.streams().remove(&frame.stream) {
                lock(&flow).break_off();
            }
            line.finish_if_over();
        }
        Kind::Ping => {
            line.tell(Frame::new(Kind::Pong, 0, frame.payload));
        }
        Kind::Pong => {}
    }
    Ok(())
}

async fn write(
    mut to: impl AsyncWrite + Unpin,
    mut told: mpsc::UnboundedReceiver<Frame>,
    mut sent: mpsc::Receiver<Frame>,
    line: &Shared,
) -> io::Result<()> {
    // A pulse of no length would be no pulse.
    let mut pulse = line
        .limits
        .ping_every
        .filter(|every| !every.is_zero())
        .map(|every| interval_at(Instant::now() + every, every));
    let mut out = BytesMut::new();
    // Bytes taken from their queue that go after what was told before they were in it.
    let mut held = VecDeque::new();
    loop {
        let mut next = if held.is_empty() {
            tokio::select! {
                biased;
                Some(frame) = told.recv() => Some(frame),
                Some(frame) = sent.recv() => {
                    held.push_back(frame);
                    None
                }
                () = beat(&mut pulse) => Some(Frame::new(Kind::Ping, 0, Bytes::new())),
                () = line.done.cancelled() => break,
            }
        } else {
            None
        };
        while let Some(frame) = next
            .take()
            .or_else(|| following(&mut told, &mut sent, &mut held))
        {
            // A reset may not pass the bytes of its connection that were queued before it. Those of
            // the others wait: the opening of theirs may still come behind the reset.
            if frame.kind == Kind::Reset {
                held.extend((0..sent.len()).map_while(|_| sent.try_recv().ok()));
                held.retain(|queued: &Frame| {
                    let its = queued.stream == frame.stream;
                    if its {
                        queued.encode(&mut out);
                    }
                    !its
                });
            }
            frame.encode(&mut out);
            if out.len() >= BATCH {
                break;
            }
        }
        line.unsaid.store(told.len(), Ordering::Relaxed);
        to.write_all(&out).await?;
        to.flush().await?;
        out.clear();
        // What a burst took is given back.
        if out.capacity() > MAX_PAYLOAD {
            out = BytesMut::new();
        }
    }
    to.shutdown().await
}

/// The next frame to write. Bytes go once nothing told before them waits: a connection is told of
/// before its first bytes are queued, and the other side drops those of one it was not told of.
fn following(
    told: &mut mpsc::UnboundedReceiver<Frame>,
    sent: &mut mpsc::Receiver<Frame>,
    held: &mut VecDeque<Frame>,
) -> Option<Frame> {
    if held.is_empty() {
        // Taken before looking at what was told, so that all that came before it is seen.
        held.extend(sent.try_recv());
    }
    told.try_recv().ok().or_else(|| held.pop_front())
}

async fn beat(pulse: &mut Option<Interval>) {
    match pulse {
        Some(pulse) => {
            pulse.tick().await;
        }
        None => std::future::pending().await,
    }
}
