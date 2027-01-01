//! A bridge and the service of the accounts, imitated on this computer: it speaks the protocol of
//! `docs/line.md`, and a test says what the person would say on the site.

use std::{
    collections::{HashMap, HashSet},
    io::Cursor,
    net::{Ipv4Addr, SocketAddr},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicI64, AtomicU16, AtomicU32, AtomicU64, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anarchy_core::CentralEntry;
use anarchy_line::{
    ALPN, Confirmation, EXPORTER, Event, Homes, Identity, Join, Limits, Line, Message, OtherHome,
    PORTS, Peer, Purpose, Refusal, ServerPass, SiteAsk, Ticket, VERSION, challenge,
    entry::{ASK, Ask, OFFERS, seal},
    is_challenge_value, is_this_computer, mark,
    telegram::{self, Want},
    verify, verify_certify,
};
use anarchy_tools::{OauthError, provider};
use anyhow::{Context, Result, bail, ensure};
use http_body_util::{BodyExt, Full};
use hyper::{
    Method, Request, Response, StatusCode,
    body::{Bytes, Incoming},
    server::conn::http1,
    service::service_fn,
};
use hyper_util::rt::TokioIo;
use rustls::{
    ServerConfig,
    pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject},
    server::Acceptor,
};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, join},
    net::{TcpListener, TcpStream},
    time::{sleep, timeout},
};
use tokio_rustls::TlsAcceptor;
use tokio_util::{sync::CancellationToken, task::TaskTracker};

use crate::PretendedEntry;

const PATIENCE: Duration = Duration::from_secs(20);
/// Between two cuts of the lines, as the bridge falls.
const CUT_AGAIN: Duration = Duration::from_millis(100);
/// How long a ticket of the imitated service lives.
const TICKET: i64 = 60;
/// The e-mail of every account of the imitated service, with its middle left out.
pub const ACCOUNT: &str = "m•••a@exemplo.com";

/// What the name servers of the imitated domain hold, by the name asked.
pub type Records = Arc<Mutex<HashMap<String, String>>>;

const LIMITS: Limits = Limits {
    streams: 256,
    window: 256 * 1024,
    ping_every: None,
    silence: Duration::from_secs(100),
};

/// What a home that joined, or wants to, is to the service.
#[derive(Default)]
struct Home {
    /// Once of an account.
    name: Option<String>,
    label: String,
    line: Option<Line>,
    /// Waiting to be compared by the person.
    code: Option<String>,
    /// It said which account it has at the authority, without which no name is certified.
    issuer: bool,
    /// It said it lends its internet.
    lends: bool,
    /// Which account it is of, when not the one of the others.
    account: u32,
    /// The version of the program, as it last said.
    program: Option<String>,
}

/// What the site gave a browser whose person signed in.
struct Grant {
    mark: String,
    challenge: String,
    label: String,
}

struct Shared {
    domain: String,
    encryption: Arc<ServerConfig>,
    tickets: Identity,
    /// By their public key.
    homes: Mutex<HashMap<String, Home>>,
    /// Good once.
    grants: Mutex<HashMap<String, Grant>>,
    /// The words that put a new computer in the account, each good once.
    words: Mutex<HashSet<String>>,
    records: Records,
    /// Where the bridge says it takes the visitors of the names.
    visitors_at: AtomicU16,
    /// What the homes said, in order, with the key of who said it.
    said: Mutex<Vec<(String, Message)>>,
    names: AtomicU32,
    /// How far the clock the service tells is ahead, in seconds.
    ahead: AtomicI64,
    /// Added to every piece passed for a visitor, in milliseconds.
    delay: AtomicU64,
    /// The name of the next home that joins, which another may have had.
    next_name: Mutex<Option<String>>,
    /// Given to the next homes that are welcomed, in the place of their own name.
    lie: Mutex<Option<String>>,
    /// Given to the next homes that are welcomed, in the place of the key of the tickets.
    forged: Mutex<Option<String>>,
    /// The service is given a key of the bridge for every code, as if it were the home's.
    impostor: AtomicBool,
    /// The site of the accounts, once a test has it enter services.
    site: Mutex<Option<Site>>,
    /// The service knows nothing of homes that lend their internet, as one of before.
    lists_nobody: AtomicBool,
}

