//! The certificate of a person, with the Chrome of the machine and sites of our own that ask for
//! one. What would be wrong: a site, a tab or a browser that gets it without the yes, or a piece
//! of it left on the disk.

use std::{convert::Infallible, fs, net::Ipv4Addr, path::Path, sync::Arc, time::Duration};

use anarchy_platform::Driven;
use anarchy_tools::provider;
use anyhow::{Context, Result, bail, ensure};
use http_body_util::{BodyExt, Full};
use hyper::{
    Request, Response, StatusCode,
    body::{Bytes, Incoming},
    header,
    server::conn::http1,
    service::service_fn,
};
use hyper_util::rt::TokioIo;
use rcgen::{
    BasicConstraints, CertificateParams, CertifiedIssuer, DnType, ExtendedKeyUsagePurpose, IsCa,
    KeyPair, PublicKeyData,
};
use ring::digest;
use rustls::{
    RootCertStore, ServerConfig, SupportedProtocolVersion,
    pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
    server::WebPkiClientVerifier,
    version::{TLS12, TLS13},
};
use serde_json::{Value, json};
use tokio::{
    net::TcpListener,
    task::JoinHandle,
    time::{Instant, sleep},
};
use tokio_rustls::TlsAcceptor;

use crate::{
    LocalPorts,
    adverts::Whole,
    cdp::Cdp,
    certificate::{Front, Identity, Loan, MARK, headers_of},
    find,
    process::{self, Chromium},
    wall::{Rule, Wall},
};

use base64::{Engine, engine::general_purpose::STANDARD};

const WAIT: Duration = Duration::from_secs(30);

/// Made here, of nobody, and good for nothing else.
struct Papers {
    authority: CertificateDer<'static>,
    sites: (CertificateDer<'static>, Vec<u8>),
    sites_pin: String,
    person: (CertificateDer<'static>, Vec<u8>),
}

impl Papers {
    fn new() -> Result<Self> {
        let mut params = CertificateParams::new(Vec::new())?;
        params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        params
            .distinguished_name
            .push(DnType::CommonName, "Test authority");
        let authority = CertifiedIssuer::self_signed(params, KeyPair::generate()?)?;
        let sites_key = KeyPair::generate()?;
        let mut sites =
            CertificateParams::new(vec!["127.0.0.1".to_owned(), "localhost".to_owned()])?;
        sites.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        let sites = sites.signed_by(&sites_key, &authority)?;
        let person_key = KeyPair::generate()?;
        let mut person = CertificateParams::new(Vec::new())?;
        person
            .distinguished_name
            .push(DnType::CommonName, "MARINA EXEMPLO:00000000000");
        person.extended_key_usages = vec![ExtendedKeyUsagePurpose::ClientAuth];
        let person = person.signed_by(&person_key, &authority)?;
        Ok(Self {
            authority: authority.der().clone(),
            sites_pin: STANDARD.encode(digest::digest(
                &digest::SHA256,
                &sites_key.subject_public_key_info(),
            )),
            sites: (sites.der().clone(), sites_key.serialize_der()),
            person: (person.der().clone(), person_key.serialize_der()),
        })
    }

    fn roots(&self) -> Result<RootCertStore> {
        let mut roots = RootCertStore::empty();
        roots.add(self.authority.clone())?;
        Ok(roots)
    }

    fn identity(&self) -> Identity {
        Identity {
            chain: vec![self.person.0.clone()],
            key: PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(self.person.1.clone())),
        }
    }
}

/// A site that asks for a certificate, lets in who has none, and says what it got.
async fn site(papers: &Papers, version: &'static SupportedProtocolVersion) -> Result<u16> {
    let verifier = WebPkiClientVerifier::builder_with_provider(
        Arc::new(papers.roots()?),
        Arc::new(provider()),
    )
    .allow_unauthenticated()
    .build()?;
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(papers.sites.1.clone()));
    let config = ServerConfig::builder_with_provider(Arc::new(provider()))
        .with_protocol_versions(&[version])?
        .with_client_cert_verifier(verifier)
        .with_single_cert(vec![papers.sites.0.clone()], key)?;
    let acceptor = TlsAcceptor::from(Arc::new(config));
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let port = listener.local_addr()?.port();
    let person = papers.person.0.clone();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let (acceptor, person) = (acceptor.clone(), person.clone());
            tokio::spawn(async move {
                let Ok(stream) = acceptor.accept(stream).await else {
                    return;
                };
                let given = stream.get_ref().1.peer_certificates();
                let who = match given.and_then(|chain| chain.first()) {
                    Some(given) if *given == person => "marina",
                    Some(_) => "another",
                    None => "none",
                };
                let service = service_fn(move |request| page(who, request));
                // Failing means who asked went away.
                let _ = http1::Builder::new()
                    .serve_connection(TokioIo::new(stream), service)
                    .await;
            });
        }
    });
    Ok(port)
}

