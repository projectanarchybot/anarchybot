//! HTTPS by the program itself: with files of the person, what a stranger costs, and with an
//! authority of the ACME protocol on this computer (Pebble, named by `PEBBLE`).

use std::{
    net::{SocketAddr, TcpListener as StdListener},
    process::Stdio,
    sync::{
        Arc, PoisonError,
        atomic::{AtomicU16, Ordering},
    },
};

use anarchy_server::{CertificateSource, Https, export};
use anarchy_tools::provider;
use engine_lab::bridge::Records;
use rcgen::{BasicConstraints, CertificateParams, IsCa, Issuer, KeyPair, date_time_ymd};
use tokio::{
    net::{TcpListener, UdpSocket},
    process::{Child, Command},
    time::{Instant, sleep},
};
use tokio_rustls::{
    TlsConnector,
    client::TlsStream,
    rustls::{
        ClientConfig, DigitallySignedStruct, RootCertStore, SignatureScheme,
        client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
        pki_types::{CertificateDer, ServerName, UnixTime, pem::PemObject},
    },
};

use super::{
    pages::{Made, path_of},
    *,
};

const NAME: &str = "team.example.com";

/// An authority of the tests, which signs what the server and Pebble show.
pub(super) struct Signer {
    pem: String,
    der: CertificateDer<'static>,
    issuer: Issuer<'static, KeyPair>,
}

impl Signer {
    fn new() -> Result<Self> {
        let mut params = CertificateParams::new(Vec::new())?;
        params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        let key = KeyPair::generate()?;
        let certificate = params.self_signed(&key)?;
        Ok(Self {
            pem: certificate.pem(),
            der: certificate.der().clone(),
            issuer: Issuer::new(params, key),
        })
    }

    /// A certificate for `name` from the start of one year to that of another, and its key.
    pub(super) fn leaf(&self, name: &str, (from, to): (i32, i32)) -> Result<Leaf> {
        let mut params = CertificateParams::new([name.to_owned()])?;
        params.not_before = date_time_ymd(from, 1, 1);
        params.not_after = date_time_ymd(to, 1, 1);
        let key = KeyPair::generate()?;
        let certificate = params.signed_by(&key, &self.issuer)?;
        Ok(Leaf {
            der: certificate.der().clone(),
            certificate: certificate.pem(),
            key: key.serialize_pem(),
        })
    }
}

pub(super) struct Leaf {
    pub(super) der: CertificateDer<'static>,
    pub(super) certificate: String,
    pub(super) key: String,
}

pub(super) fn free_port() -> Result<u16> {
    // Under what the system gives to the lines that leave, or one of them could take it before
    // it is listened on.
    static NEXT: AtomicU16 = AtomicU16::new(20_000);
    loop {
        let port = NEXT.fetch_add(1, Ordering::Relaxed);
        ensure!(port < 30_000, "no port is free");
        if StdListener::bind((Ipv4Addr::UNSPECIFIED, port)).is_ok() {
            return Ok(port);
        }
    }
}

/// HTTPS for [`NAME`] on free ports, tried again soon.
fn settings(certificate: CertificateSource) -> Result<Https> {
    settings_at(NAME, certificate)
}

fn settings_at(name: &str, certificate: CertificateSource) -> Result<Https> {
    // The files only let an address of this computer be named: `certificate` takes their place.
    let files = Path::new("own.pem");
    let mut https = Https::new(name, Some((files, files)))?;
    https.port = free_port()?;
    https.plain_port = free_port()?;
    https.certificate = certificate;
    https.retry = Duration::from_millis(300);
    Ok(https)
}

async fn serving(folders: Folders, https: &Https) -> Result<Running> {
    let mut config = folders.config(PING_EVERY);
    config.port = free_port()?;
    config.https = Some(https.clone());
    Running::configured(folders, config).await
}

/// A server with a certificate of the person, good until long after the test.
async fn with_own_files() -> Result<(Signer, Leaf, Https, Running)> {
    let signer = Signer::new()?;
    let folders = Folders::new()?;
    let leaf = signer.leaf(NAME, (2020, 2090))?;
    let https = settings(files(&folders, &leaf)?)?;
    let running = serving(folders, &https).await?;
    Ok((signer, leaf, https, running))
}