impl Shared {
    fn homes(&self) -> MutexGuard<'_, HashMap<String, Home>> {
        self.homes.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The next of the numbers, which name homes, tickets and grants.
    fn number(&self) -> u32 {
        self.names.fetch_add(1, Ordering::Relaxed) + 1
    }

    /// Gives the home of `key` a name, in an account where it is called `label`.
    fn join(&self, key: &str, label: &str) -> String {
        let chosen = self
            .next_name
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        let name = chosen.unwrap_or_else(|| format!("home{}.{}", self.number(), self.domain));
        if let Some(home) = self.homes().get_mut(key) {
            home.name = Some(name.clone());
            label.clone_into(&mut home.label);
            home.code = None;
        }
        name
    }

    fn time(&self) -> i64 {
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let seconds = now.map_or(0, |now| now.as_secs());
        i64::try_from(seconds).unwrap_or_default() + self.ahead.load(Ordering::Relaxed)
    }

    /// What this home is told of itself.
    fn answer(&self, key: &str) -> Message {
        let homes = self.homes();
        let Some((name, home)) = homes
            .get(key)
            .and_then(|home| Some((home.name.clone()?, home)))
        else {
            return Message::Unlinked { time: self.time() };
        };
        let lie = self.lie.lock().unwrap_or_else(PoisonError::into_inner);
        let forged = self.forged.lock().unwrap_or_else(PoisonError::into_inner);
        Message::Welcome {
            name: lie.clone().unwrap_or(name),
            label: home.label.clone(),
            port: self.visitors_at.load(Ordering::Relaxed),
            ticket_key: forged.clone().unwrap_or_else(|| self.tickets.public()),
            time: self.time(),
            account: Some(ACCOUNT.to_owned()),
            homes: (!self.lists_nobody.load(Ordering::Relaxed)).then(|| {
                let others = homes.iter().filter(|(other, one)| {
                    *other != key && one.account == home.account && one.name.is_some()
                });
                Homes {
                    home: key.to_owned(),
                    made: self.time(),
                    homes: others
                        .filter_map(|(key, one)| {
                            Some(OtherHome {
                                key: key.clone(),
                                name: one.name.clone()?,
                                port: self.visitors_at.load(Ordering::Relaxed),
                                label: one.label.clone(),
                                lends: one.lends,
                            })
                        })
                        .collect(),
                }
                .sign(&self.tickets)
            }),
            from: None,
            servers: true,
        }
    }

    /// Tells every home with a line how its account stands.
    fn tell_all(&self) {
        let lines: Vec<_> = self
            .homes()
            .iter()
            .filter_map(|(key, home)| Some((key.clone(), home.line.clone()?)))
            .collect();
        for (key, line) in lines {
            // One that fell hears of it when it comes back.
            let _ = line.say(&self.answer(&key));
        }
    }

    /// The other computers of the account, which every home that joined is of.
    fn peers(&self, key: &str) -> Vec<Peer> {
        let now = self.time();
        let port = self.visitors_at.load(Ordering::Relaxed);
        let homes = self.homes();
        let others = homes.iter().filter(|(other, _)| *other != key);
        others
            .filter_map(|(_, home)| {
                Some(Peer {
                    name: home.name.clone()?,
                    label: home.label.clone(),
                    port,
                    online: home.line.is_some(),
                    seen_at: now,
                    program: home.program.clone(),
                })
            })
            .collect()
    }

    /// A pass for the home of `key` to come to the one of this name.
    fn introduce(&self, key: &str, to: &str) -> Option<String> {
        let home = self.key_of(|home| home.name.as_deref() == Some(to))?;
        let pass = ServerPass {
            home,
            from: key.to_owned(),
            id: self.number().to_string(),
            until: self.time() + TICKET,
        };
        Some(pass.sign(&self.tickets))
    }

