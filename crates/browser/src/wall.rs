//! The proxy every browser goes through for everything, loopback included. It resolves a name once,
//! checks every address it stands for, and connects to what it checked, so that no page reaches
//! inside by a name that points there, a redirect, a frame or a socket.

use std::{
    collections::BTreeSet,
    convert::Infallible,
    future::Future,
    net::{Ipv4Addr, SocketAddr},
    pin::Pin,
    sync::{
        Arc, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use anarchy_tools::{bridge, drop_hop_by_hop, send_over};
use http_body_util::{BodyExt, Either, Full};
use hyper::{
    Method, Request, Response, StatusCode, Uri,
    body::{Bytes, Incoming},
    header::{self, HeaderValue},
    http::uri::Authority,
    server::conn::http1,
    service::service_fn,
    upgrade,
};
use hyper_util::rt::TokioIo;
use rustls::pki_types::ServerName;
use tokio::{
    io::{AsyncRead, AsyncWrite, copy_bidirectional},
    net::{TcpListener, TcpStream, lookup_host},
    sync::{Mutex, broadcast},
    time::timeout,
};
use tokio_rustls::{TlsAcceptor, TlsConnector};
use tokio_util::sync::{CancellationToken, DropGuard};

use crate::{
    address::{Place, place},
    adverts::{Whole, unwanted},
    certificate::{Front, Loan, MARK},
    profile::{HomeWay, Proxy, Reached},
};

pub(crate) const RESOLVE_WITHIN: Duration = Duration::from_secs(10);
pub(crate) const CONNECT_WITHIN: Duration = Duration::from_secs(10);
/// How long the app has to begin its answer. One being built may take long.
const ANSWER_WITHIN: Duration = Duration::from_secs(5 * 60);
/// How long the ports found are believed. A page asks for many things at once.
const PORTS_FOR: Duration = Duration::from_secs(1);
/// A port not among them is looked for again once they are this old, for an app just started.
const PORTS_SETTLED: Duration = Duration::from_millis(200);
pub(crate) const REFUSAL: &str = "anarchy does not let a page reach this address.";
/// Cuts a tunnel may leave unheard before it takes any for its own.
const CUTS: usize = 8;

/// Tells the ports listened on by the apps of the project of a folder.
pub type LocalPorts =
    Arc<dyn Fn(String) -> Pin<Box<dyn Future<Output = Vec<u16>> + Send>> + Send + Sync>;

/// Why another computer of the account gave no connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missed {
    /// It does not answer, or lends nothing now.
    Gone,
    /// It opens no such place.
    Refused,
    /// It answers, and the place does not.
    Unanswered,
}

/// Connects to a host and a port by the internet of the computer of a key.
pub type Through = Arc<
    dyn Fn(String, String, u16) -> Pin<Box<dyn Future<Output = Result<Reached, Missed>> + Send>>
        + Send
        + Sync,
>;

/// What a browser may reach.
pub(crate) struct Rule {
    /// Names never reached: those the server is known by.
    pub(crate) closed: Vec<String>,
    pub(crate) ports: LocalPorts,
    /// The folders whose apps are reached: those the agent worked in with this browser.
    folders: std::sync::Mutex<BTreeSet<String>>,
    seen: Mutex<Option<(Instant, Vec<u16>)>>,
    pub(crate) whole: Arc<Whole>,
    /// The other address everything public goes out by.
    way: Option<Proxy>,
    /// Or the computer of the account whose internet it goes out by.
    home: Option<(HomeWay, Option<Through>)>,
    /// It did not answer the last time it was asked.
    home_gone: AtomicBool,
    /// The tabs now at a site where everything is fetched. While there is one, all is.
    through: std::sync::Mutex<BTreeSet<String>>,
    /// Only a browser that may use a certificate has one.
    front: Option<Arc<Front>>,
    /// The certificates yeses lent, one to a tab, while they are.
    loans: std::sync::Mutex<Vec<Arc<Loan>>>,
    /// Says which site's tunnels are cut, so that what the browser had open to it begins again
    /// through the wall's own face.
    cut: broadcast::Sender<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub(crate) enum Unreached {
    #[error("{REFUSAL}")]
    Forbidden,
    #[error("the address did not answer")]
    Unreachable,
}

impl Rule {
    pub(crate) fn new(
        closed: Vec<String>,
        ports: LocalPorts,
        whole: Arc<Whole>,
        way: Option<Proxy>,
    ) -> Self {
        Self {
            closed,
            ports,
            folders: std::sync::Mutex::default(),
            seen: Mutex::default(),
            whole,
            through: std::sync::Mutex::default(),
            way,
            home: None,
            home_gone: AtomicBool::new(false),
            front: None,
            loans: std::sync::Mutex::default(),
            cut: broadcast::Sender::new(CUTS),
        }
    }

    /// Goes out by the internet of `home`. Without what connects there, nothing does.
    pub(crate) fn by_home(mut self, home: HomeWay, through: Option<Through>) -> Self {
        self.home = Some((home, through));
        self
    }

    pub(crate) fn home(&self) -> Option<&HomeWay> {
        self.home.as_ref().map(|(home, _)| home)
    }

    /// The name of the computer it goes out by, while it does not answer.
    pub(crate) fn home_gone(&self) -> Option<&str> {
        let gone = self.home_gone.load(Ordering::Relaxed);
        self.home().filter(|_| gone).map(|home| home.name.as_str())
    }

    /// With the face by which a certificate is used.
    pub(crate) fn fronted(mut self, front: Arc<Front>) -> Self {
        self.front = Some(front);
        self
    }

    pub(crate) fn front(&self) -> Option<&Arc<Front>> {
        self.front.as_ref()
    }

    pub(crate) fn lend(&self, loan: Arc<Loan>) {
        let authority = loan.authority.clone();
        let mut loans = self.loans();
        loans.retain(|one| one.tab != loan.tab && !one.is_over());
        loans.push(loan);
        drop(loans);
        // Failing means that nothing is open.
        let _ = self.cut.send(authority);
    }

    pub(crate) fn end_loan(&self, ended: &Arc<Loan>) {
        self.loans().retain(|one| !Arc::ptr_eq(one, ended));
    }

    fn loans(&self) -> std::sync::MutexGuard<'_, Vec<Arc<Loan>>> {
        // Nothing done under this lock can panic halfway.
        self.loans.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether a certificate is lent for this site, to any tab.
    fn lends(&self, authority: &str) -> bool {
        self.loans()
            .iter()
            .any(|loan| loan.authority == authority && !loan.is_over())
    }

    /// The loan a request for this site is marked with.
    fn marked(&self, authority: &str, said: &HeaderValue) -> Option<Arc<Loan>> {
        self.loans()
            .iter()
            .find(|loan| loan.authority == authority && loan.is_marked(said))
            .cloned()
    }

    fn through(&self) -> std::sync::MutexGuard<'_, BTreeSet<String>> {
        // Nothing done under this lock can panic halfway.
        self.through.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A tab is now at this site, or is gone when there is none.
    pub(crate) fn at(&self, tab: &str, site: Option<&str>) {
        if site.is_some_and(|site| self.whole.has(site)) {
            self.through().insert(tab.to_owned());
        } else {
            self.through().remove(tab);
        }
    }

    fn folders(&self) -> std::sync::MutexGuard<'_, BTreeSet<String>> {
        // Nothing done under this lock can panic halfway.
        self.folders.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn serve_folder(&self, folder: &str) {
        self.folders().insert(folder.to_owned());
    }

    /// The addresses of `host` that may be asked, or why none.
    pub(crate) async fn check(&self, host: &str, port: u16) -> Result<Vec<SocketAddr>, Unreached> {
        let bare = host.trim_start_matches('[').trim_end_matches(']');
        let name = bare.trim_end_matches('.').to_ascii_lowercase();
        if self.closed.contains(&name) || (unwanted(&name) && self.through().is_empty()) {
            return Err(Unreached::Forbidden);
        }
        let found = timeout(RESOLVE_WITHIN, lookup_host((bare, port))).await;
        let Ok(Ok(found)) = found else {
            return Err(Unreached::Unreachable);
        };
        let found: Vec<_> = found.collect();
        for address in &found {
            match place(address.ip()) {
                Place::Public => {}
                Place::Here if self.is_of_the_project(port).await => {}
                // One bad address among good ones is a name not to be trusted.
                Place::Here | Place::Forbidden => return Err(Unreached::Forbidden),
            }
        }
        if found.is_empty() {
            return Err(Unreached::Unreachable);
        }
        Ok(found)
    }

    async fn is_of_the_project(&self, port: u16) -> bool {
        let mut seen = self.seen.lock().await;
        if let Some((at, ports)) = &*seen
            && at.elapsed() < PORTS_FOR
            && (ports.contains(&port) || at.elapsed() < PORTS_SETTLED)
        {
            return ports.contains(&port);
        }
        let folders: Vec<_> = self.folders().iter().cloned().collect();
        let mut ports = Vec::new();
        for folder in folders {
            ports.extend((self.ports)(folder).await);
        }
        let found = ports.contains(&port);
        *seen = Some((Instant::now(), ports));
        found
    }

    async fn reach(&self, host: &str, port: u16) -> Result<Reached, Unreached> {
        let Some((home, through)) = &self.home else {
            return self.reach_from_here(host, port).await;
        };
        match self.check(host, port).await {
            // The apps of the project are on this computer, which no other way reaches.
            Ok(found) if found.iter().any(|at| place(at.ip()) != Place::Public) => {
                return self.reach_from_here(host, port).await;
            }
            // A name only the other computer may know is for it to resolve, and check.
            Ok(_) | Err(Unreached::Unreachable) => {}
            Err(why) => return Err(why),
        }
        let asked = match through {
            Some(through) => through(home.key.clone(), host.to_owned(), port).await,
            None => Err(Missed::Gone),
        };
        // Going out from here is not "nothing goes out": neither the page nor the bot is told.
        let nothing_goes = matches!(asked, Err(Missed::Gone)) && !home.or_here;
        self.home_gone.store(nothing_goes, Ordering::Relaxed);
        match asked {
            Ok(stream) => Ok(stream),
            // Only when the person said so does it go out by the connection of this server.
            Err(Missed::Gone) if home.or_here => self.reach_from_here(host, port).await,
            Err(Missed::Refused) => Err(Unreached::Forbidden),
            Err(Missed::Gone | Missed::Unanswered) => Err(Unreached::Unreachable),
        }
    }

    async fn reach_from_here(&self, host: &str, port: u16) -> Result<Reached, Unreached> {
        for address in self.check(host, port).await? {
            // The apps of the project are on this computer, which no other address reaches.
            match &self.way {
                Some(way) if place(address.ip()) == Place::Public => {
                    if let Some(stream) = way.tunnel(address).await {
                        return Ok(stream);
                    }
                }
                _ => {
                    let connecting = TcpStream::connect(address);
                    if let Ok(Ok(stream)) = timeout(CONNECT_WITHIN, connecting).await {
                        return Ok(Box::new(stream));
                    }
                }
            }
        }
        Err(Unreached::Unreachable)
    }
}

/// Listening on this machine until dropped, when what goes through it is cut.
pub(crate) struct Wall {
    pub(crate) address: SocketAddr,
    _stop: DropGuard,
}

impl Wall {
    pub(crate) async fn start(rule: Arc<Rule>) -> std::io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let address = listener.local_addr()?;
        let stop = CancellationToken::new();
        let serving = stop.clone();
        tokio::spawn(async move {
            while let Some(Ok((stream, _))) = serving.run_until_cancelled(listener.accept()).await {
                let (rule, stop) = (Arc::clone(&rule), serving.clone());
                tokio::spawn(async move {
                    let service =
                        service_fn(|request| pass(Arc::clone(&rule), stop.clone(), request));
                    let connection = http1::Builder::new()
                        .serve_connection(TokioIo::new(stream), service)
                        .with_upgrades();
                    // Failing means the browser closed it.
                    let _ = stop.run_until_cancelled(connection).await;
                });
            }
        });
        Ok(Self {
            address,
            _stop: stop.drop_guard(),
        })
    }
}

type Answer = Response<Either<Incoming, Full<Bytes>>>;

fn refuse(status: StatusCode, why: &'static str) -> Answer {
    let mut answer = Response::new(Either::Right(Full::new(Bytes::from_static(why.as_bytes()))));
    *answer.status_mut() = status;
    answer.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    answer
}

fn refused(why: Unreached) -> Answer {
    match why {
        Unreached::Forbidden => refuse(StatusCode::FORBIDDEN, REFUSAL),
        Unreached::Unreachable => refuse(StatusCode::BAD_GATEWAY, "The address did not answer."),
    }
}

async fn pass(
    rule: Arc<Rule>,
    stop: CancellationToken,
    mut request: Request<Incoming>,
) -> Result<Answer, Infallible> {
    let Some(authority) = request.uri().authority().cloned() else {
        return Ok(refuse(StatusCode::BAD_REQUEST, "Only a proxy."));
    };
    let is_tunnel = request.method() == Method::CONNECT;
    // Secure pages and every socket come by a tunnel, so a plain one is all that is read.
    if !is_tunnel && request.uri().scheme_str() != Some("http") {
        return Ok(refuse(StatusCode::BAD_REQUEST, "Only web addresses."));
    }
    let port = authority
        .port_u16()
        .unwrap_or(if is_tunnel { 443 } else { 80 });
    let name = authority.host().trim_end_matches('.').to_ascii_lowercase();
    let site = format!("{name}:{port}");
    if is_tunnel
        && let Some(front) = rule.front().cloned()
        && rule.lends(&site)
    {
        if let Err(why) = rule.check(authority.host(), port).await {
            return Ok(refused(why));
        }
        let tunnel = upgrade::on(&mut request);
        tokio::spawn(async move {
            let until = stop.clone();
            until
                .run_until_cancelled(answer_as_the_site(
                    rule, front, authority, port, stop, tunnel,
                ))
                .await;
        });
        return Ok(Response::new(Either::Right(Full::default())));
    }
    let mut server = match rule.reach(authority.host(), port).await {
        Ok(server) => server,
        Err(why) => return Ok(refused(why)),
    };
    if is_tunnel {
        let tunnel = upgrade::on(&mut request);
        let cut = rule.front().map(|_| rule.cut.subscribe());
        tokio::spawn(async move {
            stop.run_until_cancelled(async {
                if let Ok(browser) = tunnel.await {
                    let mut browser = TokioIo::new(browser);
                    // Failing means one of the two ends closed.
                    tokio::select! {
                        _ = copy_bidirectional(&mut browser, &mut server) => {}
                        () = cut_for(cut, site) => {}
                    }
                }
            })
            .await;
        });
        return Ok(Response::new(Either::Right(Full::default())));
    }
    Ok(forward(server, request, &authority, stop).await)
}

/// Ends once the tunnels of `site` are cut, never for a browser that lends nothing.
async fn cut_for(cut: Option<broadcast::Receiver<String>>, site: String) {
    let Some(mut cut) = cut else {
        return std::future::pending().await;
    };
    // One that lost a cut cannot know it was not its own.
    while cut.recv().await.is_ok_and(|cut| cut != site) {}
}

/// Speaks with the browser as the site a certificate is lent for, and with the site itself: with
/// the certificate for what carries the mark of the loan, and without it for the rest.
async fn answer_as_the_site(
    rule: Arc<Rule>,
    front: Arc<Front>,
    authority: Authority,
    port: u16,
    stop: CancellationToken,
    tunnel: upgrade::OnUpgrade,
) {
    let Ok(browser) = tunnel.await else {
        return;
    };
    let acceptor = TlsAcceptor::from(Arc::clone(&front.server));
    let Ok(browser) = acceptor.accept(TokioIo::new(browser)).await else {
        return;
    };
    let site = format!(
        "{}:{port}",
        authority.host().trim_end_matches('.').to_ascii_lowercase()
    );
    let service = service_fn(|mut request: Request<Incoming>| {
        let (rule, front, authority, stop) = (
            Arc::clone(&rule),
            Arc::clone(&front),
            authority.clone(),
            stop.clone(),
        );
        // Never to the site, whatever it says.
        let said = request.headers_mut().remove(MARK);
        let loan = said.and_then(|said| rule.marked(&site, &said));
        let client = loan.map_or_else(|| Arc::clone(&front.plain), |loan| Arc::clone(&loan.client));
        async move {
            let host = authority
                .host()
                .trim_start_matches('[')
                .trim_end_matches(']');
            let Ok(name) = ServerName::try_from(host.to_owned()) else {
                return Ok::<_, Infallible>(refused(Unreached::Unreachable));
            };
            let server = match rule.reach(authority.host(), port).await {
                Ok(server) => server,
                Err(why) => return Ok(refused(why)),
            };
            let secure = TlsConnector::from(client).connect(name, server);
            Ok(match timeout(CONNECT_WITHIN, secure).await {
                Ok(Ok(server)) => forward(server, request, &authority, stop).await,
                _ => refused(Unreached::Unreachable),
            })
        }
    });
    // Failing means the browser closed it.
    let _ = http1::Builder::new()
        .serve_connection(TokioIo::new(browser), service)
        .with_upgrades()
        .await;
}

/// Asks a server what the browser asked, and answers with what it says.
async fn forward<S>(
    server: S,
    mut request: Request<Incoming>,
    authority: &Authority,
    stop: CancellationToken,
) -> Answer
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let from_browser = request
        .headers()
        .contains_key(header::UPGRADE)
        .then(|| upgrade::on(&mut request));
    let (mut parts, body) = request.into_parts();
    let path = parts.uri.path_and_query().cloned();
    parts.uri = path.map(Uri::from).unwrap_or_default();
    drop_hop_by_hop(&mut parts.headers);
    if let Ok(host) = HeaderValue::from_str(authority.as_str()) {
        parts.headers.insert(header::HOST, host);
    }
    let asked = Request::from_parts(parts, body.boxed());
    let until = stop.clone().cancelled_owned();
    let answered = timeout(ANSWER_WITHIN, send_over(server, asked, until)).await;
    let Ok(Some(mut answer)) = answered else {
        return refused(Unreached::Unreachable);
    };
    if answer.status() == StatusCode::SWITCHING_PROTOCOLS
        && let Some(from_browser) = from_browser
    {
        let from_server = upgrade::on(&mut answer);
        tokio::spawn(async move {
            stop.run_until_cancelled(bridge(from_browser, from_server))
                .await;
        });
    }
    let (mut parts, body) = answer.into_parts();
    drop_hop_by_hop(&mut parts.headers);
    Response::from_parts(parts, Either::Left(body))
}

