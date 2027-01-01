//! The two ports of HTTPS. What a stranger costs is bounded: how many connections there are, how
//! many are still greeting, how long a greeting and the headers of a request may take. A name that
//! is not ours is let go before any encryption.

use std::{
    collections::HashMap,
    io::{self, ErrorKind},
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    pin::pin,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use std::pin::Pin;

use anarchy_browser::Reached;
use anarchy_line::{EXPORTER, WAY_ALPN};
use anarchy_platform::machine::V6_TAKES_V4;
use axum::{
    Extension, Router,
    extract::ConnectInfo,
    response::{IntoResponse, Redirect},
};
use hyper::{
    Request, body::Incoming, server::conn::http1, service::HttpService, service::service_fn,
};
use hyper_util::{
    rt::{TokioIo, TokioTimer},
    service::TowerToHyperService,
};
use tokio::{
    io::{AsyncRead, AsyncWrite, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::{OwnedSemaphorePermit, Semaphore},
    task::{JoinHandle, JoinSet},
    time::{sleep, timeout},
};
use tokio_rustls::{LazyConfigAcceptor, rustls::server::Acceptor, server::TlsStream};
use tokio_util::sync::CancellationToken;

use super::{Certificates, Https, certificate::PROVING};
use crate::listeners::listen;

/// For the greeting of TLS, from the first byte to the last.
const GREETING: Duration = Duration::from_secs(10);
/// For the headers of each request, the wait for the next one of a kept connection included.
const HEADERS: Duration = Duration::from_secs(15);
/// The headers and what is read ahead of one request.
const BUFFER: usize = 64 * 1024;
const CONNECTIONS: usize = 1024;
/// Connections that have not finished greeting, in all and from one address.
const GREETINGS: usize = 256;
const GREETINGS_OF_ONE: usize = 32;
/// After the system refuses a connection, lest it be asked without rest.
const BREATH: Duration = Duration::from_millis(100);

/// The ports taken, before anything is served.
pub(crate) struct Ports {
    encrypted: Vec<TcpListener>,
    plain: Vec<TcpListener>,
    /// Where the plain port sends to.
    origin: Arc<str>,
}

/// Takes the port of HTTPS, which has to work, and the plain one, which only sends there.
///
/// # Errors
///
/// Fails when the port of HTTPS cannot be taken.
pub(crate) fn bind(https: &Https) -> io::Result<Ports> {
    let encrypted = everywhere(https.port)?;
    let plain = everywhere(https.plain_port)
        .inspect_err(|error| {
            tracing::warn!(%error, port = https.plain_port, "nothing sends to HTTPS from this port");
        })
        .unwrap_or_default();
    Ok(Ports {
        encrypted,
        plain,
        origin: https.origin().into(),
    })
}

/// Every address of this computer, of both families.
pub(crate) fn everywhere(port: u16) -> io::Result<Vec<TcpListener>> {
    let six = listen((Ipv6Addr::UNSPECIFIED, port).into());
    // A free port asked for has to be the same in both.
    let port = match &six {
        Ok(listener) => listener.local_addr()?.port(),
        Err(_) => port,
    };
    let four = listen((Ipv4Addr::UNSPECIFIED, port).into());
    match (six, four) {
        (Ok(six), Ok(four)) => Ok(vec![six, four]),
        (Ok(six), Err(error)) if V6_TAKES_V4 && error.kind() == ErrorKind::AddrInUse => {
            Ok(vec![six])
        }
        (Ok(_), Err(error)) => Err(error),
        (Err(_), four) => Ok(vec![four?]),
    }
}

impl Ports {
    /// The ports taken, which no app of a project may be shown from.
    pub(crate) fn numbers(&self) -> Vec<u16> {
        [&self.encrypted, &self.plain]
            .into_iter()
            .filter_map(|listeners| listeners.first()?.local_addr().ok())
            .map(|address| address.port())
            .collect()
    }

    /// Serves `router` over HTTPS, until `stop`.
    pub(crate) fn serve(
        self,
        router: Router,
        certificates: &Arc<Certificates>,
        stop: &CancellationToken,
    ) -> Vec<JoinHandle<()>> {
        let visitors = Visitors::new(router, Arc::clone(certificates), stop.clone());
        let door = Arc::clone(&visitors.door);
        let encrypted = self.encrypted.into_iter().map(|listener| {
            let visitors = visitors.clone();
            tokio::spawn(async move { visitors.accept(listener).await })
        });
        let mut serving: Vec<_> = encrypted.collect();
        serving.extend(self.plain.into_iter().map(|listener| {
            let (origin, stop) = (Arc::clone(&self.origin), stop.clone());
            tokio::spawn(accept(
                listener,
                Arc::clone(&door),
                stop.clone(),
                move |stream, _, place| {
                    let origin = Arc::clone(&origin);
                    let service = service_fn(move |request: Request<Incoming>| {
                        let moved = moved(&origin, &request);
                        std::future::ready(Ok::<_, std::convert::Infallible>(moved))
                    });
                    let stop = stop.clone();
                    async move {
                        converse(stream, service, stop).await;
                        drop(place);
                    }
                },
            ))
        }));
        serving
    }
}

/// What takes a visitor who came for the internet of this computer, with what only its session of
/// TLS exports.
pub(crate) type Borrowed =
    Arc<dyn Fn(Reached, [u8; 32]) -> Pin<Box<dyn Future<Output = ()> + Send>> + Send + Sync>;

/// What a greeting was for.
enum Greeted<I> {
    Page(TlsStream<I>),
    Way(TlsStream<I>, Borrowed),
}

/// What serves the visitors of one name over HTTPS, whatever brings their bytes: the limits of a
/// stranger, the certificate and the routes.
#[derive(Clone)]
pub(crate) struct Visitors {
    router: Router,
    certificates: Arc<Certificates>,
    door: Arc<Door>,
    stop: CancellationToken,
    lending: Option<Borrowed>,
}

impl Visitors {
    pub(crate) fn new(
        router: Router,
        certificates: Arc<Certificates>,
        stop: CancellationToken,
    ) -> Self {
        Self {
            router,
            certificates,
            door: Arc::new(Door::new()),
            stop,
            lending: None,
        }
    }

    /// Takes who comes for the internet of this computer too.
    pub(crate) fn lending(mut self, lending: Borrowed) -> Self {
        self.lending = Some(lending);
        self
    }

    /// Takes the connections of a port until stopped.
    pub(crate) async fn accept(&self, listener: TcpListener) {
        let door = Arc::clone(&self.door);
        accept(listener, door, self.stop.clone(), |stream, peer, place| {
            self.clone().receive(stream, peer, place)
        })
        .await;
    }

    /// Room for one more from `of`, when there is.
    pub(crate) fn admit(&self, of: IpAddr) -> Option<Admitted> {
        self.door.admit(of)
    }

    /// The conversation with one that was admitted, from its greeting to its end.
    pub(crate) async fn receive<I>(self, stream: I, peer: SocketAddr, place: Admitted)
    where
        I: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        let Admitted { room, greeting } = place;
        let lending = self.lending.as_ref();
        let greeted = timeout(GREETING, greet(stream, &self.certificates, lending)).await;
        drop(greeting);
        match greeted {
            Ok(Some(Greeted::Page(stream))) => {
                // Who sends a form is counted by where they send from.
                let router = self.router.layer(Extension(ConnectInfo(peer)));
                converse(stream, TowerToHyperService::new(router), self.stop).await;
            }
            Ok(Some(Greeted::Way(stream, lent))) => {
                let exported = stream
                    .get_ref()
                    .1
                    .export_keying_material([0; 32], EXPORTER, None);
                if let Ok(session) = exported {
                    let lending = lent(Box::new(stream), session);
                    self.stop.run_until_cancelled(lending).await;
                }
            }
            _ => {}
        }
        drop(room);
    }
}

/// The same page over HTTPS, at our name whatever name was asked for.
fn moved(origin: &str, request: &Request<Incoming>) -> axum::response::Response {
    let path = request.uri().path_and_query().map(|path| path.as_str());
    let path = path.filter(|path| path.starts_with('/')).unwrap_or("/");
    Redirect::permanent(&format!("{origin}{path}")).into_response()
}

/// What keeps the connections within their number.
struct Door {
    room: Arc<Semaphore>,
    greetings: Arc<Semaphore>,
    of_each: Mutex<HashMap<IpAddr, usize>>,
}

/// The place of a connection, and the one it has while it greets.
pub(crate) struct Admitted {
    room: OwnedSemaphorePermit,
    greeting: Greeting,
}

struct Greeting {
    door: Arc<Door>,
    of: IpAddr,
    _one: OwnedSemaphorePermit,
}

impl Door {
    fn new() -> Self {
        Self {
            room: Arc::new(Semaphore::new(CONNECTIONS)),
            greetings: Arc::new(Semaphore::new(GREETINGS)),
            of_each: Mutex::default(),
        }
    }

    fn of_each(&self) -> MutexGuard<'_, HashMap<IpAddr, usize>> {
        // Nothing done under this lock can panic halfway.
        self.of_each.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn admit(self: &Arc<Self>, of: IpAddr) -> Option<Admitted> {
        let room = Arc::clone(&self.room).try_acquire_owned().ok()?;
        let one = Arc::clone(&self.greetings).try_acquire_owned().ok()?;
        let mut of_each = self.of_each();
        let count = of_each.entry(of).or_default();
        if *count >= GREETINGS_OF_ONE {
            return None;
        }
        *count += 1;
        Some(Admitted {
            room,
            greeting: Greeting {
                door: Arc::clone(self),
                of,
                _one: one,
            },
        })
    }
}

impl Drop for Greeting {
    fn drop(&mut self) {
        let mut of_each = self.door.of_each();
        if let Some(count) = of_each.get_mut(&self.of) {
            *count -= 1;
            if *count == 0 {
                of_each.remove(&self.of);
            }
        }
    }
}

/// Takes connections until `stop`, and then waits for them to end. Over the limits, one is closed
/// at once, which costs next to nothing.
async fn accept<S, F>(listener: TcpListener, door: Arc<Door>, stop: CancellationToken, serve: S)
where
    S: Fn(TcpStream, SocketAddr, Admitted) -> F,
    F: Future<Output = ()> + Send + 'static,
{
    // Dropped with this task, when the server gives up waiting.
    let mut open = JoinSet::new();
    loop {
        let accepted = tokio::select! {
            () = stop.cancelled() => break,
            accepted = listener.accept() => accepted,
        };
        while open.try_join_next().is_some() {}
        let (stream, peer): (TcpStream, SocketAddr) = match accepted {
            Ok(accepted) => accepted,
            Err(error) => {
                tracing::warn!(%error, "could not take a connection");
                sleep(BREATH).await;
                continue;
            }
        };
        let Some(place) = door.admit(peer.ip()) else {
            continue;
        };
        // Without it, small frames wait for one another.
        if let Err(error) = stream.set_nodelay(true) {
            tracing::warn!(%error, "could not turn off the delay of a connection");
        }
        open.spawn(serve(stream, peer, place));
    }
    drop(listener);
    while open.join_next().await.is_some() {}
}

/// The greeting of TLS with whoever asks for our name. `None` for another name, for the check of
/// the authority, which ends with the greeting, and for what is not TLS.
async fn greet<I>(
    stream: I,
    certificates: &Certificates,
    lending: Option<&Borrowed>,
) -> Option<Greeted<I>>
where
    I: AsyncRead + AsyncWrite + Unpin,
{
    let start = LazyConfigAcceptor::new(Acceptor::default(), stream)
        .await
        .ok()?;
    let hello = start.client_hello();
    let proving = hello
        .alpn()
        .is_some_and(|mut protocols| protocols.any(|protocol| protocol == PROVING));
    if !certificates.answers(hello.server_name(), proving) {
        return None;
    }
    let way = hello
        .alpn()
        .is_some_and(|mut protocols| protocols.any(|protocol| protocol == WAY_ALPN));
    let lent = lending.filter(|_| way && !proving);
    let config = if proving {
        certificates.proving()?
    } else if lent.is_some() {
        let mut config = (*certificates.serving()?).clone();
        config.alpn_protocols = vec![WAY_ALPN.to_vec()];
        Arc::new(config)
    } else {
        certificates.serving()?
    };
    let mut stream = start.into_stream(config).await.ok()?;
    if proving {
        let _ = stream.shutdown().await;
        return None;
    }
    Some(match lent {
        Some(lent) => Greeted::Way(stream, Arc::clone(lent)),
        None => Greeted::Page(stream),
    })
}

/// HTTP/1.1 on a connection, ended in order when the server stops.
async fn converse<I, S>(stream: I, service: S, stop: CancellationToken)
where
    I: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    S: HttpService<Incoming>,
    S::Error: Into<Box<dyn std::error::Error + Send + Sync>>,
    S::ResBody: Send + 'static,
    <S::ResBody as hyper::body::Body>::Data: Send,
    <S::ResBody as hyper::body::Body>::Error: Into<Box<dyn std::error::Error + Send + Sync>>,
{
    let mut connection = pin!(
        http1::Builder::new()
            .timer(TokioTimer::new())
            .header_read_timeout(HEADERS)
            .max_buf_size(BUFFER)
            .serve_connection(TokioIo::new(stream), service)
            .with_upgrades()
    );
    tokio::select! {
        _ = connection.as_mut() => return,
        () = stop.cancelled() => connection.as_mut().graceful_shutdown(),
    }
    let _ = connection.await;
}