    fn words(&self) -> MutexGuard<'_, HashSet<String>> {
        self.words.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn tell(&self, key: &str) -> Result<()> {
        let answer = self.answer(key);
        let line = self.homes().get(key).and_then(|home| home.line.clone());
        ensure!(line.context("no line")?.say(&answer), "the line is gone");
        Ok(())
    }

    fn key_of(&self, matches: impl Fn(&Home) -> bool) -> Option<String> {
        let homes = self.homes();
        let found = homes.iter().find(|(_, home)| matches(home));
        found.map(|(key, _)| key.clone())
    }
}

#[derive(Clone)]
struct Site {
    encryption: Arc<ServerConfig>,
    entry: Arc<PretendedEntry>,
}

pub struct Bridge {
    port: u16,
    shared: Arc<Shared>,
    /// The listener and what it took, while the bridge is up.
    up: Option<(CancellationToken, TaskTracker)>,
}

impl Bridge {
    /// A bridge of `domain` on a free port of this computer, showing the certificate of
    /// `bridge.<domain>` in `chain` with its `key`, both in PEM.
    ///
    /// # Errors
    ///
    /// Fails when the certificate cannot be used or no port can be had.
    pub async fn start(domain: &str, chain: &str, key: &str) -> Result<Self> {
        let encryption = showing(chain, key, ALPN)?;
        let shared = Arc::new(Shared {
            domain: domain.to_owned(),
            encryption: Arc::new(encryption),
            tickets: Identity::make()?.0,
            homes: Mutex::default(),
            grants: Mutex::default(),
            words: Mutex::default(),
            records: Records::default(),
            visitors_at: AtomicU16::new(PORTS[0]),
            said: Mutex::default(),
            names: AtomicU32::new(0),
            ahead: AtomicI64::new(0),
            delay: AtomicU64::new(0),
            next_name: Mutex::default(),
            lie: Mutex::default(),
            forged: Mutex::default(),
            impostor: AtomicBool::new(false),
            site: Mutex::default(),
            lists_nobody: AtomicBool::new(false),
        });
        let mut bridge = Self {
            port: 0,
            shared,
            up: None,
        };
        bridge.up().await?;
        Ok(bridge)
    }

    /// Has the site of the accounts answer under the domain, at the same port, showing the
    /// certificate in `chain` with its `key`, and enter services as `entry` does.
    ///
    /// # Errors
    ///
    /// Fails when the certificate cannot be used.
    pub fn serve_site(&self, chain: &str, key: &str, entry: Arc<PretendedEntry>) -> Result<()> {
        let encryption = Arc::new(showing(chain, key, b"http/1.1")?);
        let mut site = self
            .shared
            .site
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *site = Some(Site { encryption, entry });
        Ok(())
    }

