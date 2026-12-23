//! Lets a service that only speaks the older Chat Completions API answer Codex, which speaks the
//! Responses API only: a small server of this machine takes each request, asks the service the
//! same in its own way, and tells what comes back as it arrives. It keeps no key: the one that
//! comes with a request goes on with it, to the address registered for that path only.

mod chat;

use std::{
    collections::HashMap,
    convert::Infallible,
    io,
    net::Ipv4Addr,
    pin::Pin,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    task::{Context, Poll},
};

use http_body_util::{BodyExt, Full};
use hyper::{
    Method, Request, Response, StatusCode,
    body::{Body, Bytes, Frame, Incoming},
    header::{AUTHORIZATION, CONTENT_TYPE, HeaderName, HeaderValue, RETRY_AFTER},
    server::conn::http1,
    service::service_fn,
};
use hyper_util::rt::TokioIo;
use serde_json::{Value, json};
use tokio::{net::TcpListener, sync::mpsc};
use tokio_util::sync::{CancellationToken, DropGuard};

use self::chat::Reply;
use crate::{
    http::{Address, Http, read_body},
    sse::Events,
};

/// A request holds the whole conversation, images included.
const LARGEST_REQUEST: usize = 64 * 1024 * 1024;
/// What is passed on of an answer that refuses.
const LARGEST_REFUSAL: usize = 64 * 1024;
/// An event of the answer of a service is one piece of it: more is not one.
const LONGEST_EVENT: usize = 4 * 1024 * 1024;

type Routes = Arc<Mutex<HashMap<String, Address>>>;

/// The server that translates, on this machine only.
#[derive(Debug)]
pub struct Translator {
    port: u16,
    routes: Routes,
    _stops_with_this: DropGuard,
}

impl Translator {
    /// # Errors
    ///
    /// Fails when no port of this machine can be opened.
    pub async fn start(http: Http) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let port = listener.local_addr()?.port();
        let routes = Routes::default();
        let stop = CancellationToken::new();
        tokio::spawn(accept(listener, http, Arc::clone(&routes), stop.clone()));
        Ok(Self {
            port,
            routes,
            _stops_with_this: stop.drop_guard(),
        })
    }

    /// The address Codex is given in place of that of the service that goes by `id`.
    #[must_use]
    pub fn address_for(&self, id: &str, service: Address) -> String {
        lock(&self.routes).insert(id.to_owned(), service);
        format!("http://127.0.0.1:{}/{id}", self.port)
    }
}

fn lock(routes: &Routes) -> MutexGuard<'_, HashMap<String, Address>> {
    // Nothing done under this lock can panic.
    routes.lock().unwrap_or_else(PoisonError::into_inner)
}

async fn accept(listener: TcpListener, http: Http, routes: Routes, stop: CancellationToken) {
    loop {
        let accepted = tokio::select! {
            () = stop.cancelled() => return,
            accepted = listener.accept() => accepted,
        };
        let Ok((stream, _)) = accepted else {
            continue;
        };
        let (http, routes, stop) = (http.clone(), Arc::clone(&routes), stop.clone());
        tokio::spawn(async move {
            let service = service_fn(move |request| {
                let (http, routes) = (http.clone(), Arc::clone(&routes));
                async move { Ok::<_, Infallible>(answer(&http, &routes, request).await) }
            });
            let served = http1::Builder::new().serve_connection(TokioIo::new(stream), service);
            tokio::select! {
                () = stop.cancelled() => {}
                // One that broke off is seen by who asked.
                _ = served => {}
            }
        });
    }
}

/// The body of an answer: whole, or told piece by piece.
enum Said {
    Whole(Full<Bytes>),
    Pieces(mpsc::Receiver<Bytes>),
}

impl Body for Said {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        match self.get_mut() {
            Self::Whole(whole) => Pin::new(whole).poll_frame(context),
            Self::Pieces(pieces) => pieces
                .poll_recv(context)
                .map(|piece| piece.map(|piece| Ok(Frame::data(piece)))),
        }
    }
}

