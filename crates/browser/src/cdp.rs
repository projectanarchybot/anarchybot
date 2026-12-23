//! The DevTools protocol, as much of it as is needed: messages of JSON ended by a zero byte, a
//! reply for each command, and the events.

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use serde_json::{Value, json};
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader},
    sync::{broadcast, mpsc, oneshot},
    time::timeout,
};

use crate::BrowserError;

const ANSWER_WITHIN: Duration = Duration::from_secs(30);
/// Events a page may leave unread before it loses the oldest.
const EVENT_QUEUE: usize = 1024;

#[derive(Debug)]
pub(crate) struct Event {
    /// The page it is of. Absent for what is of the whole browser.
    pub(crate) session: Option<String>,
    pub(crate) method: String,
    pub(crate) params: Value,
}

type Waiting = Arc<Mutex<Option<HashMap<u64, oneshot::Sender<Value>>>>>;

#[derive(Debug, Clone)]
pub(crate) struct Cdp {
    out: mpsc::UnboundedSender<Vec<u8>>,
    /// `None` once the browser is gone.
    waiting: Waiting,
    events: broadcast::Sender<Arc<Event>>,
    next: Arc<AtomicU64>,
}

fn lock(waiting: &Waiting) -> MutexGuard<'_, Option<HashMap<u64, oneshot::Sender<Value>>>> {
    // Nothing done under this lock can panic halfway.
    waiting.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Cdp {
    pub(crate) fn start(
        mut input: impl AsyncWrite + Send + Unpin + 'static,
        output: impl AsyncRead + Send + Unpin + 'static,
    ) -> Self {
        let (out, mut queued) = mpsc::unbounded_channel::<Vec<u8>>();
        let cdp = Self {
            out,
            waiting: Arc::new(Mutex::new(Some(HashMap::new()))),
            events: broadcast::Sender::new(EVENT_QUEUE),
            next: Arc::new(AtomicU64::new(1)),
        };
        // Ends with the last `Cdp`, and with it closes the pipe, which ends the browser.
        tokio::spawn(async move {
            while let Some(message) = queued.recv().await {
                // Flushed: a pipe written through a file keeps what it was given until then.
                if input.write_all(&message).await.is_err() || input.flush().await.is_err() {
                    break;
                }
            }
        });
        let (waiting, events) = (Arc::clone(&cdp.waiting), cdp.events.clone());
        tokio::spawn(async move {
            let mut output = BufReader::new(output);
            let mut message = Vec::new();
            while let Ok(1..) = output.read_until(0, &mut message).await {
                let whole = message.strip_suffix(&[0]).unwrap_or(&message);
                if let Ok(mut value) = serde_json::from_slice::<Value>(whole) {
                    if let Some(id) = value["id"].as_u64() {
                        if let Some(waiter) = lock(&waiting).as_mut().and_then(|w| w.remove(&id)) {
                            // Failing means who asked gave up.
                            let _ = waiter.send(value);
                        }
                    } else if let Some(method) = value["method"].as_str() {
                        let event = Event {
                            session: value["sessionId"].as_str().map(str::to_owned),
                            method: method.to_owned(),
                            params: value["params"].take(),
                        };
                        // Failing only means that nobody listens.
                        let _ = events.send(Arc::new(event));
                    }
                }
                message.clear();
            }
            // Whoever waits learns that no answer will come.
            lock(&waiting).take();
        });
        cdp
    }

    /// Whether the browser left, or was never there.
    pub(crate) fn is_gone(&self) -> bool {
        lock(&self.waiting).is_none()
    }

    pub(crate) fn events(&self) -> broadcast::Receiver<Arc<Event>> {
        self.events.subscribe()
    }

    /// A command to the browser, or with `session` to one page, and what it answers.
    pub(crate) async fn call(
        &self,
        session: Option<&str>,
        method: &str,
        params: Value,
    ) -> Result<Value, BrowserError> {
        let (id, mut answer) = self.send(session, method, params)?;
        let from = std::time::Instant::now();
        let answered = match timeout(Duration::from_secs(2), &mut answer).await {
            Ok(answered) => Ok(answered),
            Err(_) => {
                tracing::warn!(method, "PROBE not answered after 2 s");
                let answered = timeout(ANSWER_WITHIN, answer).await;
                tracing::warn!(method, took = ?from.elapsed(), ok = answered.is_ok(), "PROBE ended");
                answered
            }
        };
        let mut answer = match answered {
            Ok(Ok(answer)) => answer,
            Ok(Err(_)) => return Err(BrowserError::Gone),
            Err(_) => {
                if let Some(waiting) = lock(&self.waiting).as_mut() {
                    waiting.remove(&id);
                }
                return Err(BrowserError::Silent);
            }
        };
        match answer.get("error") {
            Some(error) => Err(BrowserError::Refused(
                error["message"].as_str().unwrap_or("unknown").to_owned(),
            )),
            None => Ok(answer["result"].take()),
        }
    }

    /// A command whose answer nobody needs.
    pub(crate) fn tell(&self, session: Option<&str>, method: &str, params: Value) {
        // Failing means the browser is gone, which the next question finds out.
        if let Ok((id, _)) = self.send(session, method, params)
            && let Some(waiting) = lock(&self.waiting).as_mut()
        {
            waiting.remove(&id);
        }
    }

    fn send(
        &self,
        session: Option<&str>,
        method: &str,
        params: Value,
    ) -> Result<(u64, oneshot::Receiver<Value>), BrowserError> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let mut message = json!({"id": id, "method": method, "params": params});
        if let Some(session) = session {
            message["sessionId"] = session.into();
        }
        let mut bytes = message.to_string().into_bytes();
        bytes.push(0);
        let (sender, answer) = oneshot::channel();
        lock(&self.waiting)
            .as_mut()
            .ok_or(BrowserError::Gone)?
            .insert(id, sender);
        self.out.send(bytes).map_err(|_| BrowserError::Gone)?;
        Ok((id, answer))
    }
}