    #[must_use]
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Listens again, on the same port and knowing the same homes.
    ///
    /// # Errors
    ///
    /// Fails when the port cannot be had.
    pub async fn up(&mut self) -> Result<()> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, self.port)).await?;
        self.port = listener.local_addr()?.port();
        let (stop, tasks) = (CancellationToken::new(), TaskTracker::new());
        let accepting = accept(listener, Arc::clone(&self.shared), tasks.clone());
        tasks.spawn(stop.clone().run_until_cancelled_owned(accepting));
        self.up = Some((stop, tasks));
        Ok(())
    }

    /// Falls and comes back at another port, as a bridge whose machine gave the one it had to
    /// another site.
    ///
    /// # Errors
    ///
    /// Fails when no other port is free.
    pub async fn moved(&mut self) -> Result<()> {
        self.down().await;
        self.port = 0;
        self.up().await
    }

    /// Falls, cutting everything.
    pub async fn down(&mut self) {
        let Some((stop, tasks)) = self.up.take() else {
            return;
        };
        stop.cancel();
        tasks.close();
        // A line still saying hello at one cut is there at the next.
        loop {
            for home in self.shared.homes().values_mut() {
                if let Some(line) = home.line.take() {
                    line.cut();
                }
            }
            if timeout(CUT_AGAIN, tasks.wait()).await.is_ok() {
                break;
            }
        }
    }

    /// The person opened the link the home made, compared the code on the site and confirmed: the
    /// name the home now has. The service takes only the key of the mark in the link.
    ///
    /// # Errors
    ///
    /// Fails when the link has no mark, when no home comes to show its code, or when the key the
    /// bridge gives for the code is not the one of the mark.
    pub async fn confirm(&self, link: &str, label: &str) -> Result<String> {
        let written = self.followed(link, "link")?;
        let (code, of_key) = written
            .split_once('.')
            .context("no mark: a code alone links nothing")?;
        let until = tokio::time::Instant::now() + PATIENCE;
        let key = loop {
            if let Some(key) = self
                .shared
                .key_of(|home| home.code.as_deref() == Some(code))
            {
                break key;
            }
            ensure!(tokio::time::Instant::now() < until, "no home shows {code}");
            sleep(Duration::from_millis(20)).await;
        };
        let given = if self.shared.impostor.load(Ordering::Relaxed) {
            self.shared.tickets.public()
        } else {
            key.clone()
        };
        ensure!(
            mark(&given).as_deref() == Some(of_key),
            "the key is not the one of the link"
        );
        let name = self.shared.join(&key, label);
        self.shared.tell(&key)?;
        self.shared.tell_all();
        Ok(name)
    }

    /// The person opened the page a home sent them to, signed in and went on: the grant the site
    /// sends their browser back with, which is good once. The computer is to be called `label`.
    ///
    /// # Errors
    ///
    /// Fails when the address is not of the site, or leads back to another than this computer.
    pub fn grant(&self, url: &str, label: &str) -> Result<String> {
        let asked = self.asked(url, "join")?;
        ensure!(
            is_this_computer(&asked.back),
            "the site sends nobody to {}",
            asked.back
        );
        let grant = format!("grant-{}", self.shared.number());
        let given = Grant {
            mark: asked.mark,
            challenge: asked.challenge,
            label: label.to_owned(),
        };
        let mut grants = self
            .shared
            .grants
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        grants.insert(grant.clone(), given);
        Ok(grant)
    }

    /// The person typed the password of the account on the page of `url`: what the site sends
    /// their browser back with.
    ///
    /// # Errors
    ///
    /// Fails when the address is not of the site, or no home of this account has its mark.
    pub fn confirmation(&self, url: &str) -> Result<String> {
        let asked = self.asked(url, "confirm")?;
        let (home, _) = self.of_mark(&asked.mark)?;
        let confirmation = Confirmation {
            home,
            id: self.shared.number().to_string(),
            until: self.shared.time() + TICKET,
            of: asked.challenge,
        };
        Ok(confirmation.sign(&self.shared.tickets))
    }

    /// The person opened the page of the e-mail from the door of a home and said it is them: the
    /// ticket the site sends that same browser to the home with.
    ///
    /// # Errors
    ///
    /// Fails when the address is not of the site, or no home of this account has its mark.
    pub fn sure_by_mail(&self, url: &str) -> Result<String> {
        let (_, name) = self.of_mark(self.followed(url, "sure")?)?;
        self.sure_ticket(&name)
    }

    /// The key and the name of the home of the account that has this mark.
    fn of_mark(&self, of: &str) -> Result<(String, String)> {
        let homes = self.shared.homes();
        let mut marked = homes
            .iter()
            .filter(|(key, _)| mark(key).as_deref() == Some(of));
        let found = marked.find_map(|(key, home)| Some((key.clone(), home.name.clone()?)));
        found.context("no home of the account has this mark")
    }

    /// What comes after the `#` of the link to a page of the site, followed as a browser would:
    /// the site answers only where the bridge does, on its port.
    fn followed<'a>(&self, url: &'a str, page: &str) -> Result<&'a str> {
        let start = format!("https://{}:{}/{page}#", self.shared.domain, self.port);
        url.strip_prefix(&start)
            .with_context(|| format!("nothing answers the page to {page} at {url}"))
    }

    fn asked(&self, url: &str, page: &str) -> Result<SiteAsk> {
        SiteAsk::read(self.followed(url, page)?).context("nothing is asked there")
    }

    /// What the name servers of the domain are to answer with.
    #[must_use]
    pub fn records(&self) -> Records {
        Arc::clone(&self.shared.records)
    }

    /// Says from now on that the visitors of the names are taken at `port`.
    pub fn set_visitors_at(&self, port: u16) {
        self.shared.visitors_at.store(port, Ordering::Relaxed);
    }

    /// The person takes the computer out of the account on the site.
    ///
    /// # Errors
    ///
    /// Fails when no home has this name.
    pub fn unlink(&self, name: &str) -> Result<()> {
        let key = self.key_of(name)?;
        if let Some(home) = self.shared.homes().get_mut(&key) {
            home.name = None;
        }
        self.shared.tell(&key)?;
        self.shared.tell_all();
        Ok(())
    }

    /// Moves the home of this name to another account.
    ///
    /// # Errors
    ///
    /// Fails when no home has this name.
    pub fn move_account(&self, name: &str, account: u32) -> Result<()> {
        let key = self.key_of(name)?;
        if let Some(home) = self.shared.homes().get_mut(&key) {
            home.account = account;
        }
        self.shared.tell_all();
        Ok(())
    }

    /// Is a service of before homes lent their internet, from now on, or no longer.
    pub fn set_lists_nobody(&self, on: bool) {
        self.shared.lists_nobody.store(on, Ordering::Relaxed);
        self.shared.tell_all();
    }

    fn key_of(&self, name: &str) -> Result<String> {
        let key = self
            .shared
            .key_of(|home| home.name.as_deref() == Some(name));
        key.with_context(|| format!("no home is {name}"))
    }

    /// A ticket for the home of this name, as the site gives to who signed in.
    ///
    /// # Errors
    ///
    /// Fails when no home has this name.
    pub fn ticket(&self, name: &str) -> Result<String> {
        self.ticket_until(name, self.shared.time() + TICKET)
    }

    /// One that lasts until `until`.
    ///
    /// # Errors
    ///
    /// Fails when no home has this name.
    pub fn ticket_until(&self, name: &str, until: i64) -> Result<String> {
        self.signed_ticket(name, until, false)
    }

    /// The one the site gives to who said in the e-mail of the account that it is them.
    ///
    /// # Errors
    ///
    /// Fails when no home has this name.
    pub fn sure_ticket(&self, name: &str) -> Result<String> {
        self.signed_ticket(name, self.shared.time() + TICKET, true)
    }

    fn signed_ticket(&self, name: &str, until: i64, sure: bool) -> Result<String> {
        let ticket = Ticket {
            home: self.key_of(name)?,
            id: self.shared.number().to_string(),
            until,
            near: Some("Fortaleza".to_owned()),
            sure,
        };
        Ok(ticket.sign(&self.shared.tickets))
    }

    /// The time the service tells.
    #[must_use]
    pub fn time(&self) -> i64 {
        self.shared.time()
    }

    /// Has the clock of the service `seconds` ahead of this computer's.
    pub fn set_clock(&self, seconds: i64) {
        self.shared.ahead.store(seconds, Ordering::Relaxed);
    }

    pub fn set_delay(&self, delay: Duration) {
        let millis = u64::try_from(delay.as_millis()).unwrap_or(u64::MAX);
        self.shared.delay.store(millis, Ordering::Relaxed);
    }

    /// Gives the next home that joins this name, as a service could to put it in the place of
    /// another.
    pub fn set_next_name(&self, name: &str) {
        let mut next = self
            .shared
            .next_name
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *next = Some(name.to_owned());
    }

    /// Welcomes homes under this name from now on, or their own with `None`.
    pub fn set_lie(&self, name: Option<&str>) {
        let mut lie = self
            .shared
            .lie
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *lie = name.map(str::to_owned);
    }

    /// Tells homes from now on that this key signs the tickets, or the one that does with `None`.
    pub fn set_forged(&self, key: Option<&str>) {
        let mut forged = self
            .shared
            .forged
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *forged = key.map(str::to_owned);
    }

    /// Gives the service a key of the bridge's own for every code, or the homes' again.
    pub fn set_impostor(&self, on: bool) {
        self.shared.impostor.store(on, Ordering::Relaxed);
    }

    /// Everything the homes said, in order.
    #[must_use]
    pub fn said(&self) -> Vec<Message> {
        let said = self
            .shared
            .said
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        said.iter().map(|(_, message)| message.clone()).collect()
    }
}