async fn page(
    who: &'static str,
    request: Request<Incoming>,
) -> Result<Response<Full<Bytes>>, Infallible> {
    let marked = request.headers().contains_key(MARK);
    let cookie = request
        .headers()
        .get(header::COOKIE)
        .and_then(|cookie| cookie.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    let path = request.uri().path().to_owned();
    let query = request.uri().query().unwrap_or_default().to_owned();
    let body = request
        .into_body()
        .collect()
        .await
        .map(|body| String::from_utf8_lossy(&body.to_bytes()).into_owned())
        .unwrap_or_default();
    let mut answer = Response::new(Full::default());
    let headers = answer.headers_mut();
    let said = match path.as_str() {
        "/go" => {
            *answer.status_mut() = StatusCode::FOUND;
            if let Ok(to) = query.parse() {
                answer.headers_mut().insert(header::LOCATION, to);
            }
            return Ok(answer);
        }
        "/sub" => {
            headers.insert(
                header::ACCESS_CONTROL_ALLOW_ORIGIN,
                header::HeaderValue::from_static("*"),
            );
            format!("sub={who} mark={marked}")
        }
        _ => {
            headers.insert(
                header::CONTENT_TYPE,
                header::HeaderValue::from_static("text/html"),
            );
            headers.insert(
                header::SET_COOKIE,
                header::HeaderValue::from_static("kept=yes; Secure; Path=/"),
            );
            format!(
                "<body>cert={who} mark={marked} cookie={cookie} sent={body} \
                 <form method=post action=/posted><input name=field value=typed></form>\
                 <script>fetch('/sub').then(r => r.text()).then(t => document.body.append(' ' + t))\
                 </script></body>"
            )
        }
    };
    *answer.body_mut() = Full::new(Bytes::from(said));
    Ok(answer)
}

/// A browser of a bot, behind a wall that may lend it a certificate.
struct Bot {
    cdp: Cdp,
    rule: Arc<Rule>,
    front: Arc<Front>,
    chromium: Chromium,
    profile: std::path::PathBuf,
    _wall: Wall,
}

impl Bot {
    async fn start(papers: &Papers, profile: &Path, ports: Vec<u16>) -> Result<Self> {
        let front = Arc::new(Front::new(papers.roots()?).context("no face")?);
        let listening: LocalPorts = Arc::new(move |_| {
            let ports = ports.clone();
            Box::pin(async move { ports })
        });
        let rule = Arc::new(
            Rule::new(Vec::new(), listening, Arc::new(Whole::default()), None)
                .fronted(Arc::clone(&front)),
        );
        rule.serve_folder("project");
        let wall = Wall::start(Arc::clone(&rule)).await?;
        fs::create_dir_all(profile)?;
        let program = find(None).context("these tests need Chrome, Chromium or Edge")?;
        // The sites of the test are believed as those of the web are.
        let trusted = format!("{},{}", front.pin, papers.sites_pin);
        let Driven {
            tree,
            input,
            output,
            errors,
        } = process::launch(
            &program,
            Vec::new(),
            profile,
            wall.address,
            true,
            Some(&trusted),
        )?;
        let chromium = Chromium::new(tree, errors);
        let cdp = Cdp::start(input, output);
        cdp.call_within(
            Duration::from_secs(90),
            None,
            "Browser.getVersion",
            json!({}),
        )
        .await?;
        Ok(Self {
            cdp,
            rule,
            front,
            chromium,
            profile: profile.to_owned(),
            _wall: wall,
        })
    }

    /// A tab: its id and the session it is spoken to by.
    async fn tab(&self) -> Result<(String, String)> {
        let blank = json!({"url": "about:blank"});
        let made = self.cdp.call(None, "Target.createTarget", blank).await?;
        let target = made["targetId"].as_str().context("no tab")?.to_owned();
        let attach = json!({"targetId": target, "flatten": true});
        let attached = self.cdp.call(None, "Target.attachToTarget", attach).await?;
        let session = attached["sessionId"].as_str().context("no session")?;
        Ok((target, session.to_owned()))
    }

    async fn run(&self, session: &str, script: &str) -> Result<String> {
        let ask = json!({"expression": script, "returnByValue": true});
        let told = self
            .cdp
            .call(Some(session), "Runtime.evaluate", ask)
            .await?;
        Ok(told["result"]["value"]
            .as_str()
            .unwrap_or_default()
            .to_owned())
    }

    /// What the page at `to` says, once the tab is there and the page asked for what it asks.
    async fn shown(&self, session: &str, at: &str) -> Result<String> {
        let script = "document.readyState === 'complete' \
                      ? location.href + '\\n' + document.body.innerText : ''";
        let until = Instant::now() + WAIT;
        let mut last = String::new();
        while Instant::now() < until {
            // While one page gives way to the next, nothing can be asked of either.
            last = self.run(session, script).await.unwrap_or_default();
            if let Some((url, text)) = last.split_once('\n')
                && url == at
                && text.contains("sub=")
            {
                return Ok(text.to_owned());
            }
            sleep(Duration::from_millis(100)).await;
        }
        bail!("not at {at}: {last:?}")
    }

    async fn open(&self, session: &str, url: &str) -> Result<String> {
        self.open_to(session, url, url).await
    }

    async fn open_to(&self, session: &str, url: &str, at: &str) -> Result<String> {
        // A page of its own first, so that what is read is never the one of before.
        self.cdp
            .call(
                Some(session),
                "Page.navigate",
                json!({"url": "about:blank"}),
            )
            .await?;
        self.cdp
            .call(Some(session), "Page.navigate", json!({"url": url}))
            .await?;
        self.shown(session, at).await
    }

    /// Lends the certificate to the tab for the site, and carries its requests as the product
    /// does until the entry is over.
    async fn lend(
        &self,
        papers: &Papers,
        (target, session): &(String, String),
        site: &str,
    ) -> Result<JoinHandle<()>> {
        let loan: Arc<Loan> = Arc::new(
            self.front
                .lend(papers.identity(), target, site)
                .context("not lent")?,
        );
        let mut events = self.cdp.events();
        let every = json!({"patterns": [{"urlPattern": "*"}]});
        self.cdp.call(Some(session), "Fetch.enable", every).await?;
        self.rule.lend(Arc::clone(&loan));
        let (cdp, rule, session) = (self.cdp.clone(), Arc::clone(&self.rule), session.clone());
        Ok(tokio::spawn(async move {
            while let Ok(event) = events.recv().await {
                if event.session.as_deref() != Some(session.as_str())
                    || event.method != "Fetch.requestPaused"
                {
                    continue;
                }
                let headers = loan.headers(&event.params);
                let over = headers.is_none();
                let headers: Value = headers.unwrap_or_else(|| headers_of(&event.params, None));
                let on = json!({"requestId": event.params["requestId"], "headers": headers});
                cdp.tell(Some(&session), "Fetch.continueRequest", on);
                if over {
                    break;
                }
            }
            rule.end_loan(&loan);
            cdp.tell(Some(&session), "Fetch.disable", json!({}));
        }))
    }

    async fn close(mut self) -> std::path::PathBuf {
        self.cdp.tell(None, "Browser.close", json!({}));
        self.chromium.end(Duration::from_secs(10)).await;
        self.profile
    }
}

/// Whether any file under `folder` holds these bytes.
fn holds(folder: &Path, bytes: &[u8]) -> Result<bool> {
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        let kind = fs::symlink_metadata(&path)?;
        if kind.is_dir() {
            if holds(&path, bytes)? {
                return Ok(true);
            }
        } else if kind.is_file() && fs::read(&path)?.windows(bytes.len()).any(|at| at == bytes) {
            return Ok(true);
        }
    }
    Ok(false)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_certificate_enters_one_site_in_one_tab_once_and_never_rests_on_the_disk() -> Result<()> {
    let papers = Papers::new()?;
    // The one that lends asks for the old version, as the sites of the government here do.
    let (here, there) = (site(&papers, &TLS12).await?, site(&papers, &TLS13).await?);
    let (a, b) = (
        format!("https://127.0.0.1:{here}"),
        format!("https://localhost:{there}"),
    );
    let folder = tempfile::tempdir()?;
    let nina = Bot::start(&papers, &folder.path().join("nina"), vec![here, there]).await?;
    let (first, other) = (nina.tab().await?, nina.tab().await?);

    let before = nina.open(&first.1, &format!("{a}/")).await?;
    ensure!(before.contains("cert=none"), "without a yes: {before}");
    ensure!(before.contains("sub=none"), "without a yes: {before}");

    // The tunnel already open to the site is cut, or the certificate would not be offered.
    let entry = nina.lend(&papers, &first, &a).await?;
    let elsewhere = nina.open(&other.1, &format!("{a}/")).await?;
    ensure!(elsewhere.contains("cert=none"), "another tab: {elsewhere}");
    ensure!(elsewhere.contains("sub=none"), "another tab: {elsewhere}");

    // A page of a stranger in the very tab asks the site before the tab goes there.
    nina.open(&first.1, &format!("{b}/")).await?;
    let asked = format!("fetch('{a}/sub').then(r => r.text()).then(t => document.title = t); ''");
    nina.run(&first.1, &asked).await?;
    sleep(Duration::from_secs(1)).await;
    let stranger = nina.run(&first.1, "document.title").await?;
    ensure!(stranger.contains("sub=none"), "a stranger: {stranger}");

    let entered = nina.open(&first.1, &format!("{a}/")).await?;
    ensure!(entered.contains("cert=marina"), "the entry: {entered}");
    ensure!(
        entered.contains("sub=marina"),
        "what the page asks: {entered}"
    );
    ensure!(entered.contains("mark=false"), "the mark left: {entered}");
    ensure!(
        entered.contains("cookie=kept=yes"),
        "the cookies: {entered}"
    );

    // A form sent inside the site, as a sign-in is.
    nina.run(&first.1, "document.forms[0].submit(); ''").await?;
    let posted = nina.shown(&first.1, &format!("{a}/posted")).await?;
    ensure!(posted.contains("cert=marina"), "the form: {posted}");
    ensure!(posted.contains("sent=field=typed"), "the form: {posted}");

    // Another name, reached by a redirect of the site itself.
    let away = nina
        .open_to(&first.1, &format!("{a}/go?{b}/"), &format!("{b}/"))
        .await;
    // `open_to` leaves by a blank page, which is not a site, so the entry still stands.
    let away = away?;
    ensure!(away.contains("cert=none"), "another name: {away}");
    ensure!(away.contains("sub=none"), "another name: {away}");
    entry.await?;
    let again = nina.open(&first.1, &format!("{a}/")).await?;
    ensure!(again.contains("cert=none"), "a yes is one entry: {again}");

    // Another bot has another browser, which was lent nothing.
    let tobias = Bot::start(&papers, &folder.path().join("tobias"), vec![here, there]).await?;
    let held = nina.lend(&papers, &first, &a).await?;
    let (_, theirs) = tobias.tab().await?;
    let page = tobias.open(&theirs, &format!("{a}/")).await?;
    ensure!(page.contains("cert=none"), "another bot: {page}");

    held.abort();
    for bot in [nina, tobias] {
        let profile = bot.close().await;
        let key = &papers.person.1;
        let middle = &key[key.len() / 4..key.len() / 4 + 24];
        for (what, bytes) in [
            ("the key", middle),
            (
                "the key in base64",
                &STANDARD.encode(middle).as_bytes()[..24],
            ),
            (
                "the certificate",
                &papers.person.0[papers.person.0.len() / 2..][..48],
            ),
        ] {
            ensure!(!holds(&profile, bytes)?, "{what} is in {profile:?}");
        }
    }
    Ok(())
}