fn response(status: StatusCode, kind: HeaderValue, body: Said) -> Response<Said> {
    let mut response = Response::new(body);
    *response.status_mut() = status;
    response.headers_mut().insert(CONTENT_TYPE, kind);
    response
}

fn refusal(status: StatusCode, message: &str) -> Response<Said> {
    let body = json!({"error": {"message": message}}).to_string();
    let kind = HeaderValue::from_static("application/json");
    response(status, kind, Said::Whole(Full::new(body.into())))
}

async fn answer(http: &Http, routes: &Routes, request: Request<Incoming>) -> Response<Said> {
    let id = request
        .uri()
        .path()
        .strip_prefix('/')
        .and_then(|path| path.strip_suffix("/responses"));
    let service = id.and_then(|id| lock(routes).get(id).cloned());
    let Some(address) = service
        .filter(|_| request.method() == Method::POST)
        .and_then(|service| service.join("chat/completions"))
    else {
        return refusal(StatusCode::NOT_FOUND, "nothing is here");
    };
    let key = request.headers().get(AUTHORIZATION).cloned();
    let body = read_body(request.into_body(), LARGEST_REQUEST).await;
    let asked: Option<Value> = body
        .ok()
        .filter(|(_, more)| !more)
        .and_then(|(body, _)| serde_json::from_slice(&body).ok());
    let Some(asked) = asked else {
        return refusal(StatusCode::BAD_REQUEST, "the request cannot be read");
    };
    let (chat, names) = chat::request(&asked);
    let mut request = Request::post(address).header(CONTENT_TYPE, "application/json");
    if let Some(key) = key {
        request = request.header(AUTHORIZATION, key);
    }
    let Ok(request) = request.body(Full::new(Bytes::from(chat.to_string()))) else {
        return refusal(StatusCode::BAD_REQUEST, "the request cannot be sent");
    };
    let Ok(answered) = http.send(request).await else {
        return refusal(StatusCode::BAD_GATEWAY, "the service did not answer");
    };
    if !answered.status().is_success() {
        return refused(answered).await;
    }
    let (sender, pieces) = mpsc::channel(64);
    tokio::spawn(tell(answered.into_body(), Reply::new(names), sender));
    let kind = HeaderValue::from_static("text/event-stream");
    response(StatusCode::OK, kind, Said::Pieces(pieces))
}

/// A refusal of the service goes on as it came, so that Codex waits and tries again as it would.
async fn refused(answered: Response<Incoming>) -> Response<Said> {
    let status = answered.status();
    let header = |name: HeaderName| answered.headers().get(name).cloned();
    let kind = header(CONTENT_TYPE).unwrap_or_else(|| HeaderValue::from_static("application/json"));
    let wait = header(RETRY_AFTER);
    let body = read_body(answered.into_body(), LARGEST_REFUSAL).await;
    let body = body.map(|(body, _)| body).unwrap_or_default();
    let mut refused = response(status, kind, Said::Whole(Full::new(body.into())));
    if let Some(wait) = wait {
        refused.headers_mut().insert(RETRY_AFTER, wait);
    }
    refused
}

/// Reads the answer of the service as it arrives and tells it on. One that stops before its end
/// is left without one, which Codex takes for a connection that broke.
async fn tell(mut body: Incoming, mut reply: Reply, to: mpsc::Sender<Bytes>) {
    let mut stream = Events::default();
    loop {
        let frame = tokio::select! {
            () = to.closed() => return,
            frame = body.frame() => frame,
        };
        let Some(Ok(frame)) = frame else {
            break;
        };
        let Some(data) = frame.data_ref() else {
            continue;
        };
        let mut events = Vec::new();
        stream.push(data, &mut |data| {
            events.extend(reply.chunk(data));
            None::<()>
        });
        if !send(&to, events).await || stream.held() > LONGEST_EVENT {
            return;
        }
    }
    send(&to, reply.end()).await;
}

async fn send(to: &mpsc::Sender<Bytes>, events: Vec<Value>) -> bool {
    for event in events {
        let kind = event["type"].as_str().unwrap_or_default();
        let piece = format!("event: {kind}\ndata: {event}\n\n");
        if to.send(piece.into()).await.is_err() {
            return false;
        }
    }
    true
}