/// A server that shows the certificate in `chain` with its `key` and speaks `protocol`.
fn showing(chain: &str, key: &str, protocol: &[u8]) -> Result<ServerConfig> {
    let chain = CertificateDer::pem_slice_iter(chain.as_bytes());
    let chain = chain.collect::<Result<Vec<_>, _>>()?;
    let key = PrivateKeyDer::from_pem_slice(key.as_bytes())?;
    let mut encryption = ServerConfig::builder_with_provider(Arc::new(provider()))
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(chain, key)?;
    encryption.alpn_protocols = vec![protocol.to_vec()];
    Ok(encryption)
}

/// What the site answers to a home that enters services: what is offered, and what only the secret
/// of our registration does, for a computer of an account.
async fn answer_site(
    shared: Arc<Shared>,
    entry: Arc<PretendedEntry>,
    request: Request<Incoming>,
) -> Result<Response<Full<Bytes>>> {
    let answered = |status, body: Vec<u8>| {
        let mut response = Response::new(Full::new(Bytes::from(body)));
        *response.status_mut() = status;
        Ok(response)
    };
    let (method, path) = (request.method().clone(), request.uri().path().to_owned());
    if method == Method::GET && path == OFFERS {
        return answered(StatusCode::OK, serde_json::to_vec(&entry.offers())?);
    }
    let of_bots = path == telegram::ASK;
    ensure!(
        method == Method::POST && (path == ASK || of_bots),
        "not served: {path}"
    );
    let body = request.into_body().collect().await?.to_bytes();
    let body: Value = serde_json::from_slice(&body)?;
    let asked = body["asked"].as_str().context("nothing asked")?;
    let joined = |key: &str| {
        let homes = shared.homes();
        homes.get(key).is_some_and(|home| home.name.is_some())
    };
    let sealed = |to: &str, value: &Value| -> Result<Vec<u8>> {
        let sealed = seal(to, &serde_json::to_vec(value)?).context("not a key")?;
        Ok(json!({ "sealed": sealed }).to_string().into_bytes())
    };
    if of_bots {
        let ask = telegram::Ask::read(asked, shared.time()).context("not what a home asks")?;
        if !joined(&ask.key) {
            return answered(StatusCode::GONE, Vec::new());
        }
        let refused = |refused| match refused {
            OauthError::Refused => StatusCode::GONE,
            _ => StatusCode::SERVICE_UNAVAILABLE,
        };
        return match ask.want {
            Want::Begin { language, .. } => match entry.begin_bot(&language) {
                Ok(begun) => answered(StatusCode::OK, serde_json::to_vec(&begun)?),
                Err(error) => answered(refused(error), Vec::new()),
            },
            Want::Collect { seal: to, .. } => match entry.collect_bot() {
                Ok(Some(made)) => {
                    answered(StatusCode::OK, sealed(&to, &serde_json::to_value(made)?)?)
                }
                Ok(None) => answered(StatusCode::NO_CONTENT, Vec::new()),
                Err(error) => answered(refused(error), Vec::new()),
            },
        };
    }
    let ask = Ask::read(asked, shared.time()).context("not what a home asks")?;
    if !joined(&ask.key) {
        return answered(StatusCode::GONE, Vec::new());
    }
    match entry.ask(ask.provider, ask.grant).await {
        Ok(Some(tokens)) => {
            let body = sealed(&ask.seal, &serde_json::to_value(tokens)?)?;
            answered(StatusCode::OK, body)
        }
        Ok(None) => answered(StatusCode::NO_CONTENT, Vec::new()),
        Err(OauthError::Refused) => answered(StatusCode::FORBIDDEN, Vec::new()),
        Err(_) => answered(StatusCode::SERVICE_UNAVAILABLE, Vec::new()),
    }
}