#[cfg(test)]
mod tests {
    use std::{net::Ipv4Addr, sync::Arc};

    use anyhow::{Result, ensure};
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    use super::{LocalPorts, Missed, Rule, Through, Unreached};
    use crate::{
        adverts::Whole,
        profile::{HomeWay, Proxy, Reached},
    };

    /// One no page of the tests is ever connected to: only what a proxy answers is heard.
    const PUBLIC: &str = "93.184.215.14";

    fn rule(way: Option<Proxy>) -> Rule {
        let ports: LocalPorts = Arc::new(|_| Box::pin(async { Vec::new() }));
        Rule::new(Vec::new(), ports, Arc::new(Whole::default()), way)
    }

    /// Another address on this machine, which lets in who says `ana` and `s3cret`, or answers
    /// nobody.
    async fn proxy(silent: bool) -> Result<u16> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let port = listener.local_addr()?.port();
        tokio::spawn(async move {
            let mut held = Vec::new();
            while let Ok((mut stream, _)) = listener.accept().await {
                if silent {
                    held.push(stream);
                    continue;
                }
                let mut asked = Vec::new();
                while !asked.ends_with(b"\r\n\r\n") {
                    let Ok(byte) = stream.read_u8().await else {
                        break;
                    };
                    asked.push(byte);
                }
                let right = String::from_utf8_lossy(&asked)
                    .contains("Proxy-Authorization: Basic YW5hOnMzY3JldA==");
                let answer = if right {
                    "HTTP/1.1 200 Connection established\r\n\r\n"
                } else {
                    "HTTP/1.1 407 Proxy Authentication Required\r\n\r\n"
                };
                // Failing means who asked went away.
                let _ = stream.write_all(answer.as_bytes()).await;
                held.push(stream);
            }
        });
        Ok(port)
    }

    fn way(port: u16, password: &str, local: bool) -> Option<Proxy> {
        Some(Proxy {
            address: format!("http://127.0.0.1:{port}"),
            user: Some("ana".into()),
            password: Some(password.into()),
            local,
        })
    }

    #[tokio::test]
    async fn when_the_other_address_fails_nothing_goes_out_by_the_normal_way() -> Result<()> {
        let (answering, silent) = (proxy(false).await?, proxy(true).await?);
        let right = rule(way(answering, "s3cret", true));
        ensure!(right.reach(PUBLIC, 80).await.is_ok(), "the right password");
        let gone = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let down = gone.local_addr()?.port();
        drop(gone);
        for (why, way) in [
            ("a wrong password", way(answering, "other", true)),
            ("nobody there", way(down, "s3cret", true)),
            ("no answer", way(silent, "s3cret", true)),
            ("on this machine, unasked", way(answering, "s3cret", false)),
        ] {
            let reached = rule(way).reach(PUBLIC, 80).await;
            ensure!(matches!(reached, Err(Unreached::Unreachable)), "{why}");
        }
        Ok(())
    }

    /// Another computer that answers `told` to whatever is asked, and keeps what was.
    fn through(told: Option<Missed>) -> (Through, Arc<std::sync::Mutex<Vec<String>>>) {
        let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
        let kept = Arc::clone(&asked);
        let through: Through = Arc::new(move |_, host, port| {
            let kept = Arc::clone(&kept);
            Box::pin(async move {
                if let Ok(mut kept) = kept.lock() {
                    kept.push(format!("{host}:{port}"));
                }
                match told {
                    None => Ok(Box::new(tokio::io::duplex(64).0) as Reached),
                    Some(missed) => Err(missed),
                }
            })
        });
        (through, asked)
    }

    fn home(or_here: bool) -> HomeWay {
        HomeWay {
            key: "key".to_owned(),
            name: "Casa".to_owned(),
            or_here,
        }
    }

    /// Catches the server going out by its own connection when the computer at home is gone, and
    /// a private address being handed to it.
    #[tokio::test]
    async fn a_browser_that_goes_out_by_home_never_goes_out_here_unasked() -> Result<()> {
        let (reached, asked) = through(None);
        let by_home = rule(None).by_home(home(false), Some(reached));
        ensure!(by_home.reach("only-at-home.invalid", 443).await.is_ok());
        ensure!(by_home.reach(PUBLIC, 443).await.is_ok());
        for inside in ["192.168.0.1", "169.254.169.254", "10.0.0.1"] {
            let reached = by_home.reach(inside, 80).await;
            ensure!(matches!(reached, Err(Unreached::Forbidden)), "{inside}");
        }
        let told = asked.lock().map(|asked| asked.len()).unwrap_or_default();
        ensure!(told == 2, "{told}");

        let (gone, _) = through(Some(Missed::Gone));
        for through in [Some(gone), None] {
            let by_home = rule(None).by_home(home(false), through);
            let reached = by_home.reach(PUBLIC, 443).await;
            ensure!(matches!(reached, Err(Unreached::Unreachable)));
            ensure!(by_home.home_gone() == Some("Casa"));
        }
        let (refused, _) = through(Some(Missed::Refused));
        let by_home = rule(None).by_home(home(true), Some(refused));
        let reached = by_home.reach(PUBLIC, 443).await;
        ensure!(
            matches!(reached, Err(Unreached::Forbidden)),
            "no way round a no"
        );
        ensure!(by_home.home_gone().is_none());
        Ok(())
    }

    #[tokio::test]
    async fn advertising_is_refused_unless_the_person_wants_the_whole_site() -> Result<()> {
        let rule = rule(None);
        let asked = async |rule: &Rule| rule.check("stats.doubleclick.net", 443).await;
        ensure!(asked(&rule).await == Err(Unreached::Forbidden));
        rule.whole.set("shop.example", true);
        rule.at("tab", Some("shop.example"));
        ensure!(asked(&rule).await != Err(Unreached::Forbidden));
        rule.at("tab", None);
        ensure!(asked(&rule).await == Err(Unreached::Forbidden));
        Ok(())
    }
}