/// The files of a certificate of the person, in the folder of a test.
fn files(folders: &Folders, leaf: &Leaf) -> Result<CertificateSource> {
    let chain = folders.root.path().join("chain.pem");
    let key = folders.root.path().join("key.pem");
    fs::write(&chain, &leaf.certificate)?;
    fs::write(&key, &leaf.key)?;
    Ok(CertificateSource::Files { chain, key })
}

fn client(config: impl FnOnce() -> Result<ClientConfig>) -> Result<TlsConnector> {
    Ok(TlsConnector::from(Arc::new(config()?)))
}

pub(super) fn trusting(root: &CertificateDer<'static>) -> Result<TlsConnector> {
    client(|| {
        let mut roots = RootCertStore::empty();
        roots.add(root.clone())?;
        Ok(ClientConfig::builder_with_provider(Arc::new(provider()))
            .with_safe_default_protocol_versions()?
            .with_root_certificates(roots)
            .with_no_client_auth())
    })
}

/// Takes any certificate, to look at what is served whatever it is.
#[derive(Debug)]
struct Looking;

impl ServerCertVerifier for Looking {
    fn verify_server_cert(
        &self,
        _: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        provider()
            .signature_verification_algorithms
            .supported_schemes()
    }
}

fn looking() -> Result<TlsConnector> {
    client(|| {
        Ok(ClientConfig::builder_with_provider(Arc::new(provider()))
            .with_safe_default_protocol_versions()?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(Looking))
            .with_no_client_auth())
    })
}

pub(super) async fn greet(
    client: &TlsConnector,
    port: u16,
    name: &str,
) -> Result<TlsStream<TcpStream>> {
    let socket = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await?;
    let name = ServerName::try_from(name.to_owned())?;
    Ok(timeout(PATIENCE, client.connect(name, socket)).await??)
}

/// The certificate served for [`NAME`].
async fn served(port: u16) -> Result<CertificateDer<'static>> {
    let stream = greet(&looking()?, port, NAME).await?;
    let chain = stream.get_ref().1.peer_certificates();
    let first = chain.and_then(<[_]>::first).context("no certificate")?;
    Ok(first.clone().into_owned())
}