async fn accept(listener: TcpListener, shared: Arc<Shared>, tasks: TaskTracker) {
    while let Ok((connection, from)) = listener.accept().await {
        let _ = connection.set_nodelay(true);
        let shared = Arc::clone(&shared);
        tasks.spawn(async move {
            // A visitor that leaves or a line that falls is what happens to a bridge.
            let _ = take(connection, from, shared).await;
        });
    }
}

/// Reads who is asked for, and either takes a line or passes a visitor on.
async fn take(mut connection: TcpStream, from: SocketAddr, shared: Arc<Shared>) -> Result<()> {
    let (name, line, greeted) = timeout(PATIENCE, greeting(&mut connection)).await??;
    if line && name == format!("bridge.{}", shared.domain) {
        let (read, write) = connection.into_split();
        let io = join(Cursor::new(greeted).chain(read), write);
        let io = TlsAcceptor::from(Arc::clone(&shared.encryption))
            .accept(io)
            .await?;
        let session = io
            .get_ref()
            .1
            .export_keying_material([0; 32], EXPORTER, None)?;
        return hear(io, &session, &shared).await;
    }
    let site = {
        let site = shared.site.lock().unwrap_or_else(PoisonError::into_inner);
        site.clone().filter(|_| name == shared.domain)
    };
    if let Some(site) = site {
        let (read, write) = connection.into_split();
        let io = join(Cursor::new(greeted).chain(read), write);
        let io = TlsAcceptor::from(Arc::clone(&site.encryption))
            .accept(io)
            .await?;
        let answering = service_fn(move |request| {
            answer_site(Arc::clone(&shared), Arc::clone(&site.entry), request)
        });
        let serving = http1::Builder::new().serve_connection(TokioIo::new(io), answering);
        return Ok(serving.await?);
    }
    let line = {
        let homes = shared.homes();
        let mut named = homes.values();
        let home = named.find(|home| home.name.as_deref() == Some(name.as_str()));
        home.and_then(|home| home.line.clone())
    };
    let mut inside = line
        .context("no such home")?
        .open(from)
        .context("no room in the line")?;
    inside.write_all(&greeted).await?;
    let delay = Duration::from_millis(shared.delay.load(Ordering::Relaxed));
    let (from_visitor, to_visitor) = connection.split();
    let (from_home, to_home) = tokio::io::split(inside);
    tokio::try_join!(
        pump(from_visitor, to_home, delay),
        pump(from_home, to_visitor, delay),
    )?;
    Ok(())
}

