//! What the line to a bridge costs: the round trip of a small message through it, how fast a lot
//! goes, and the memory of a line and of a connection that stand idle.

use std::{
    net::{Ipv4Addr, SocketAddr},
    sync::Arc,
    time::{Duration, Instant},
};

use anarchy_line::{Event, Limits, Line, Stream};
use anarchy_tools::provider;
use anyhow::{Context, Result, ensure};
use rcgen::{CertificateParams, KeyPair};
use rustls::{
    ClientConfig, RootCertStore, ServerConfig,
    pki_types::{PrivateKeyDer, ServerName},
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::mpsc,
    task::JoinHandle,
    time::sleep,
};
use tokio_rustls::{TlsAcceptor, TlsConnector, client, server};

use super::{
    copies::{processor, status},
    report, report_percentiles, within,
};

const NAME: &str = "bridge.test";
/// A piece of an answer, more or less.
const MESSAGE: usize = 256;
const TRIPS: usize = 3_000;
const BULK: usize = 256 * 1024 * 1024;
/// Connections a large transfer is split in, as a browser does.
const AT_ONCE: usize = 4;
const LINES: usize = 200;
const CONNECTIONS: usize = 4_000;
const IDLE: Duration = Duration::from_secs(10);

/// As the server sets them.
fn limits(ping_every: Option<Duration>) -> Limits {
    Limits {
        streams: CONNECTIONS,
        window: 256 * 1024,
        ping_every,
        silence: Duration::from_secs(100),
    }
}

/// One side of a line.
struct End {
    line: Line,
    events: mpsc::Receiver<Event>,
}

impl End {
    fn over(
        io: impl AsyncRead + AsyncWrite + Send + 'static,
        ping_every: Option<Duration>,
    ) -> Self {
        let (line, events, driving) = anarchy_line::run(io, limits(ping_every));
        tokio::spawn(driving);
        Self { line, events }
    }
}

struct Encryption {
    home: TlsConnector,
    bridge: TlsAcceptor,
}

impl Encryption {
    fn new() -> Result<Self> {
        let key = KeyPair::generate()?;
        let certificate = CertificateParams::new([NAME.to_owned()])?.self_signed(&key)?;
        let private = PrivateKeyDer::try_from(key.serialize_der()).map_err(anyhow::Error::msg)?;
        let bridge = ServerConfig::builder_with_provider(Arc::new(provider()))
            .with_safe_default_protocol_versions()?
            .with_no_client_auth()
            .with_single_cert(vec![certificate.der().clone()], private)?;
        let mut roots = RootCertStore::empty();
        roots.add(certificate.der().clone())?;
        let home = ClientConfig::builder_with_provider(Arc::new(provider()))
            .with_safe_default_protocol_versions()?
            .with_root_certificates(roots)
            .with_no_client_auth();
        Ok(Self {
            home: TlsConnector::from(Arc::new(home)),
            bridge: TlsAcceptor::from(Arc::new(bridge)),
        })
    }

    /// The two ends of a connection over TCP and TLS of this computer, as a home and a bridge are.
    async fn connected(
        &self,
    ) -> Result<(client::TlsStream<TcpStream>, server::TlsStream<TcpStream>)> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let address = listener.local_addr()?;
        let (dialed, (taken, _)) =
            tokio::try_join!(TcpStream::connect(address), listener.accept())?;
        dialed.set_nodelay(true)?;
        taken.set_nodelay(true)?;
        Ok(tokio::try_join!(
            self.home.connect(ServerName::try_from(NAME)?, dialed),
            self.bridge.accept(taken)
        )?)
    }

    /// The home and the bridge of one line.
    async fn line(&self) -> Result<(End, End)> {
        let (home, bridge) = self.connected().await?;
        let home = End::over(home, Some(Duration::from_secs(45)));
        Ok((home, End::over(bridge, None)))
    }
}

/// A connection of a visitor: the end of the bridge, and the end of the home.
async fn opened(home: &mut End, bridge: &End) -> Result<(Stream, Stream)> {
    let visitor = SocketAddr::from(([203, 0, 113, 5], 443));
    let visiting = bridge.line.open(visitor).context("no room in the line")?;
    loop {
        if let Event::Opened(served, _) = home.events.recv().await.context("the line is gone")? {
            return Ok((visiting, served));
        }
    }
}

/// Sends back each message, until there are no more.
fn echo(mut io: impl AsyncRead + AsyncWrite + Unpin + Send + 'static) -> JoinHandle<Result<()>> {
    tokio::spawn(async move {
        let mut message = [0; MESSAGE];
        while io.read_exact(&mut message).await.is_ok() {
            io.write_all(&message).await?;
            io.flush().await?;
        }
        Ok(())
    })
}

/// How long each message takes to go and come back, sorted.
async fn trips(io: &mut (impl AsyncRead + AsyncWrite + Unpin)) -> Result<Vec<Duration>> {
    let mut message = [7; MESSAGE];
    let mut times = Vec::with_capacity(TRIPS);
    for _ in 0..TRIPS {
        let started = Instant::now();
        io.write_all(&message).await?;
        io.flush().await?;
        io.read_exact(&mut message).await?;
        times.push(started.elapsed());
    }
    times.sort_unstable();
    Ok(times)
}

