//! A bridge and the service of the accounts, imitated on this computer: it speaks the protocol of
//! `docs/line.md`, and a test says what the person would say on the site.

use std::{
    collections::HashMap,
    io::Cursor,
    net::{Ipv4Addr, SocketAddr},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anarchy_line::{
    ALPN, EXPORTER, Event, Identity, Join, Limits, Line, Message, PORTS, Purpose, Refusal, Ticket,
    VERSION, mark, verify,
};
use anarchy_tools::provider;
use anyhow::{Context, Result, bail, ensure};
use rustls::{
    ServerConfig,
    pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject},
    server::Acceptor,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, join},
    net::{TcpListener, TcpStream},
    time::{sleep, timeout},
};
use tokio_rustls::TlsAcceptor;
use tokio_util::{sync::CancellationToken, task::TaskTracker};

const PATIENCE: Duration = Duration::from_secs(20);
/// How long a ticket of the imitated service lives.
const TICKET: i64 = 60;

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
}

struct Shared {
    domain: String,
    encryption: Arc<ServerConfig>,
    tickets: Identity,
    /// By their public key.
    homes: Mutex<HashMap<String, Home>>,
    /// What the homes said, in order, with the key of who said it.
    said: Mutex<Vec<(String, Message)>>,
    names: AtomicU32,
    /// How far the clock the service tells is ahead, in seconds.
    ahead: AtomicI64,
    /// Added to every piece passed for a visitor, in milliseconds.
    delay: AtomicU64,
    /// Given to the next homes that are welcomed, in the place of their own name.
    lie: Mutex<Option<String>>,
    /// The service is given a key of the bridge for every code, as if it were the home's.
    impostor: AtomicBool,
}

impl Shared {
    fn homes(&self) -> MutexGuard<'_, HashMap<String, Home>> {
        self.homes.lock().unwrap_or_else(PoisonError::into_inner)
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
        Message::Welcome {
            name: lie.clone().unwrap_or(name),
            label: home.label.clone(),
            port: PORTS[0],
            ticket_key: self.tickets.public(),
            time: self.time(),
            account: None,
        }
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
        let chain = CertificateDer::pem_slice_iter(chain.as_bytes());
        let chain = chain.collect::<Result<Vec<_>, _>>()?;
        let key = PrivateKeyDer::from_pem_slice(key.as_bytes())?;
        let mut encryption = ServerConfig::builder_with_provider(Arc::new(provider()))
            .with_safe_default_protocol_versions()?
            .with_no_client_auth()
            .with_single_cert(chain, key)?;
        encryption.alpn_protocols = vec![ALPN.to_vec()];
        let shared = Arc::new(Shared {
            domain: domain.to_owned(),
            encryption: Arc::new(encryption),
            tickets: Identity::make()?.0,
            homes: Mutex::default(),
            said: Mutex::default(),
            names: AtomicU32::new(0),
            ahead: AtomicI64::new(0),
            delay: AtomicU64::new(0),
            lie: Mutex::default(),
            impostor: AtomicBool::new(false),
        });
        let mut bridge = Self {
            port: 0,
            shared,
            up: None,
        };
        bridge.up().await?;
        Ok(bridge)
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

    /// Falls, cutting everything.
    pub async fn down(&mut self) {
        let Some((stop, tasks)) = self.up.take() else {
            return;
        };
        stop.cancel();
        for home in self.shared.homes().values_mut() {
            if let Some(line) = home.line.take() {
                line.cut();
            }
        }
        tasks.close();
        tasks.wait().await;
    }

    /// The person opened the link the home made, compared the code on the site and confirmed: the
    /// name the home now has. The service takes only the key of the mark in the link.
    ///
    /// # Errors
    ///
    /// Fails when the link has no mark, when no home comes to show its code, or when the key the
    /// bridge gives for the code is not the one of the mark.
    pub async fn confirm(&self, link: &str, label: &str) -> Result<String> {
        let written = link.rsplit_once('#').map_or(link, |(_, written)| written);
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
        let number = self.shared.names.fetch_add(1, Ordering::Relaxed) + 1;
        let name = format!("home{number}.{}", self.shared.domain);
        if let Some(home) = self.shared.homes().get_mut(&key) {
            home.name = Some(name.clone());
            label.clone_into(&mut home.label);
            home.code = None;
        }
        self.shared.tell(&key)?;
        Ok(name)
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
        self.shared.tell(&key)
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
        let number = self.shared.names.fetch_add(1, Ordering::Relaxed);
        let ticket = Ticket {
            home: self.key_of(name)?,
            id: number.to_string(),
            until,
            near: Some("Fortaleza".to_owned()),
            sure: false,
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

    /// Welcomes homes under this name from now on, or their own with `None`.
    pub fn set_lie(&self, name: Option<&str>) {
        let mut lie = self
            .shared
            .lie
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *lie = name.map(str::to_owned);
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
            Message::Join(Join::Code { code }) => {
                shared.homes().entry(key.clone()).or_default().code = Some(code);
            }
            Message::Leave {} => {
                if let Some(home) = shared.homes().get_mut(&key) {
                    home.name = None;
                }
                line.say(&shared.answer(&key));
            }
            Message::Issuer { account, proof } => {
                ensure!(
                    verify(&key, Purpose::Issuer, account.as_bytes(), &proof),
                    "an account no home signed"
                );
            }
            _ => {}
        }
    }
    Ok(driving.await??)
}