/// Waits until another certificate than `old` is served.
async fn replaced(port: u16, old: &CertificateDer<'_>) -> Result<CertificateDer<'static>> {
    let until = Instant::now() + 3 * PATIENCE;
    loop {
        if let Ok(now) = served(port).await
            && now != *old
        {
            return Ok(now);
        }
        ensure!(Instant::now() < until, "the certificate was not replaced");
        sleep(Duration::from_millis(100)).await;
    }
}

impl Running {
    /// What the health says of the certificate, waited for until it begins as `expected`.
    async fn certificate_says(&self, expected: &str) -> Result<String> {
        let until = Instant::now() + 3 * PATIENCE;
        loop {
            let answer = self.get("/health", &[]).await?;
            ensure!(answer.status == 204, "not well: {}", answer.status);
            let said = answer
                .head
                .lines()
                .find_map(|line| line.strip_prefix("x-certificate: "))
                .context("nothing of the certificate")?;
            if said.starts_with(expected) {
                return Ok(said.to_owned());
            }
            ensure!(Instant::now() < until, "still says {said}");
            sleep(Duration::from_millis(100)).await;
        }
    }
}

#[tokio::test]
async fn the_program_serves_https_and_each_port_its_own_address() -> Result<()> {
    let (signer, _, https, running) = with_own_files().await?;
    let secure = trusting(&signer.der)?;
    let name = format!("{NAME}:{}", https.port);
    let origin = format!("https://{name}");
    let over = async |method: &str, path: &str, headers: &[(&str, &str)], body: &str| {
        let stream = greet(&secure, https.port, NAME).await?;
        exchange_over(stream, &name, method, path, headers, body.as_bytes()).await
    };

    let json = ("Content-Type", "application/json");
    let code = json!({"code": running.server.code()}).to_string();
    let entered = over("POST", "/session", &[("Origin", &origin), json], &code).await?;
    assert_eq!(entered.status, 204);
    assert!(entered.head.contains("; secure"), "{}", entered.head);
    let kept = "strict-transport-security: max-age=31536000";
    assert!(entered.head.contains(kept), "{}", entered.head);
    let plain = running.get("/health", &[]).await?;
    assert!(!plain.head.contains("strict-transport-security"));
    running.certificate_says("ends in ").await?;

    // Each port answers to its own address alone, and takes only its own page.
    let local = running.host.clone();
    let here = format!("http://{local}");
    assert_eq!(over("GET", "/", &[("Host", &local)], "").await?.status, 403);
    assert_eq!(running.get("/", &[("Host", &name)]).await?.status, 403);
    let crossed = over("POST", "/session", &[("Origin", &here), json], &code).await?;
    assert_eq!(crossed.status, 403);

    // The live channel goes through.
    let cookie = entered.cookie()?;
    for (page, allowed) in [(here.as_str(), false), (origin.as_str(), true)] {
        let mut request = format!("ws://{name}/live").into_client_request()?;
        request.headers_mut().insert("cookie", cookie.parse()?);
        request.headers_mut().insert("origin", page.parse()?);
        let stream = greet(&secure, https.port, NAME).await?;
        let opened = tokio_tungstenite::client_async(request, stream).await;
        assert_eq!(opened.is_ok(), allowed, "{page}");
        if let Ok((mut socket, _)) = opened {
            let start = json!({"type": "start", "open": []}).to_string();
            socket.send(Message::Text(start.into())).await?;
            let welcome = timeout(PATIENCE, socket.next()).await?;
            let welcome = welcome.context("closed")??.into_text()?;
            assert!(welcome.contains(r#""type":"welcome""#), "{welcome}");
        }
    }

    // The plain port only sends there, to our name whatever was asked.
    let other = format!("127.0.0.1:{}", https.plain_port);
    let asked = [("Host", "other.example.com")];
    let moved = exchange(&other, "GET", "/a/page?x=1", &asked, b"").await?;
    assert_eq!(moved.status, 308);
    let location = format!("location: {origin}/a/page?x=1");
    assert!(moved.head.contains(&location), "{}", moved.head);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn the_link_of_a_page_is_of_the_domain_and_opens_nothing_else() -> Result<()> {
    let (signer, _, https, running) = with_own_files().await?;
    let screen = running.folders.root.path().join("web/share.html");
    fs::write(screen, PAGE)?;
    let mut made = Made::over(running).await?;
    let name = format!("{NAME}:{}", https.port);
    let secure = trusting(&signer.der)?;
    let asks = async |method: &str, path: &str, body: &str| {
        let stream = greet(&secure, https.port, NAME).await?;
        exchange_over(stream, &name, method, path, &[], body.as_bytes()).await
    };

    let path = path_of(&made.link(None).await?, &format!("https://{name}"))?;

    assert_eq!(asks("GET", &path, "").await?.status, 200);
    let body = json!({"password": null}).to_string();
    let shown = asks("POST", &path, &body).await?;
    assert_eq!(shown.status, 200);
    assert!(shown.body.contains("leite"), "{}", shown.body);
    assert!(!shown.head.contains("set-cookie"), "{}", shown.head);
    // Whoever has only the link reaches nothing else.
    for other in [
        "/session",
        "/live",
        "/terminal/1",
        "/browser/1",
        "/files/1",
        "/documents/1",
        "/export/1",
    ] {
        assert_eq!(asks("GET", other, "").await?.status, 401, "{other}");
    }
    assert_eq!(asks("POST", "/", "").await?.status, 405);
    made.running.server.shutdown().await;
    Ok(())
}

/// Reads until the other end closes, within `patience`.
async fn closed(mut stream: impl AsyncRead + Unpin, patience: Duration) -> Result<()> {
    let mut read = Vec::new();
    // Closed abruptly counts as closed.
    let _ = timeout(patience, stream.read_to_end(&mut read))
        .await
        .context("kept open")?;
    Ok(())
}

#[tokio::test]
async fn strangers_cost_little() -> Result<()> {
    let (signer, _, https, running) = with_own_files().await?;
    let secure = trusting(&signer.der)?;
    let tcp = async || TcpStream::connect((Ipv4Addr::LOCALHOST, https.port)).await;

    // A name that is not ours, or none, gets no greeting back, however many ask.
    let looking = looking()?;
    let strangers = (0..100).map(|_| greet(&looking, https.port, "other.example.com"));
    let strangers = futures_util::future::join_all(strangers).await;
    assert!(strangers.iter().all(Result::is_err));
    assert!(greet(&looking, https.port, "127.0.0.1").await.is_err());

    // A greeting that stops and headers that never end are given up on.
    let stalled = tcp().await?;
    let mut slow = greet(&secure, https.port, NAME).await?;
    slow.write_all(b"GET /health HTTP/1.1\r\nHost:").await?;
    let (stalled, slow) = tokio::join!(
        closed(stalled, Duration::from_secs(14)),
        closed(slow, Duration::from_secs(19)),
    );
    stalled.context("a greeting")?;
    slow.context("headers")?;

    // Only so many of one address may be greeting at once.
    let mut waiting = Vec::new();
    for _ in 0..40 {
        waiting.push(tcp().await?);
    }
    let last = waiting.pop().context("none")?;
    closed(last, Duration::from_secs(3)).await?;
    drop(waiting);
    sleep(Duration::from_millis(500)).await;
    greet(&secure, https.port, NAME).await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn files_that_change_are_read_again() -> Result<()> {
    let (signer, first, https, running) = with_own_files().await?;
    assert_eq!(served(https.port).await?, first.der);

    let second = signer.leaf(NAME, (2021, 2091))?;
    files(&running.folders, &second)?;

    assert_eq!(replaced(https.port, &first.der).await?, second.der);
    running.server.shutdown().await;
    Ok(())
}

/// Starts the name server Pebble asks, where every name is this computer and `records` are its
/// texts. Its address answers over both transports, as a name server has to: Pebble asks over TCP.
async fn name_server(records: Records) -> Result<SocketAddr> {
    // A port free for one of them may be kept by Windows for the other, which keeps them by the
    // hundred: the ports are given one after the other, so the tries have to go past such a range.
    for _ in 0..500 {
        let asked = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let address = asked.local_addr()?;
        if let Ok(datagrams) = UdpSocket::bind(address).await {
            tokio::spawn(names_over_tcp(asked, Arc::clone(&records)));
            tokio::spawn(names_over_udp(datagrams, records));
            return Ok(address);
        }
    }
    bail!("no port is free for both")
}

async fn names_over_tcp(listener: TcpListener, records: Records) {
    while let Ok((mut stream, _)) = listener.accept().await {
        let records = Arc::clone(&records);
        tokio::spawn(async move {
            // Each message goes after its length.
            while let Ok(length) = stream.read_u16().await {
                let mut query = vec![0; usize::from(length)];
                if stream.read_exact(&mut query).await.is_err() {
                    break;
                }
                let Some(answer) = answered(&query, &records) else {
                    break;
                };
                let Ok(length) = u16::try_from(answer.len()) else {
                    break;
                };
                let framed = [&length.to_be_bytes()[..], &answer].concat();
                if stream.write_all(&framed).await.is_err() {
                    break;
                }
            }
        });
    }
}

async fn names_over_udp(socket: UdpSocket, records: Records) {
    let mut query = [0; 512];
    while let Ok((length, from)) = socket.recv_from(&mut query).await {
        if let Some(answer) = answered(&query[..length], &records) {
            // Whoever asked and left loses nothing.
            let _ = socket.send_to(&answer, from).await;
        }
    }
}

/// The answer to a query: this computer for an address of IPv4, the text of a name that has one,
/// and nothing for anything else.
fn answered(query: &[u8], records: &Records) -> Option<Vec<u8>> {
    let mut end = 12;
    let mut name = String::new();
    while *query.get(end)? != 0 {
        let label = query.get(end + 1..=end + usize::from(query[end]))?;
        if !name.is_empty() {
            name.push('.');
        }
        name.push_str(&std::str::from_utf8(label).ok()?.to_ascii_lowercase());
        end += label.len() + 1;
    }
    // The end of the name, the type and the class.
    let question = query.get(12..end + 5)?;
    let kind = &question[question.len() - 4..question.len() - 2];
    let data = if kind == [0, 1] {
        Some(vec![127, 0, 0, 1])
    } else if kind == [0, 16] {
        let records = records.lock().unwrap_or_else(PoisonError::into_inner);
        records.get(&name).and_then(|value| {
            let mut text = vec![u8::try_from(value.len()).ok()?];
            text.extend_from_slice(value.as_bytes());
            Some(text)
        })
    } else {
        None
    };
    let mut answer = query.get(..2)?.to_vec();
    answer.extend([0x81, 0x80, 0, 1, 0, u8::from(data.is_some()), 0, 0, 0, 0]);
    answer.extend_from_slice(question);
    if let Some(data) = data {
        // The name of the question, the type asked, of the internet, not to be kept.
        answer.extend([0xc0, 0x0c, kind[0], kind[1], 0, 1, 0, 0, 0, 0]);
        answer.extend(u16::try_from(data.len()).ok()?.to_be_bytes());
        answer.extend(data);
    }
    Some(answer)
}

/// What Pebble needs, ready before and after it runs.
pub(super) struct Authority {
    pub(super) signer: Signer,
    folder: TempDir,
    api: u16,
    management: u16,
    /// The kinds of certificates it gives, by name. With none, all are alike.
    profiles: Value,
    /// The texts of the names, which its name server answers with.
    pub(super) records: Records,
}

impl Authority {
    pub(super) fn new() -> Result<Self> {
        let signer = Signer::new()?;
        let folder = tempfile::tempdir()?;
        let own = signer.leaf("127.0.0.1", (2020, 2090))?;
        fs::write(folder.path().join("root.pem"), &signer.pem)?;
        fs::write(folder.path().join("own.pem"), &own.certificate)?;
        fs::write(folder.path().join("own.key"), &own.key)?;
        Ok(Self {
            signer,
            folder,
            api: free_port()?,
            management: free_port()?,
            profiles: Value::Null,
            records: Records::default(),
        })
    }

    pub(super) fn source(&self) -> CertificateSource {
        CertificateSource::Authority {
            directory: format!("https://127.0.0.1:{}/dir", self.api),
            root: Some(self.folder.path().join("root.pem")),
        }
    }

    /// Starts Pebble, which checks a name at `checked` and refuses the names of `blocked`.
    pub(super) async fn run(&self, checked: u16, blocked: &[&str]) -> Result<Child> {
        let program = std::env::var_os("PEBBLE").context("PEBBLE names no program")?;
        let path = |name: &str| self.folder.path().join(name);
        let config = json!({"pebble": {
            "listenAddress": format!("127.0.0.1:{}", self.api),
            "managementListenAddress": format!("127.0.0.1:{}", self.management),
            "certificate": path("own.pem"),
            "privateKey": path("own.key"),
            "httpPort": free_port()?,
            "tlsPort": checked,
            "ocspResponderURL": "",
            "externalAccountBindingRequired": false,
            "domainBlocklist": blocked,
            "profiles": self.profiles,
            "retryAfter": {"authz": 1, "order": 1},
        }});
        fs::write(path("pebble.json"), config.to_string())?;
        let server = name_server(Arc::clone(&self.records)).await?.to_string();
        let running = Command::new(program)
            .arg("-config")
            .arg(path("pebble.json"))
            .args(["-dnsserver", &server])
            .env("PEBBLE_VA_NOSLEEP", "1")
            .env("PEBBLE_WFE_NONCEREJECT", "0")
            .env("PEBBLE_AUTHZREUSE", "0")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()?;
        let until = Instant::now() + PATIENCE;
        // Pebble opens its two doors in no order, and the root is asked at the second.
        for port in [self.api, self.management] {
            while TcpStream::connect((Ipv4Addr::LOCALHOST, port))
                .await
                .is_err()
            {
                ensure!(Instant::now() < until, "Pebble did not start");
                sleep(Duration::from_millis(50)).await;
            }
        }
        Ok(running)
    }

    /// The certificate that signs what Pebble gives.
    pub(super) async fn root(&self) -> Result<CertificateDer<'static>> {
        let pem = self.root_pem().await?;
        Ok(CertificateDer::from_pem_slice(pem.as_bytes())?)
    }

    /// Has who trusts what reaches the authority trust the names it certifies too, as a
    /// computer of the world outside does.
    pub(super) async fn trusted_too(&self) -> Result<()> {
        let path = self.folder.path().join("root.pem");
        let both = format!("{}\n{}", fs::read_to_string(&path)?, self.root_pem().await?);
        Ok(fs::write(path, both)?)
    }

    async fn root_pem(&self) -> Result<String> {
        let host = format!("127.0.0.1:{}", self.management);
        let stream = greet(&trusting(&self.signer.der)?, self.management, "127.0.0.1").await?;
        let answer = exchange_over(stream, &host, "GET", "/roots/0", &[], b"").await?;
        let start = answer.body.find("-----BEGIN").context("no certificate")?;
        Ok(answer.body[start..].to_owned())
    }
}

/// Puts a certificate where the server keeps the one it had.
fn kept_from_before(folders: &Folders, leaf: &Leaf) -> Result<()> {
    let folder = folders.root.path().join("data").join("tls");
    fs::create_dir_all(&folder)?;
    let kept = format!("{}{}", leaf.key, leaf.certificate);
    Ok(fs::write(folder.join("certificate.pem"), kept)?)
}

/// The names of what an export of `data` holds.
pub(super) fn exported(data: &Path, into: &Path) -> Result<Vec<String>> {
    export(data, None, None, into, |_| {})?;
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(fs::File::open(into)?));
    let entries = archive.entries()?;
    entries
        .map(|entry| Ok(entry?.path()?.display().to_string()))
        .collect()
}

#[tokio::test]
async fn a_certificate_is_had_from_an_authority_and_renewed_long_before_its_end() -> Result<()> {
    let authority = Authority::new()?;
    let folders = Folders::new()?;
    let https = settings(authority.source())?;
    let _pebble = authority.run(https.port, &[]).await?;

    let running = serving(folders, &https).await?;
    running.certificate_says("ends in ").await?;

    let root = authority.root().await?;
    greet(&trusting(&root)?, https.port, NAME).await?;
    let data = running.folders.root.path().join("data");
    let kept = data.join("tls").join("certificate.pem");
    ensure!(kept.is_file(), "not kept");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(&kept)?.permissions().mode() & 0o777, 0o600);
    }
    let names = exported(&data, &running.folders.root.path().join("moved"))?;
    assert!(!names.is_empty());
    for name in names {
        assert!(!name.contains("tls") && !name.ends_with(".pem"), "{name}");
    }
    let Running {
        server, folders, ..
    } = running;
    server.shutdown().await;

    // One that is past two thirds of its life is replaced, and served until then.
    let due = authority.signer.leaf(NAME, (2000, 2036))?;
    kept_from_before(&folders, &due)?;
    let running = serving(folders, &https).await?;
    let new = replaced(https.port, &due.der).await?;
    greet(&trusting(&root)?, https.port, NAME).await?;
    assert_eq!(served(https.port).await?, new);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn an_address_in_numbers_has_a_certificate_of_a_few_days() -> Result<()> {
    let address = "127.0.0.1";
    let mut authority = Authority::new()?;
    // Like Let's Encrypt, where an address has only the short ones: 160 hours.
    authority.profiles = json!({"shortlived": {"description": "", "validityPeriod": 576_000}});
    let https = settings_at(address, authority.source())?;
    let _pebble = authority.run(https.port, &[]).await?;

    let running = serving(Folders::new()?, &https).await?;

    running.certificate_says("ends in 6 days").await?;
    let secure = trusting(&authority.root().await?)?;
    let host = format!("{address}:{}", https.port);
    let stream = greet(&secure, https.port, address).await?;
    let answer = exchange_over(stream, &host, "GET", "/health", &[], b"").await?;
    assert_eq!(answer.status, 204);
    // Nothing answers for a name, and the plain port sends to the address.
    assert!(greet(&looking()?, https.port, NAME).await.is_err());
    let plain = format!("127.0.0.1:{}", https.plain_port);
    let moved = exchange(&plain, "GET", "/", &[], b"").await?;
    let location = format!("location: https://{host}/");
    assert!(moved.head.contains(&location), "{}", moved.head);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_refusal_and_a_closed_port_are_said_and_the_server_goes_on() -> Result<()> {
    for (blocked, closed, said) in [
        (&[NAME][..], false, "none yet; not renewed: it was refused"),
        // Let's Encrypt says `connection` of a closed port; Pebble says `unauthorized`.
        (
            &[],
            true,
            "none yet; not renewed: the name does not lead here",
        ),
    ] {
        let authority = Authority::new()?;
        let https = settings(authority.source())?;
        let checked = if closed { free_port()? } else { https.port };
        let _pebble = authority.run(checked, blocked).await?;

        let running = serving(Folders::new()?, &https).await?;

        running.certificate_says(said).await?;
        assert!(greet(&looking()?, https.port, NAME).await.is_err());
        running.server.shutdown().await;
    }
    Ok(())
}

#[tokio::test]
async fn an_expired_certificate_is_served_while_the_authority_is_away() -> Result<()> {
    let authority = Authority::new()?;
    let folders = Folders::new()?;
    let expired = authority.signer.leaf(NAME, (2000, 2001))?;
    kept_from_before(&folders, &expired)?;
    let https = settings(authority.source())?;

    let running = serving(folders, &https).await?;

    running
        .certificate_says("ends in 0 days; not renewed: the authority did not answer")
        .await?;
    assert_eq!(served(https.port).await?, expired.der);
    let _pebble = authority.run(https.port, &[]).await?;
    replaced(https.port, &expired.der).await?;
    running.certificate_says("ends in ").await?;
    running.server.shutdown().await;
    Ok(())
}