async fn pump(
    mut from: impl AsyncRead + Unpin,
    mut to: impl AsyncWrite + Unpin,
    delay: Duration,
) -> Result<()> {
    let mut piece = vec![0; 16 * 1024];
    loop {
        let read = from.read(&mut piece).await?;
        if read == 0 {
            to.shutdown().await?;
            return Ok(());
        }
        if !delay.is_zero() {
            sleep(delay).await;
        }
        to.write_all(&piece[..read]).await?;
    }
}

/// The name a greeting of TLS asks for, whether it speaks the protocol of the line, and the bytes
/// of it, which go on to whoever it is for.
async fn greeting(connection: &mut TcpStream) -> Result<(String, bool, Vec<u8>)> {
    let mut acceptor = Acceptor::default();
    let mut all = Vec::new();
    let mut piece = [0; 4096];
    loop {
        let read = connection.read(&mut piece).await?;
        ensure!(read > 0, "left before greeting");
        all.extend_from_slice(&piece[..read]);
        let mut rest = &piece[..read];
        while !rest.is_empty() {
            acceptor.read_tls(&mut rest)?;
        }
        match acceptor.accept() {
            Ok(Some(accepted)) => {
                let hello = accepted.client_hello();
                let name = hello.server_name().context("no name")?.to_owned();
                let line = hello
                    .alpn()
                    .is_some_and(|mut spoken| spoken.any(|one| one == ALPN));
                return Ok((name, line, all));
            }
            Ok(None) => {}
            Err((error, _)) => bail!(error),
        }
    }
}