/// Sends `bytes` from one end to the other, and gives both back, so that neither leaves first.
fn sent<From, To>(
    mut from: From,
    mut to: To,
    bytes: usize,
) -> (JoinHandle<Result<From>>, JoinHandle<Result<To>>)
where
    From: AsyncWrite + Unpin + Send + 'static,
    To: AsyncRead + Unpin + Send + 'static,
{
    let writing = tokio::spawn(async move {
        let piece = vec![1; 64 * 1024];
        let mut left = bytes;
        while left > 0 {
            let now = left.min(piece.len());
            from.write_all(&piece[..now]).await?;
            left -= now;
        }
        from.shutdown().await?;
        Ok(from)
    });
    let reading = tokio::spawn(async move {
        let mut piece = vec![0; 64 * 1024];
        let mut came = 0;
        loop {
            match to.read(&mut piece).await? {
                0 => break,
                read => came += read,
            }
        }
        ensure!(came == bytes, "{came} of {bytes} bytes came");
        Ok(to)
    });
    (writing, reading)
}

/// How fast `BULK` goes through the pairs, together.
async fn speed<From, To>(name: &str, pairs: Vec<(From, To)>) -> Result<()>
where
    From: AsyncWrite + Unpin + Send + 'static,
    To: AsyncRead + Unpin + Send + 'static,
{
    let each = BULK / pairs.len();
    let total = each * pairs.len();
    let started = Instant::now();
    let going: Vec<_> = pairs
        .into_iter()
        .map(|(from, to)| sent(from, to, each))
        .collect();
    for (writing, reading) in going {
        let kept = (writing.await??, reading.await??);
        drop(kept);
    }
    let megabytes = total as f64 / (1024.0 * 1024.0);
    println!(
        "{name:<44} {:>10.0} MB/s",
        megabytes / started.elapsed().as_secs_f64()
    );
    Ok(())
}

async fn delays(encryption: &Encryption, limit: Option<Duration>) -> Result<()> {
    let (mut direct, served) = encryption.connected().await?;
    echo(served);
    let direct = trips(&mut direct).await?;
    let without = report_percentiles("bridge: round trip without the line", &direct, &[50, 95])?;

    let (mut home, bridge) = encryption.line().await?;
    let (mut visiting, served) = opened(&mut home, &bridge).await?;
    echo(served);
    let through = trips(&mut visiting).await?;
    let with = report_percentiles("bridge: round trip through the line", &through, &[50, 95])?;

    // The same while a large file of another visitor goes through the line.
    let (file, taken) = opened(&mut home, &bridge).await?;
    let (writing, reading) = sent(taken, file, usize::MAX);
    let busy = trips(&mut visiting).await?;
    writing.abort();
    reading.abort();
    report_percentiles("bridge: round trip while a file goes", &busy, &[50, 95])?;
    within(with.saturating_sub(without), limit)
}

async fn speeds(encryption: &Encryption) -> Result<()> {
    let (from, to) = encryption.connected().await?;
    speed("bridge: a transfer without the line", vec![(from, to)]).await?;
    for connections in [1, AT_ONCE] {
        let (mut home, bridge) = encryption.line().await?;
        let mut pairs = Vec::new();
        for _ in 0..connections {
            let (visiting, served) = opened(&mut home, &bridge).await?;
            pairs.push((served, visiting));
        }
        let name = format!("bridge: through the line, {connections} at once");
        speed(&name, pairs).await?;
    }
    Ok(())
}

/// Says what each of `count` added to the memory since `before`, in KB. Both ends are here, so it
/// is half of that at each side.
fn added(name: &str, before: Option<u64>, count: usize) {
    if let (Some(before), Some(after)) = (before, status("VmRSS:")) {
        let each = after.saturating_sub(before) as f64 / (2 * count) as f64;
        println!("{name:<44} {each:>10.1} KB");
    }
}

async fn idle(encryption: &Encryption) -> Result<()> {
    let before = status("VmRSS:");
    let mut lines = Vec::new();
    for _ in 0..LINES {
        lines.push(encryption.line().await?);
    }
    sleep(Duration::from_secs(1)).await;
    added(
        "bridge: memory of an idle line, at each side",
        before,
        LINES,
    );
    let spent = processor();
    sleep(IDLE).await;
    if let (Some(spent), Some(now)) = (spent, processor()) {
        let name = format!("bridge: processor, {LINES} lines idle for 10 s");
        report(&name, now.saturating_sub(spent));
    }
    drop(lines);

    let (mut home, bridge) = encryption.line().await?;
    let before = status("VmRSS:");
    let mut kept = Vec::new();
    for _ in 0..CONNECTIONS {
        kept.push(opened(&mut home, &bridge).await?);
    }
    let name = "bridge: memory of an idle connection, each side";
    added(name, before, CONNECTIONS);
    Ok(())
}

pub(crate) async fn run(limit: Option<Duration>) -> Result<()> {
    let encryption = Encryption::new()?;
    // Memory first: what the other measures leave free would hide what these take.
    idle(&encryption).await?;
    delays(&encryption, limit).await?;
    speeds(&encryption).await
}