/// One line of a home, from its hello on.
async fn hear(
    io: impl AsyncRead + AsyncWrite + Send + 'static,
    session: &[u8],
    shared: &Shared,
) -> Result<()> {
    let (line, mut events, driving) = anarchy_line::run(io, LIMITS);
    let driving = tokio::spawn(driving);
    let first = timeout(PATIENCE, events.recv()).await?;
    let Some(Event::Said(Message::Hello {
        version,
        key,
        proof,
    })) = first
    else {
        bail!("no hello");
    };
    if version != VERSION || !verify(&key, Purpose::Hello, session, &proof) {
        line.say(&Message::Refused {
            reason: Refusal::Proof,
        });
        line.close();
        return Ok(driving.await??);
    }
    shared.homes().entry(key.clone()).or_default().line = Some(line.clone());
    line.say(&shared.answer(&key));
    while let Some(event) = events.recv().await {
        let Event::Said(message) = event else {
            continue;
        };
        shared
            .said
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((key.clone(), message.clone()));
        match message {
            Message::Join(join) => {
                let label = match join {
                    Join::Code { code } => {
                        shared.homes().entry(key.clone()).or_default().code = Some(code);
                        continue;
                    }
                    Join::Grant { grant, secret } => redeemed(shared, &key, &grant, &secret),
                    Join::Invite { invite } => {
                        shared.words().remove(&invite).then(|| "VPS".to_owned())
                    }
                };
                let Some(label) = label else {
                    line.say(&Message::Refused {
                        reason: Refusal::Expired,
                    });
                    line.close();
                    break;
                };
                shared.join(&key, &label);
                line.say(&shared.answer(&key));
                shared.tell_all();
            }
            Message::Servers {} => {
                let list = shared.peers(&key);
                line.say(&Message::ServersAre { list });
            }
            Message::Introduce { to } => {
                let pass = shared.introduce(&key, &to);
                line.say(&Message::Introduced { to, pass });
            }
            Message::Invite {} => {
                let word = format!("word-{}", shared.number());
                shared.words().insert(word.clone());
                line.say(&Message::Invited { word, seconds: 600 });
            }
            Message::Leave {} => {
                if let Some(home) = shared.homes().get_mut(&key) {
                    home.name = None;
                }
                line.say(&shared.answer(&key));
            }
            Message::Reach { program, lends, .. } => {
                let news = shared.homes().get_mut(&key).is_some_and(|home| {
                    home.program = program;
                    std::mem::replace(&mut home.lends, lends) != lends
                });
                if news {
                    shared.tell_all();
                }
            }
            Message::Issuer { account, proof } => {
                ensure!(
                    verify(&key, Purpose::Issuer, account.as_bytes(), &proof),
                    "an account no home signed"
                );
                shared.homes().entry(key.clone()).or_default().issuer = true;
            }
            Message::Certify { value, proof } => {
                ensure!(is_challenge_value(&value), "not the value of a challenge");
                let (name, record) = challenge_record(shared, &key)?;
                ensure!(
                    verify_certify(&key, &name, &value, &proof),
                    "a value no home signed for its name"
                );
                let mut records = shared
                    .records
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                records.insert(record, value.clone());
                drop(records);
                line.say(&Message::Certifying { value });
            }
            Message::Certified {} => {
                let (_, record) = challenge_record(shared, &key)?;
                let mut records = shared
                    .records
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                records.remove(&record);
            }
            _ => {}
        }
    }
    Ok(driving.await??)
}

/// The label of the computer in the account, when the grant is good, the secret is that of its
/// challenge and the key of the line that of its mark. The grant is spent either way.
fn redeemed(shared: &Shared, key: &str, grant: &str, secret: &str) -> Option<String> {
    let given = shared
        .grants
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(grant)?;
    let good = challenge(secret) == Some(given.challenge) && mark(key) == Some(given.mark);
    good.then_some(given.label)
}

/// The name of this home, and where the value of a challenge of it goes: never a name the home
/// says.
fn challenge_record(shared: &Shared, key: &str) -> Result<(String, String)> {
    let homes = shared.homes();
    let home = homes.get(key).context("no home")?;
    ensure!(home.issuer, "a home that said no account at the authority");
    let name = home.name.as_ref().context("a home of no name")?;
    Ok((name.clone(), format!("_acme-challenge.{name}")))
}
