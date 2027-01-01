//! Reaching a home from anywhere: an imitated bridge and service of accounts, the authority on
//! this computer (Pebble, named by `PEBBLE`) which checks the names through the bridge, and a
//! browser that comes by the name.

use std::{net::SocketAddr, path::PathBuf, sync::Arc};

use anarchy_line::{Identity, Join, Message as Said, ServerPass};
use anarchy_server::{
    CertificateSource, CopyFrom, Lent, Setup, TestService, restore_elsewhere, set_up,
};
use anarchy_tools::provider;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use engine_lab::{
    FakeAway, FakeLog,
    bridge::{ACCOUNT, Bridge},
    sha256_hex,
};
use tokio::{
    io::{AsyncReadExt, copy_bidirectional},
    net::TcpListener,
    process::Child,
    time::{Instant, sleep},
};
use tokio_rustls::{
    TlsAcceptor,
    rustls::{
        ServerConfig,
        pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject},
        server::ParsedCertificate,
    },
};
use tokio_util::sync::{CancellationToken, DropGuard};

use super::{
    calls::{call, hang_up, say_something, told},
    care::care,
    copies::copies_where,
    https::{Authority, exported, free_port, greet, trusting},
    notices::subscribe,
    *,
};

mod lending;

pub(super) const DOMAIN: &str = "lab.test";
const COMPUTER: &str = "Casa";
/// A file that takes many turns of the line.
const BIG: usize = 8 * 1024 * 1024;
/// Between two reads of the public records.
const WATCH: Duration = Duration::from_millis(200);
/// Two devices told apart by what they say they are.
const PHONE: &str = "Mozilla/5.0 (Linux; Android 15) Chrome/131.0 Mobile Safari/537.36";
const LAPTOP: &str = "Mozilla/5.0 (X11; Linux x86_64; rv:133.0) Gecko/20100101 Firefox/133.0";

/// The service of the accounts and what stands around it.
pub(super) struct World {
    pub(super) authority: Authority,
    pub(super) bridge: Bridge,
    log: FakeLog,
    /// What signs the certificates of the names.
    root: CertificateDer<'static>,
    _pebble: Child,
}

impl World {
    pub(super) async fn new() -> Result<Self> {
        let mut authority = Authority::new()?;
        let leaf = authority
            .signer
            .leaf(&format!("bridge.{DOMAIN}"), (2020, 2090))?;
        let bridge = Bridge::start(DOMAIN, &leaf.certificate, &leaf.key).await?;
        // The name servers of the domain are what the bridge writes in.
        authority.records = bridge.records();
        let pebble = authority.run(bridge.port(), &[]).await?;
        let root = authority.root().await?;
        Ok(Self {
            authority,
            bridge,
            log: FakeLog::start().await?,
            root,
            _pebble: pebble,
        })
    }

    /// Where the accounts are: at the port of the bridge, which is never the usual one here.
    fn site(&self) -> String {
        format!("https://{DOMAIN}:{}/", self.bridge.port())
    }

    /// A home of its own, in no account yet, and a tab of the person at its computer.
    pub(super) async fn home(&self, tune: impl FnOnce(&mut Config)) -> Result<(Running, Tab)> {
        let folders = Folders::new()?;
        let mut config = self.config(&folders)?;
        tune(&mut config);
        let running = Running::configured(folders, config).await?;
        let tab = running.tab().await?;
        Ok((running, tab))
    }

    /// A home of its own, already in the account under its name.
    async fn joined_home(&self) -> Result<(Running, Tab, String)> {
        let (running, mut owner) = self.home(|_| {}).await?;
        let name = self.join(&mut owner).await?;
        Ok((running, owner, name))
    }

    /// A home in the account whose owner is told on a phone, of a push service of its own.
    async fn joined_with_a_phone(&self) -> Result<(FakeAway, Running, Tab, String)> {
        let fake = FakeAway::start().await?;
        let away = fake.origin().to_owned();
        let (running, mut owner) = self.home(|config| config.push_service = Some(away)).await?;
        owner.settings(subscribe(&fake.endpoint("ok"))).await?;
        let name = self.join(&mut owner).await?;
        Ok((fake, running, owner, name))
    }

    /// The settings of a home over `folders` that reaches what stands around the service.
    fn config(&self, folders: &Folders) -> Result<Config> {
        let CertificateSource::Authority { directory, root } = self.authority.source() else {
            bail!("not an authority");
        };
        let mut config = folders.config(PING_EVERY);
        config.anywhere.test = Some(TestService {
            domain: DOMAIN.to_owned(),
            bridges: vec![SocketAddr::from((Ipv4Addr::LOCALHOST, self.bridge.port()))],
            root: root.context("no root")?,
            authority: directory,
            port: free_port()?,
            retry: Duration::from_millis(100),
            log: self.log.address()?,
            watch: WATCH,
            lent: Lent::default(),
            names_root: Some(self.names_root(folders)?),
        });
        Ok(config)
    }

    /// What signs the certificates of the names, written where a home reads it.
    fn names_root(&self, folders: &Folders) -> Result<PathBuf> {
        let file = folders.root.path().join("names.pem");
        let pem = format!(
            "-----BEGIN CERTIFICATE-----\n{}\n-----END CERTIFICATE-----\n",
            STANDARD.encode(&self.root)
        );
        fs::write(&file, pem)?;
        Ok(file)
    }

    /// Shuts the home down, does `between` on its data and starts it over the same things.
    async fn restarted(
        &self,
        running: Running,
        push: Option<&FakeAway>,
        between: impl FnOnce(&Path) -> Result<()>,
    ) -> Result<(Running, Tab)> {
        let Running {
            server, folders, ..
        } = running;
        server.shutdown().await;
        between(&folders.root.path().join("data"))?;
        let mut config = self.config(&folders)?;
        config.push_service = push.map(|fake| fake.origin().to_owned());
        let running = Running::configured(folders, config).await?;
        let tab = running.tab().await?;
        Ok((running, tab))
    }

    /// The digest of the key in the certificate served for `name`, as the public records have it.
    async fn key_served(&self, name: &str) -> Result<String> {
        let client = trusting(&self.root)?;
        let stream = greet(&client, self.bridge.port(), name).await?;
        let chain = stream.get_ref().1.peer_certificates();
        let first = chain.and_then(<[_]>::first).context("no certificate")?;
        let certificate = ParsedCertificate::try_from(first)?;
        Ok(sha256_hex(certificate.subject_public_key_info().as_ref()))
    }

    /// Has the page of `tab` ask the person whether they are there to do `action`, follows where
    /// it is sent and gives back what the site confirmed.
    async fn confirms_on_the_site(&self, tab: &mut Tab, action: &str) -> Result<String> {
        let ask = json!({"type": "confirmPerson", "action": action});
        let url = tab.reply_to(ask, "link").await?;
        self.bridge.confirmation(url.as_str().context("no page")?)
    }

    /// Waits for the records to be read whole, from their beginning, after this was called.
    async fn read_again(&self) -> Result<()> {
        // One may be half way through.
        let after = self.log.reads() + 2;
        let until = Instant::now() + PATIENCE;
        while self.log.reads() < after {
            ensure!(Instant::now() < until, "the records are not read");
            sleep(Duration::from_millis(20)).await;
        }
        Ok(())
    }

    /// Puts the home in the account, as a person at its computer does, and waits until it
    /// serves its name.
    pub(super) async fn join(&self, owner: &mut Tab) -> Result<String> {
        let url = self.ask(owner).await?;
        self.signs_in_at(owner, &url).await
    }

    /// The person goes on at the page of `url`, and the home takes what the site gave.
    async fn signs_in_at(&self, owner: &mut Tab, url: &str) -> Result<String> {
        let grant = self.bridge.grant(url, COMPUTER)?;
        owner
            .places(json!({"type": "joinedAccount", "grant": grant}))
            .await?;
        Self::serves(owner).await
    }

    /// The name of the home, once it serves it.
    async fn serves(owner: &mut Tab) -> Result<String> {
        let account = owner
            .account_where(|account| account["name"].is_string() && account["preparing"] == false)
            .await?;
        Ok(account["name"].as_str().context("no name")?.to_owned())
    }

    /// The page of the site that the page of the home goes to, to join: it says which home asks
    /// and where to come back, and shows no code.
    async fn ask(&self, owner: &mut Tab) -> Result<String> {
        let places = owner.places(json!({"type": "joinAccount"})).await?;
        let joining = &places["account"]["joining"];
        assert!(joining["code"].is_null(), "{joining}");
        let url = joining["url"].as_str().context("no link")?;
        ensure!(url.starts_with(&format!("{}join#", self.site())), "{url}");
        Ok(url.to_owned())
    }

    /// What `anarchy-bot setup` is told at the terminal of the computer of `running`.
    async fn terminal(&self, running: &Running) -> Result<Setup> {
        let data = running.folders.root.path().join("data");
        let setting = self.config(&running.folders)?.anywhere;
        let said = set_up(&data, &setting, None, PATIENCE).await?;
        // The code is not left behind.
        assert!(!data.join("anywhere").join("setup.json").exists());
        said.context("a program with no accounts")
    }

    /// What a browser does to reach `name`: TLS that asks for it, through the bridge.
    async fn browser(&self, name: &str) -> Result<Browser> {
        self.browser_at(name, 443).await
    }

    /// One that comes to the name by the port of the bridge of this number.
    async fn browser_at(&self, name: &str, port: u16) -> Result<Browser> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let host = listener.local_addr()?.to_string();
        let client = Arc::new(trusting(&self.root)?);
        let (bridge, asked) = (self.bridge.port(), name.to_owned());
        let stop = CancellationToken::new();
        tokio::spawn(stop.clone().run_until_cancelled_owned(async move {
            while let Ok((mut plain, _)) = listener.accept().await {
                let (client, name) = (Arc::clone(&client), asked.clone());
                tokio::spawn(async move {
                    // Refused, the connection is closed, and the request has no answer.
                    if let Ok(mut secure) = greet(&client, bridge, &name).await {
                        let _ = copy_bidirectional(&mut plain, &mut secure).await;
                    }
                });
            }
        }));
        let authority = match port {
            443 => name.to_owned(),
            port => format!("{name}:{port}"),
        };
        Ok(Browser {
            host,
            authority,
            name: name.to_owned(),
            _listening: stop.drop_guard(),
        })
    }
}

impl World {
    /// Falls and comes back, seen by the home both ways.
    async fn returns(&mut self, owner: &mut Tab) -> Result<()> {
        self.bridge.down().await;
        owner
            .account_where(|account| account["trouble"] == "offline")
            .await?;
        self.bridge.up().await
    }
}

impl Tab {
    /// Asks how the account is until it is as expected.
    async fn account_where(&mut self, matches: impl Fn(&Value) -> bool) -> Result<Value> {
        let until = Instant::now() + 3 * PATIENCE;
        loop {
            let places = self.places(json!({"type": "places"})).await?;
            let account = &places["account"];
            if matches(account) {
                return Ok(account.clone());
            }
            ensure!(Instant::now() < until, "the account is still {account}");
            sleep(Duration::from_millis(100)).await;
        }
    }

    /// Talks with a new bot: the conversation, once it answered.
    async fn talks(&mut self) -> Result<String> {
        let nina = self.new_agent("Nina").await?;
        let conversation = new_id();
        let mut view = View::default();
        let said = create(&conversation, &nina, "echo oi");
        self.converse(&conversation, &mut view, said, 2).await?;
        assert_eq!(view.answer(), Some("oi"));
        Ok(conversation)
    }

    /// The first of who waits at the door, waited for.
    async fn arrival(&mut self) -> Result<Value> {
        let workspace = self
            .workspace_where(|it| it["anywhere"]["arrivals"][0]["id"].is_string())
            .await?;
        Ok(workspace["anywhere"]["arrivals"][0].clone())
    }

    async fn says(&mut self, id: &str, yes: bool) -> Result<()> {
        self.done(json!({"type": "answerArrival", "id": id, "yes": yes}))
            .await?;
        self.workspace_where(|it| it["anywhere"]["arrivals"] == json!([]))
            .await?;
        Ok(())
    }
}

/// Who comes by the name of a home.
struct Browser {
    /// Where plain HTTP goes into the connection by the name.
    host: String,
    /// The name, with its port when it is not the usual one.
    authority: String,
    name: String,
    _listening: DropGuard,
}

impl Browser {
    fn origin(&self) -> String {
        format!("https://{}", self.authority)
    }

    async fn request(
        &self,
        method: &str,
        path: &str,
        cookie: &str,
        more: &[(&str, &str)],
        body: &[u8],
    ) -> Result<Answer> {
        let origin = self.origin();
        let mut headers = vec![
            ("Host", self.authority.as_str()),
            ("Origin", origin.as_str()),
            ("Cookie", cookie),
        ];
        headers.extend_from_slice(more);
        exchange(&self.host, method, path, &headers, body).await
    }

    async fn get(&self, path: &str, cookie: &str) -> Result<Answer> {
        self.request("GET", path, cookie, &[], b"").await
    }

    async fn typed(&self, code: &str, cookie: &str) -> Result<Answer> {
        let json = [("Content-Type", "application/json")];
        let body = json!({ "code": code }).to_string();
        self.request("POST", "/session", cookie, &json, body.as_bytes())
            .await
    }

    /// How the door says who holds `cookie` stands.
    async fn stands(&self, cookie: &str) -> Result<Value> {
        let answer = self.get("/session", cookie).await?;
        ensure!(answer.status == 401, "stands at {}", answer.status);
        Ok(serde_json::from_str(&answer.body)?)
    }

    /// Comes with a ticket and waits at the door: what it holds meanwhile.
    async fn arrives(&self, world: &World) -> Result<String> {
        self.arrives_with(&world.bridge.ticket(&self.name)?, PHONE)
            .await
    }

    async fn arrives_with(&self, ticket: &str, device: &str) -> Result<String> {
        let path = format!("/enter?ticket={ticket}");
        let as_device = [("User-Agent", device)];
        let answer = self.request("GET", &path, "", &as_device, b"").await?;
        assert_eq!(answer.status, 303);
        let kept = "; httponly; secure; samesite=strict; path=/; max-age=300";
        assert!(answer.head.contains(kept), "{}", answer.head);
        let held = answer.cookie()?;
        assert!(held.starts_with("__Host-anarchy-arrival-"), "{held}");
        Ok(held)
    }

    /// The cookie of the session, when who holds `held` is let in without anybody being asked.
    async fn let_in(&self, held: &str) -> Result<String> {
        let answer = self.get("/session", held).await?;
        assert_eq!(answer.status, 204);
        let session = answer.cookie()?;
        assert!(session.starts_with("__Host-anarchy-"), "{session}");
        Ok(session)
    }

    /// Comes from another device and waits, and the person says in the e-mail that it is them:
    /// the site sends that same browser to the home again, which lets it in.
    async fn gets_in_by_mail(&self, world: &World) -> Result<()> {
        let ticket = world.bridge.ticket(&self.name)?;
        let held = self.arrives_with(&ticket, LAPTOP).await?;
        let standing = self.stands(&held).await?;
        assert_eq!(standing["arrival"], "waiting");
        let page = standing["sure"].as_str().context("no page of the e-mail")?;
        let ticket = world.bridge.sure_by_mail(page)?;
        let held = self.arrives_with(&ticket, LAPTOP).await?;
        self.let_in(&held).await?;
        Ok(())
    }

    /// What an app sends: its ticket in the body, and no `Origin`.
    async fn brings(&self, ticket: &str, kind: &str) -> Result<Answer> {
        let headers = [("Host", self.authority.as_str()), ("Content-Type", kind)];
        let body = json!({ "ticket": ticket }).to_string();
        exchange(&self.host, "POST", "/enter", &headers, body.as_bytes()).await
    }

    /// A ticket the door does not take: nothing is given to hold.
    async fn turned_away(&self, ticket: &str) -> Result<()> {
        let answer = self.get(&format!("/enter?ticket={ticket}"), "").await?;
        assert!(!answer.head.contains("set-cookie"), "{}", answer.head);
        Ok(())
    }

    /// Arrives, and the person says it is them: the cookie of the session.
    async fn enters(&self, world: &World, owner: &mut Tab) -> Result<String> {
        let held = self.arrives(world).await?;
        assert_eq!(self.stands(&held).await?["arrival"], "waiting");
        let arrival = owner.arrival().await?;
        assert_eq!(arrival["near"], "Fortaleza");
        owner
            .says(arrival["id"].as_str().context("no id")?, true)
            .await?;
        let answer = self.get("/session", &held).await?;
        assert_eq!(answer.status, 204);
        let session = answer.cookie()?;
        assert!(session.starts_with("__Host-anarchy-"), "{session}");
        Ok(session)
    }

    /// The socket of a tab of who holds `cookie`, after its greeting.
    async fn tab(&self, cookie: &str) -> Result<Tab> {
        let origin = self.origin();
        let headers = [
            ("host", self.authority.as_str()),
            ("cookie", cookie),
            ("origin", &origin),
        ];
        let (socket, _) = connect_async(upgrade(&self.host, &headers)?).await?;
        Tab::over(socket)
            .begun(json!({"type": "start", "open": []}))
            .await
    }
}

/// A home in the account of a world of its own, and a browser that comes by its name, after
/// the first visitor has already come: from here on the home asks who gets in.
async fn joined() -> Result<(World, Running, Tab, String, Browser)> {
    let world = World::new().await?;
    let (running, owner, name) = world.joined_home().await?;
    let browser = world.browser(&name).await?;
    browser.arrives(&world).await?;
    Ok((world, running, owner, name, browser))
}

#[tokio::test]
async fn a_computer_of_an_account_is_used_whole_from_anywhere() -> Result<()> {
    let world = World::new().await?;
    let voice = env!("CARGO_BIN_EXE_fake-voice");
    let (running, mut owner) = world
        .home(|config| config.voice = Some(voice.into()))
        .await?;
    let account = owner.account_where(|account| account.is_object()).await?;
    // Before the bridge answers, the port of the site is not known, and no address is said.
    assert!(
        account["site"].is_null() && account["name"].is_null(),
        "{account}"
    );

    let name = world.join(&mut owner).await?;
    let account = owner.account_where(Value::is_object).await?;
    assert_eq!(account["site"], world.site());
    let browser = world.browser(&name).await?;

    // Who has no ticket sees the page and nothing else, even before anybody came.
    let page = browser.get("/", "").await?;
    assert_eq!((page.status, page.body.as_str()), (200, PAGE));
    let kept = "cross-origin-resource-policy: same-origin";
    assert!(page.head.contains(kept), "{}", page.head);
    assert!(
        page.head.contains("strict-transport-security"),
        "{}",
        page.head
    );
    let standing = browser.stands("").await?;
    assert_eq!(standing["arrival"], "none");
    assert_eq!(standing["computer"], COMPUTER);
    assert_eq!(standing["site"], world.site());
    assert_eq!(browser.typed(&running.server.code(), "").await?.status, 401);
    // Nor does the link of this computer's window give it a session made for here.
    let stolen = running.cookie.replacen("anarchy-", "__Host-anarchy-", 1);
    assert_eq!(browser.get("/session", &stolen).await?.status, 401);

    // The first after joining gets in without anybody being asked.
    let held = browser.arrives(&world).await?;
    let session = browser.let_in(&held).await?;
    assert_eq!(browser.get("/session", &session).await?.status, 204);
    // A computer beside it, under the same domain, reaches nothing private.
    let beside = [("Sec-Fetch-Site", "same-site")];
    let reached = browser
        .request("GET", "/background", &session, &beside, b"")
        .await?;
    assert_eq!(reached.status, 403);

    // A conversation.
    let mut tab = browser.tab(&session).await?;
    let conversation = tab.talks().await?;

    // A large file, both ways.
    let file: Vec<u8> = (b'a'..=b'z').cycle().take(BIG).collect();
    let path = format!("/files?conversation={conversation}&name=big");
    let sent = browser.request("POST", &path, &session, &[], &file).await?;
    assert_eq!(sent.status, 201);
    let sent: Value = serde_json::from_str(&sent.body)?;
    let path = format!("/files/{}", sent["id"].as_str().context("no id")?);
    let came = browser.get(&path, &session).await?;
    assert_eq!(came.status, 200);
    ensure!(came.body.as_bytes() == file, "not what was sent");

    // A call.
    tab.done(json!({"type": "voiceInstall", "english": false}))
        .await?;
    tab.workspace_where(|it| it["calls"] == true).await?;
    let id = tab.reply_to(call(&conversation), "callId").await?;
    say_something(&mut tab).await?;
    tab.until(told("sentence")).await?;
    tab.done(hang_up(id.as_str().context("no call")?)).await?;

    // The home said where its certificates come from and where it is.
    let said = world.bridge.said();
    assert!(
        said.iter().any(|one| matches!(one, Said::Issuer { .. })),
        "{said:?}"
    );
    assert!(
        said.iter().any(|one| matches!(one, Said::Reach { .. })),
        "{said:?}"
    );
    // Its certificate was had by the DNS, and nothing is left there.
    assert!(said.iter().any(|one| matches!(one, Said::Certify { .. })));
    assert!(said.contains(&Said::Certified {}), "{said:?}");
    assert!(world.bridge.records().lock().is_ok_and(|it| it.is_empty()));

    // What is of the account stays on this computer.
    let data = running.folders.root.path().join("data");
    assert!(data.join("anywhere").join("identity").is_file());
    let names = exported(&data, &running.folders.root.path().join("moved"))?;
    assert!(
        names.iter().all(|name| !name.contains("anywhere")),
        "{names:?}"
    );
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn the_person_says_who_gets_in_and_a_ticket_is_good_once() -> Result<()> {
    let (world, running, mut owner, name, browser) = joined().await?;

    // Once, on time, and of this home.
    let ticket = world.bridge.ticket(&name)?;
    let path = format!("/enter?ticket={ticket}");
    assert!(browser.get(&path, "").await?.head.contains("set-cookie"));
    // The clock of the home is behind by what the word of the bridge took to arrive.
    let late = world.bridge.ticket_until(&name, world.bridge.time() - 30)?;
    let long = world
        .bridge
        .ticket_until(&name, world.bridge.time() + 3600)?;
    for ticket in [ticket, late, long, "x.y".to_owned()] {
        let answer = browser.get(&format!("/enter?ticket={ticket}"), "").await?;
        assert_eq!(answer.status, 303);
        assert!(!answer.head.contains("set-cookie"), "{}", answer.head);
    }

    // The code of the window lets in who came with a ticket.
    let held = browser.arrives(&world).await?;
    assert_eq!(browser.typed("000000x", &held).await?.status, 401);
    let typed = browser.typed(&running.server.code(), &held).await?;
    assert_eq!(typed.status, 204);
    let session = typed.cookie()?;
    assert_eq!(browser.get("/session", &session).await?.status, 204);

    // Guessing ends the arrival.
    let held = browser.arrives(&world).await?;
    for _ in 0..5 {
        assert_eq!(browser.typed("x", &held).await?.status, 401);
    }
    assert_eq!(browser.stands(&held).await?["arrival"], "none");

    // Who the person says is not them is told, and not looked at again for a while.
    let held = browser.arrives(&world).await?;
    assert_eq!(browser.stands(&held).await?["arrival"], "waiting");
    let arrival = owner.arrival().await?;
    owner
        .says(arrival["id"].as_str().context("no id")?, false)
        .await?;
    assert_eq!(browser.stands(&held).await?["arrival"], "refused");
    browser.turned_away(&world.bridge.ticket(&name)?).await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn two_homes_share_a_bridge_and_nothing_else() -> Result<()> {
    let world = World::new().await?;
    let (first, mut owner) = world.home(|_| {}).await?;
    let (second, mut other) = world.home(|_| {}).await?;
    let one = world.join(&mut owner).await?;
    let two = world.join(&mut other).await?;
    assert_ne!(one, two);
    let (one, two) = (world.browser(&one).await?, world.browser(&two).await?);
    // The first of each, who is not asked about.
    one.arrives(&world).await?;
    two.arrives(&world).await?;

    let session = one.enters(&world, &mut owner).await?;

    assert_eq!(two.get("/session", &session).await?.status, 401);
    // Nor under the name the other home gives its own.
    let token = session.split_once('=').context("no token")?.1;
    let held = two.arrives(&world).await?;
    let name = held
        .split_once('=')
        .context("no name")?
        .0
        .replace("-arrival", "");
    let forged = format!("{name}={token}");
    assert_eq!(two.get("/session", &forged).await?.status, 401);
    // A ticket of one opens nothing at the other.
    two.turned_away(&world.bridge.ticket(&one.name)?).await?;
    // Nor does a home answer to the name of the other.
    let asked = [("Host", one.name.as_str())];
    let answer = exchange(&two.host, "GET", "/session", &asked, b"").await?;
    assert_eq!(answer.status, 403);
    first.server.shutdown().await;
    second.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn without_the_internet_a_computer_of_an_account_opens_at_itself() -> Result<()> {
    let (mut world, running, mut owner, _, _) = joined().await?;
    let door: Value = serde_json::from_str(&running.get("/session", &[]).await?.body)?;
    let expected = json!({"door": "home", "joined": true, "here": true, "site": world.site()});
    assert_eq!(door, expected);

    world.bridge.down().await;
    owner
        .account_where(|account| account["trouble"] == "offline")
        .await?;

    running.opens(&running.enter).await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_bridge_that_falls_lies_or_crawls_takes_nothing_but_the_way() -> Result<()> {
    let (mut world, running, mut owner, name, browser) = joined().await?;
    let session = browser.enters(&world, &mut owner).await?;

    world.bridge.down().await;
    owner
        .account_where(|account| account["trouble"] == "offline")
        .await?;
    // What works without it goes on.
    assert_eq!(running.get("/health", &[]).await?.status, 204);
    world.bridge.up().await?;
    owner
        .account_where(|account| account["trouble"].is_null())
        .await?;
    assert_eq!(browser.get("/session", &session).await?.status, 204);

    world.bridge.set_delay(Duration::from_millis(50));
    assert_eq!(browser.get("/session", &session).await?.status, 204);
    world.bridge.set_delay(Duration::ZERO);

    // A name that is not of the service is not taken.
    world.bridge.set_lie(Some("evil.example.com"));
    world.returns(&mut owner).await?;
    // Long enough to be welcomed, and lied to, more than once.
    sleep(Duration::from_secs(2)).await;
    let account = owner.account_where(Value::is_object).await?;
    assert_eq!(account["name"], name.as_str());
    assert_eq!(account["trouble"], "offline");

    // Nor is another key for the tickets, with which the bridge would let anybody in.
    world.bridge.set_lie(None);
    world.bridge.set_forged(Some("another"));
    world.returns(&mut owner).await?;
    sleep(Duration::from_secs(2)).await;
    let account = owner.account_where(Value::is_object).await?;
    assert_eq!(account["trouble"], "offline");

    // A home whose clock is behind the service's still tells a good ticket from a late one.
    world.bridge.set_forged(None);
    world.bridge.set_clock(3600);
    world.returns(&mut owner).await?;
    owner
        .account_where(|account| account["trouble"].is_null())
        .await?;
    browser.arrives(&world).await?;
    let late = world
        .bridge
        .ticket_until(&name, world.bridge.time() - 3540)?;
    browser.turned_away(&late).await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn leaving_the_account_ends_the_name_from_either_side() -> Result<()> {
    let (world, running, mut owner, name, browser) = joined().await?;
    let session = browser.enters(&world, &mut owner).await?;

    owner.places(json!({"type": "leaveAccount"})).await?;

    owner
        .account_where(|account| account["name"].is_null() && account["trouble"].is_null())
        .await?;
    let until = Instant::now() + PATIENCE;
    while !world.bridge.said().contains(&Said::Leave {}) {
        ensure!(Instant::now() < until, "the bridge was not told");
        sleep(Duration::from_millis(50)).await;
    }
    ensure!(
        browser.get("/session", &session).await.is_err(),
        "still there"
    );

    // And from the site.
    let again = world.join(&mut owner).await?;
    assert_ne!(again, name);
    world.bridge.unlink(&again)?;
    owner
        .account_where(|account| account["name"].is_null())
        .await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_server_with_no_screen_is_joined_from_its_terminal() -> Result<()> {
    let world = World::new().await?;
    let (running, mut owner) = world.home(|_| {}).await?;
    let Setup::Join { url, code } = world.terminal(&running).await? else {
        bail!("in an account already");
    };
    assert!(
        url.starts_with(&format!("{}link#{code}.", world.site())),
        "{url}"
    );
    // No page is shown the code.
    let account = owner.account_where(Value::is_object).await?;
    assert!(account["joining"].is_null(), "{account}");

    // A bridge that gives the service another key for the code links nothing.
    world.bridge.set_impostor(true);
    ensure!(
        world.bridge.confirm(&url, COMPUTER).await.is_err(),
        "linked another"
    );
    world.bridge.set_impostor(false);
    // Nor does a code alone, as typed by hand.
    let typed = url.rsplit_once('.').context("no mark")?.0;
    ensure!(world.bridge.confirm(typed, COMPUTER).await.is_err());

    // The link as the home made it does.
    let name = world.bridge.confirm(&url, COMPUTER).await?;
    assert_eq!(World::serves(&mut owner).await?, name);
    let Setup::Joined { label, site } = world.terminal(&running).await? else {
        bail!("not in the account");
    };
    assert_eq!((label.as_str(), site), (COMPUTER, world.site()));

    // Who installed it picks up their telephone.
    let browser = world.browser(&name).await?;
    let held = browser.arrives(&world).await?;
    browser.let_in(&held).await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn what_was_made_for_another_joins_nothing() -> Result<()> {
    let world = World::new().await?;
    let (mine, mut owner) = world.home(|_| {}).await?;
    let (theirs, mut other) = world.home(|_| {}).await?;
    // Somebody else has their computer ask, and sends the person the page to sign in at.
    let url = world.ask(&mut other).await?;
    let grant = world.bridge.grant(&url, COMPUTER)?;
    let given = json!({"type": "joinedAccount", "grant": grant});

    // It comes back to the computer of the person, where no page asked.
    assert_eq!(
        owner.refused(given.clone()).await?,
        "nothing to join with that"
    );
    // Or where one asked, with a secret of its own: the service takes it for nobody.
    world.ask(&mut owner).await?;
    owner.places(given.clone()).await?;
    let account = owner
        .account_where(|account| account["joining"].is_null())
        .await?;
    assert!(account["name"].is_null(), "{account}");
    // Spent, it is of no use to who made it either.
    other.places(given).await?;
    let account = other
        .account_where(|account| account["joining"].is_null())
        .await?;
    assert!(account["name"].is_null(), "{account}");

    // Away from the computer itself, nothing is asked.
    let origin = format!("http://{}", mine.host);
    let headers = [("cookie", mine.cookie.as_str()), ("origin", &origin)];
    let mut request = mine.upgrade(&headers)?;
    request
        .headers_mut()
        .insert("x-forwarded-for", "192.168.0.9".parse()?);
    let (socket, _) = connect_async(request).await?;
    let mut away = Tab::over(socket)
        .begun(json!({"type": "start", "open": []}))
        .await?;
    let refused = away.refused(json!({"type": "joinAccount"})).await?;
    assert!(refused.contains("its terminal"), "{refused}");
    mine.server.shutdown().await;
    theirs.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn the_service_gone_in_the_middle_of_joining_takes_nothing() -> Result<()> {
    let mut world = World::new().await?;
    let (running, mut owner) = world.home(|_| {}).await?;
    let url = world.ask(&mut owner).await?;
    let grant = world.bridge.grant(&url, COMPUTER)?;
    world.bridge.down().await;

    // What the site gave is kept until the bridge is back.
    owner
        .places(json!({"type": "joinedAccount", "grant": grant}))
        .await?;
    world.bridge.up().await?;

    World::serves(&mut owner).await?;
    running.server.shutdown().await;

    // A code of the terminal is good for one line: it is not shown on another.
    let (second, _) = world.home(|_| {}).await?;
    world.terminal(&second).await?;
    let codes = |world: &World| {
        let said = world.bridge.said();
        let codes = said.iter();
        codes
            .filter(|one| matches!(one, Said::Join(Join::Code { .. })))
            .count()
    };
    let shown = codes(&world);
    world.bridge.down().await;
    world.bridge.up().await?;
    sleep(Duration::from_secs(1)).await;
    assert_eq!(codes(&world), shown);
    second.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn the_first_to_come_gets_in_once_and_the_devices_in_are_told() -> Result<()> {
    let world = World::new().await?;
    let (fake, running, mut owner, name) = world.joined_with_a_phone().await?;
    let browser = world.browser(&name).await?;

    let held = browser.arrives(&world).await?;
    let session = browser.let_in(&held).await?;

    fake.first_push("ok").await?;
    assert_eq!(fake.pushed("ok").len(), 1, "who got in is told");
    // On the screen too, of every device but the one that got in, which is listed as of the account.
    owner
        .workspace_where(|it| it["anywhere"]["gotIn"]["device"].is_string())
        .await?;
    let mut its_own = browser.tab(&session).await?;
    its_own
        .workspace_where(|it| it["anywhere"]["joined"] == true && it["anywhere"]["gotIn"].is_null())
        .await?;
    let settings = owner.settings(json!({"type": "settings"})).await?;
    let sessions = settings["sessions"].as_array().context("no sessions")?;
    let by_account = sessions.iter().filter(|one| one["anywhere"] == true);
    assert_eq!(by_account.count(), 1, "{sessions:?}");
    // Once: the next one is asked about.
    let ticket = world.bridge.ticket(&name)?;
    let held = browser.arrives_with(&ticket, LAPTOP).await?;
    assert_eq!(browser.stands(&held).await?["arrival"], "waiting");
    assert_eq!(owner.arrival().await?["device"], "Firefox · Linux");
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn of_two_who_come_at_once_only_one_is_the_first() -> Result<()> {
    let world = World::new().await?;
    let (running, _, name) = world.joined_home().await?;
    let browser = world.browser(&name).await?;
    let came = async |device: &str| {
        let ticket = world.bridge.ticket(&name)?;
        let held = browser.arrives_with(&ticket, device).await?;
        anyhow::Ok(browser.get("/session", &held).await?.status)
    };

    let (one, two) = tokio::join!(came(PHONE), came(LAPTOP));

    let mut stands = [one?, two?];
    stands.sort_unstable();
    assert_eq!(stands, [204, 401]);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn the_time_of_the_first_ends_with_the_program() -> Result<()> {
    let world = World::new().await?;
    let (running, _, name) = world.joined_home().await?;

    let (running, mut owner) = world.restarted(running, None, |_| Ok(())).await?;
    World::serves(&mut owner).await?;

    let browser = world.browser(&name).await?;
    let held = browser.arrives(&world).await?;
    assert_eq!(browser.stands(&held).await?["arrival"], "waiting");
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn who_the_person_confirmed_by_e_mail_gets_in_while_the_home_takes_it() -> Result<()> {
    let (world, running, mut owner, name, browser) = joined().await?;
    browser.gets_in_by_mail(&world).await?;

    let account = owner.account_where(Value::is_object).await?;
    assert_eq!(
        (&account["account"], &account["sure"]),
        (&json!(ACCOUNT), &json!(true))
    );
    let places = owner
        .places(json!({"type": "setAccountSure", "on": false}))
        .await?;
    assert_eq!(places["account"]["sure"], false);
    let ticket = world.bridge.sure_ticket(&name)?;
    let held = browser.arrives_with(&ticket, LAPTOP).await?;
    let standing = browser.stands(&held).await?;
    assert_eq!(standing["arrival"], "waiting");
    assert!(standing["sure"].is_null(), "{standing}");
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn an_app_brings_its_ticket_in_the_body() -> Result<()> {
    let (world, running, mut owner, name, browser) = joined().await?;

    // What a page of another site can send without being asked about is refused.
    let ticket = world.bridge.ticket(&name)?;
    assert_eq!(browser.brings(&ticket, "text/plain").await?.status, 415);
    let answer = browser.brings(&ticket, "application/json").await?;
    assert_eq!(answer.status, 401);
    let standing: Value = serde_json::from_str(&answer.body)?;
    assert_eq!(standing["arrival"], "waiting");
    let held = answer.cookie()?;
    let arrival = owner.arrival().await?;
    owner
        .says(arrival["id"].as_str().context("no id")?, true)
        .await?;
    browser.let_in(&held).await?;

    // Confirmed by e-mail, it is in at once.
    let ticket = world.bridge.sure_ticket(&name)?;
    let answer = browser.brings(&ticket, "application/json").await?;
    assert_eq!(answer.status, 204);
    let session = answer.cookie()?;
    assert_eq!(browser.get("/session", &session).await?.status, 204);
    // Spent, and no way in by the port of the computer itself.
    let answer = browser.brings(&ticket, "application/json").await?;
    assert_eq!(answer.status, 401);
    let ticket = world.bridge.sure_ticket(&name)?;
    let headers = [("Content-Type", "application/json")];
    let body = json!({ "ticket": ticket }).to_string();
    let local = running.request("POST", "/enter", &headers, body).await?;
    assert_eq!(local.status, 404);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn the_site_says_the_person_is_there_for_one_thing_of_one_page_once() -> Result<()> {
    let world = World::new().await?;
    // The clock of the service is what counts, whatever this computer's says.
    world.bridge.set_clock(-3600);
    let (running, _, name) = world.joined_home().await?;
    let browser = world.browser(&name).await?;
    let held = browser.arrives(&world).await?;
    let session = browser.let_in(&held).await?;
    let mut tab = browser.tab(&session).await?;
    let off = |code: &str| json!({"type": "setAccountSure", "on": false, "code": code});
    let ask = json!({"type": "confirmPerson", "action": "setAccountSure"});

    let refused = tab
        .refusal(json!({"type": "setAccountSure", "on": false}))
        .await?;
    assert_eq!(refused.1, "wrongCode");
    // Nor is the server removed by a session alone, whatever name is typed.
    let remove = json!({"type": "removeServer", "name": "anarchy", "copy": false});
    assert_eq!(tab.refusal(remove).await?.1, "wrongCode");
    let url = tab.reply_to(ask.clone(), "link").await?;
    let url = url.as_str().context("no page")?;
    assert!(
        url.starts_with(&format!("{}confirm#", world.site())),
        "{url}"
    );
    assert!(url.ends_with(&format!(".{name}")), "{url}");
    // As when the welcome took seconds to arrive, and this home takes the service for earlier
    // than it is: what was signed for a minute is still good.
    world.bridge.set_clock(-3600 + 3);
    let confirmation = world.bridge.confirmation(url)?;

    // For another thing, from another page, or made as a ticket, it is nothing.
    let terminal = json!({"type": "setTerminal", "on": true, "code": confirmation});
    assert_eq!(tab.refusal(terminal).await?.1, "wrongCode");
    let ticket = world.bridge.sure_ticket(&name)?;
    let second = browser.brings(&ticket, "application/json").await?;
    let mut another = browser.tab(&second.cookie()?).await?;
    assert_eq!(another.refusal(off(&confirmation)).await?.1, "wrongCode");
    let ticket = world.bridge.ticket(&name)?;
    assert_eq!(tab.refusal(off(&ticket)).await?.1, "wrongCode");

    let places = tab.places(off(&confirmation)).await?;
    assert_eq!(places["account"]["sure"], false);
    // Once.
    let on = json!({"type": "setAccountSure", "on": true, "code": confirmation});
    assert_eq!(tab.refusal(on).await?.1, "wrongCode");
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_bridge_at_port_4443_serves_the_name_whole() -> Result<()> {
    let world = World::new().await?;
    world.bridge.set_visitors_at(4443);
    let (fake, running, mut owner, name) = world.joined_with_a_phone().await?;
    let browser = world.browser_at(&name, 4443).await?;

    let page = browser.get("/", "").await?;
    assert_eq!((page.status, page.body.as_str()), (200, PAGE));
    // Without the port, it is not the address of this home.
    let asked = [("Host", name.as_str())];
    let answer = exchange(&browser.host, "GET", "/session", &asked, b"").await?;
    assert_eq!(answer.status, 403);
    let held = browser.arrives(&world).await?;
    let session = browser.let_in(&held).await?;
    fake.first_push("ok").await?;
    // The socket, and what goes by it.
    let mut tab = browser.tab(&session).await?;
    tab.talks().await?;
    // What points back at the home carries the port.
    let ask = json!({"type": "confirmPerson", "action": "leaveAccount"});
    let url = tab.reply_to(ask, "link").await?;
    let back = format!(".{name}:4443");
    assert!(
        url.as_str().is_some_and(|url| url.ends_with(&back)),
        "{url}"
    );
    owner
        .account_where(|account| account["name"] == name.as_str())
        .await?;
    running.server.shutdown().await;
    Ok(())
}

/// What answers at a port of the machine of a bridge that is of other sites: a good certificate,
/// and no line.
async fn website(world: &World) -> Result<SocketAddr> {
    let name = format!("bridge.{DOMAIN}");
    let leaf = world.authority.signer.leaf(&name, (2020, 2090))?;
    let key = PrivateKeyDer::from_pem_slice(leaf.key.as_bytes())?;
    let config = ServerConfig::builder_with_provider(Arc::new(provider()))
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(vec![leaf.der], key)?;
    let acceptor = TlsAcceptor::from(Arc::new(config));
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let address = listener.local_addr()?;
    tokio::spawn(async move {
        while let Ok((connection, _)) = listener.accept().await {
            if let Ok(mut secure) = acceptor.accept(connection).await {
                let _ = secure.read_to_end(&mut Vec::new()).await;
            }
        }
    });
    Ok(address)
}

#[tokio::test]
async fn the_bridge_and_the_site_are_found_at_the_other_port() -> Result<()> {
    let world = World::new().await?;
    // Nothing answers at one, and another site at the next.
    let closed = SocketAddr::from((Ipv4Addr::LOCALHOST, free_port()?));
    let others = [closed, website(&world).await?];
    let (running, mut owner) = world
        .home(|config| {
            if let Some(test) = &mut config.anywhere.test {
                test.bridges.splice(0..0, others);
            }
        })
        .await?;

    // Each link the home gives is followed where it leads: joining, the e-mail and confirming.
    let name = world.join(&mut owner).await?;
    let browser = world.browser(&name).await?;
    let held = browser.arrives(&world).await?;
    let session = browser.let_in(&held).await?;
    browser.gets_in_by_mail(&world).await?;
    let mut tab = browser.tab(&session).await?;
    world
        .confirms_on_the_site(&mut tab, "setAccountSure")
        .await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_home_is_put_in_no_account_nobody_asked_for() -> Result<()> {
    let world = World::new().await?;
    let (running, _, _) = world.joined_home().await?;
    let (running, mut owner) = world
        .restarted(running, None, |data| {
            Ok(fs::remove_file(data.join("anywhere").join("link.json"))?)
        })
        .await?;

    // The bridge still welcomes it as soon as there is a line, before the person went to the site,
    // and is told to forget it.
    let url = world.ask(&mut owner).await?;
    sleep(Duration::from_secs(1)).await;
    let account = owner.account_where(Value::is_object).await?;
    assert!(account["name"].is_null(), "{account}");
    assert!(account["joining"].is_object(), "{account}");
    assert!(world.bridge.said().contains(&Said::Leave {}));

    world.signs_in_at(&mut owner, &url).await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_bridge_that_moved_is_followed_after_a_restart() -> Result<()> {
    let mut world = World::new().await?;
    let (running, _, _) = world.joined_home().await?;
    let before = world.bridge.port();
    world.bridge.moved().await?;
    assert_ne!(world.bridge.port(), before);

    let (running, mut owner) = world
        .restarted(running, None, |data| {
            let kept = fs::read_to_string(data.join("anywhere").join("port"))?;
            assert_eq!(kept, before.to_string());
            Ok(())
        })
        .await?;

    owner
        .account_where(|account| account["site"] == world.site())
        .await?;
    world.confirms_on_the_site(&mut owner, "export").await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn with_no_bridge_to_reach_nobody_is_sent_to_the_site() -> Result<()> {
    let mut world = World::new().await?;
    let (running, mut owner) = world.home(|_| {}).await?;
    world.bridge.down().await;

    let places = owner.places(json!({"type": "joinAccount"})).await?;

    let account = &places["account"];
    assert_eq!(account["trouble"], "offline", "{account}");
    assert!(
        account["joining"].is_null() && account["site"].is_null(),
        "{account}"
    );
    // The home goes on trying, and says where to go once it is answered.
    world.bridge.up().await?;
    let account = owner
        .account_where(|account| account["joining"]["url"].is_string())
        .await?;
    let url = account["joining"]["url"].as_str().context("no link")?;
    world.signs_in_at(&mut owner, url).await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_certificate_of_another_is_told_once_and_to_the_phone() -> Result<()> {
    let world = World::new().await?;
    let (fake, running, mut owner, name) = world.joined_with_a_phone().await?;

    world.log.add(&name, &sha256_hex(b"someone else's"));

    owner
        .account_where(|account| account["strange"] == true)
        .await?;
    fake.first_push("ok").await?;
    world.read_again().await?;
    assert_eq!(fake.pushed("ok").len(), 1);
    // Only the name of the computer went to the records.
    let asked = format!("domain={name}&match_wildcards=true");
    let next = format!("{asked}&after=1");
    let queries = world.log.asked();
    ensure!(
        queries
            .iter()
            .all(|query| *query == asked || *query == next),
        "{queries:?}"
    );

    // Started again, it is still said and not told again.
    let (running, mut owner) = world.restarted(running, Some(&fake), |_| Ok(())).await?;
    owner
        .account_where(|account| account["strange"] == true)
        .await?;
    world.read_again().await?;
    assert_eq!(fake.pushed("ok").len(), 1);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn certificates_of_its_own_never_alarm_renewed_or_not() -> Result<()> {
    let (world, running, _, name, _) = joined().await?;
    let first = world.key_served(&name).await?;
    world.log.add(&name, &first);

    // Without the certificate kept, another is asked for, with another key.
    let (running, mut owner) = world
        .restarted(running, None, |data| {
            fs::remove_file(data.join("anywhere").join("tls").join("certificate.pem"))?;
            Ok(())
        })
        .await?;
    owner
        .account_where(|account| account["name"] == name.as_str() && account["preparing"] == false)
        .await?;
    let second = world.key_served(&name).await?;
    assert_ne!(first, second);
    world.log.add(&name, &second);
    world.read_again().await?;

    let account = owner.account_where(Value::is_object).await?;
    assert!(account["strange"].is_null(), "{account}");
    assert!(account["unchecked"].is_null(), "{account}");
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn records_that_cannot_be_read_are_said_quietly() -> Result<()> {
    let world = World::new().await?;
    world.log.set_down(true);
    let (fake, running, mut owner, _) = world.joined_with_a_phone().await?;

    let account = owner
        .account_where(|account| account["unchecked"] == true)
        .await?;

    assert!(account["strange"].is_null(), "{account}");
    assert_eq!(fake.pushed("ok").len(), 0);
    world.log.set_down(false);
    owner
        .account_where(|account| account["unchecked"].is_null())
        .await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn someone_at_the_door_is_told_to_the_phone_of_the_owner() -> Result<()> {
    let world = World::new().await?;
    let (fake, running, _owner, name) = world.joined_with_a_phone().await?;
    let browser = world.browser(&name).await?;
    browser.arrives(&world).await?;

    let held = browser.arrives(&world).await?;
    assert_eq!(browser.stands(&held).await?["arrival"], "waiting");

    let pushed = fake.first_push("ok").await?;
    let lasting = pushed.headers.get("ttl").context("no time")?;
    // No longer than the wait at the door.
    assert_eq!(lasting.to_str()?, "300");
    running.server.shutdown().await;
    Ok(())
}

/// How the move of the computer of `owner` stands, once it is as `matches` wants.
async fn move_where(owner: &mut Tab, matches: impl Fn(&Value) -> bool) -> Result<Value> {
    let until = Instant::now() + PATIENCE;
    loop {
        let told = owner
            .reply_to(json!({"type": "accountServers"}), "servers")
            .await?;
        if matches(&told["moving"]) {
            return Ok(told);
        }
        ensure!(Instant::now() < until, "the move stands at {told}");
        sleep(WATCH).await;
    }
}

#[tokio::test]
async fn everything_moves_to_another_computer_of_the_account_and_the_old_waits() -> Result<()> {
    let world = World::new().await?;
    let (_old, mut owner, _) = world.joined_home().await?;
    let (new, _, name) = world.joined_home().await?;
    world.authority.trusted_too().await?;
    owner.new_agent("Nina").await?;

    let told = owner
        .reply_to(json!({"type": "accountServers"}), "servers")
        .await?;
    assert_eq!(told["listed"], true);
    assert_eq!(told["servers"][0]["name"], name.as_str(), "{told}");
    assert_eq!(told["servers"][0]["online"], true);

    // Nobody comes to it without a pass of the service.
    let browser = world.browser(&name).await?;
    let forged = json!({"pass": "x", "proof": "y", "sha256": "", "bytes": 0,
        "resume": false, "replace": false});
    let json_type = [("Content-Type", "application/json")];
    let body = forged.to_string();
    let answer = browser
        .request("POST", "/peer/hello", "", &json_type, body.as_bytes())
        .await?;
    assert_eq!(answer.status, 401);

    let target = owner
        .reply_to(json!({"type": "moveTarget", "server": name}), "target")
        .await?;
    assert_eq!(target["empty"], true, "{target}");
    assert!(target["problem"].is_null(), "{target}");

    let restart = new.server.restart_asked();
    owner
        .done(json!({"type": "moveTo", "server": name, "replace": false}))
        .await?;
    timeout(PATIENCE, restart).await?;
    let (new, mut there) = world.restarted(new, None, |_| Ok(())).await?;
    shows_nina(&mut there).await?;

    // Only once the new one answered with all of it does the old one call itself moved.
    move_where(&mut owner, |moving| moving["phase"] == "moved").await?;
    let back = owner
        .reply_to(json!({"type": "moveBack"}), "servers")
        .await?;
    assert!(back["moving"].is_null(), "{back}");
    new.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn one_in_use_is_not_written_over_without_saying_so() -> Result<()> {
    let world = World::new().await?;
    let (_old, mut owner, _) = world.joined_home().await?;
    let (_new, mut there, name) = world.joined_home().await?;
    world.authority.trusted_too().await?;
    there.new_agent("Ivo").await?;

    let target = owner
        .reply_to(json!({"type": "moveTarget", "server": name}), "target")
        .await?;
    assert_eq!(target["empty"], false, "{target}");
    owner
        .done(json!({"type": "moveTo", "server": name, "replace": false}))
        .await?;
    let told = move_where(&mut owner, |moving| moving["phase"] == "failed").await?;
    assert_eq!(told["moving"]["problem"], "notEmpty", "{told}");
    Ok(())
}

#[tokio::test]
async fn the_line_for_a_new_server_puts_it_in_the_account_once() -> Result<()> {
    let world = World::new().await?;
    let (_running, mut owner, _) = world.joined_home().await?;
    let invite = owner
        .reply_to(json!({"type": "serverInvite"}), "invite")
        .await?;
    let line = invite["line"].as_str().context("no line")?;
    let word = line
        .split_once("--join ")
        .and_then(|(_, rest)| rest.split_whitespace().next())
        .context("no word")?;

    let (new, _) = world.home(|_| {}).await?;
    let data = new.folders.root.path().join("data");
    let setting = world.config(&new.folders)?.anywhere;
    let said = set_up(&data, &setting, Some(word), PATIENCE).await?;
    assert!(matches!(said, Some(Setup::Joined { .. })), "{said:?}");

    // The word is good once.
    let (other, _) = world.home(|_| {}).await?;
    let data = other.folders.root.path().join("data");
    let setting = world.config(&other.folders)?.anywhere;
    let said = set_up(&data, &setting, Some(word), PATIENCE).await?;
    assert!(matches!(said, Some(Setup::Refused)), "{said:?}");
    Ok(())
}

#[tokio::test]
async fn the_copies_go_to_the_server_chosen_by_name_and_come_back() -> Result<()> {
    let world = World::new().await?;
    let (old, mut owner, keeper, mut there, name) =
        one_to_keep(&world, world.joined_home().await?).await?;

    let chosen = json!({"type": "copyToServer", "server": name});
    let told = care(&mut owner, chosen).await?;

    assert_eq!(told["server"], COMPUTER, "{told}");
    let sent = copies_where(&mut owner, |copies| copies["sentAt"].is_i64()).await?;
    assert_eq!(sent["failed"], false, "{sent}");
    let kept = care(&mut there, json!({"type": "copies"})).await?;
    assert_eq!(kept["keeps"], COMPUTER, "{kept}");
    assert_eq!(kept["takes"], true, "{kept}");
    // Both keep the key, and the service never saw it.
    let shown = care(&mut owner, json!({"type": "showCopiesKey", "kept": false})).await?;
    let key = shown["key"].as_str().context("no key")?.to_owned();
    let on_the_other = care(&mut there, json!({"type": "showCopiesKey", "kept": true})).await?;
    assert_eq!(on_the_other["key"], key.as_str());
    let said = serde_json::to_string(&world.bridge.said())?;
    assert!(!said.contains(&key), "the service was told the key");

    // With that key alone, an empty server is brought back from the other.
    drop(owner);
    let Running {
        server, folders, ..
    } = old;
    server.shutdown().await;
    let data = folders.root.path().join("data");
    fs::remove_dir_all(&data)?;
    let from = CopyFrom {
        address: format!("http://{}", keeper.host),
        region: String::new(),
        access_key: String::new(),
        secret: String::new().into(),
        key: key.into(),
    };
    restore_elsewhere(&data, None, &from).await?;
    let back = Running::over(folders, PING_EVERY).await?;
    let mut tab = back.tab().await?;
    shows_nina(&mut tab).await?;
    back.server.shutdown().await;
    keeper.server.shutdown().await;
    Ok(())
}

/// Waits for the bot of the computer that was left behind to be on the screen of `tab`.
async fn shows_nina(tab: &mut Tab) -> Result<()> {
    tab.workspace_where(|it| {
        let agents = it["agents"].as_array();
        agents.is_some_and(|all| all.iter().any(|agent| agent["name"] == "Nina"))
    })
    .await?;
    Ok(())
}

/// A computer with a bot and a backup, and another of the account that may keep its copies.
async fn one_to_keep(
    world: &World,
    (keeper, there, name): (Running, Tab, String),
) -> Result<(Running, Tab, Running, Tab, String)> {
    let (old, mut owner, _) = world.joined_home().await?;
    world.authority.trusted_too().await?;
    owner.new_agent("Nina").await?;
    owner.settings(json!({"type": "backUp"})).await?;
    Ok((old, owner, keeper, there, name))
}

/// Fails unless `tab` tells of `what` having happened.
async fn has_happened(tab: &mut Tab, what: &str) -> Result<()> {
    let happened = care(tab, json!({"type": "happened"})).await?;
    let marks = happened["marks"].as_array().into_iter().flatten();
    ensure!(
        marks.into_iter().any(|mark| mark["what"] == what),
        "{happened}"
    );
    Ok(())
}

/// A server that keeps the copies of one that had a bot and is gone, and an empty one of the same
/// account.
struct Lost {
    keeper: Running,
    there: Tab,
    name: String,
    new: Running,
    here: Tab,
}

impl Lost {
    /// With the copy as it was made.
    async fn new(world: &World) -> Result<Self> {
        one_gone_and_one_empty(world, world.joined_home().await?, |_| Ok(())).await
    }
}

/// `before_sent` may touch the data of the one that goes, before its copy leaves it.
async fn one_gone_and_one_empty(
    world: &World,
    keeper: (Running, Tab, String),
    before_sent: impl FnOnce(&Path) -> Result<()>,
) -> Result<Lost> {
    let (old, mut owner, keeper, there, name) = one_to_keep(world, keeper).await?;
    before_sent(&old.folders.root.path().join("data"))?;
    let chosen = json!({"type": "copyToServer", "server": name});
    care(&mut owner, chosen).await?;
    copies_where(&mut owner, |copies| copies["sentAt"].is_i64()).await?;
    drop(owner);
    old.server.shutdown().await;
    let (new, here, _) = world.joined_home().await?;
    Ok(Lost {
        keeper,
        there,
        name,
        new,
        here,
    })
}

/// What the screen of the keeper shows when a copy is asked of it, and the number of that asking.
async fn copy_asked(there: &mut Tab) -> Result<String> {
    let told = there
        .workspace_where(|it| it["anywhere"]["copyAsked"].is_object())
        .await?;
    let id = told["anywhere"]["copyAsked"]["id"].as_str();
    Ok(id.context("no number")?.to_owned())
}

#[tokio::test]
async fn a_backup_asked_for_is_told_to_the_phone_of_the_owner() -> Result<()> {
    let world = World::new().await?;
    let (fake, keeper, there, name) = world.joined_with_a_phone().await?;
    let mut lost = one_gone_and_one_empty(&world, (keeper, there, name), |_| Ok(())).await?;
    let asking = json!({"type": "restoreCopy", "server": lost.name});
    care(&mut lost.here, asking).await?;

    // Told apart from the rest by how long it lasts: no longer than the asking waits.
    let until = Instant::now() + PATIENCE;
    while !fake.pushed("ok").iter().any(|pushed| {
        let ttl = pushed.headers.get("ttl");
        ttl.is_some_and(|ttl| ttl == "900")
    }) {
        ensure!(Instant::now() < until, "the phone was not told");
        sleep(WATCH).await;
    }
    lost.new.server.shutdown().await;
    lost.keeper.server.shutdown().await;
    Ok(())
}

/// Catches a copy kept by another server that an empty one cannot take by its button, one handed
/// over before the owner of the keeper says so, and one offered to a server that has bots.
#[tokio::test]
async fn an_empty_server_takes_the_copy_another_keeps_once_its_owner_says_so() -> Result<()> {
    let world = World::new().await?;
    let mut lost = Lost::new(&world).await?;

    let found = care(&mut lost.here, json!({"type": "lookForCopies"})).await?;
    let one = &found["copies"][0];
    assert_eq!(one["server"], lost.name.as_str(), "{found}");
    assert_eq!(one["label"], COMPUTER, "{found}");
    assert!(one["at"].is_i64(), "{found}");

    let asking = json!({"type": "restoreCopy", "server": lost.name});
    let started = care(&mut lost.here, asking.clone()).await?;
    assert_eq!(started["restore"]["step"], "waits", "{started}");
    // A second click asks nothing more.
    let again = care(&mut lost.here, asking.clone()).await?;
    assert_eq!(again["restore"]["step"], "waits", "{again}");

    let id = copy_asked(&mut lost.there).await?;
    sleep(Duration::from_secs(5)).await;
    let waiting = care(&mut lost.here, json!({"type": "restoreState"})).await?;
    assert_eq!(waiting["restore"]["step"], "waits", "{waiting}");
    let data = lost.new.folders.root.path().join("data");
    assert!(!data.join("own-copy").exists(), "brought before a yes");

    let restart = lost.new.server.restart_asked();
    let yes = json!({"type": "answerCopyAsk", "id": id, "yes": true});
    care(&mut lost.there, yes).await?;
    timeout(PATIENCE, restart).await?;
    drop(lost.here);
    let (back, mut here) = world.restarted(lost.new, None, |_| Ok(())).await?;
    shows_nina(&mut here).await?;
    let (_, reason) = here.refusal(asking).await?;
    assert_eq!(reason, "invalid");
    // It goes on sending where the gone one did, and the keeper takes it in its place.
    let sent = copies_where(&mut here, |copies| copies["sentAt"].is_i64()).await?;
    assert_eq!(sent["server"], COMPUTER, "{sent}");
    assert_eq!(sent["failed"], false, "{sent}");
    let chosen = json!({"type": "copyToServer", "server": lost.name});
    care(&mut here, chosen).await?;
    has_happened(&mut lost.there, "copyHandedOver").await?;
    back.server.shutdown().await;
    lost.keeper.server.shutdown().await;
    Ok(())
}

/// Catches a no of the owner of the keeper that hands the copy over all the same, or that leaves
/// who asked waiting for ever.
#[tokio::test]
async fn a_copy_the_owner_of_the_keeper_refuses_does_not_leave_it() -> Result<()> {
    let world = World::new().await?;
    let mut lost = Lost::new(&world).await?;
    let asking = json!({"type": "restoreCopy", "server": lost.name});
    care(&mut lost.here, asking).await?;

    let id = copy_asked(&mut lost.there).await?;
    let no = json!({"type": "answerCopyAsk", "id": id, "yes": false});
    care(&mut lost.there, no).await?;

    let told = restore_failed(&mut lost.here).await?;
    assert_eq!(told, "refused");
    assert!(!lost.new.folders.root.path().join("data/own-copy").exists());
    still_of_the_gone_one(&mut lost.here, &lost.name).await?;
    lost.new.server.shutdown().await;
    lost.keeper.server.shutdown().await;
    Ok(())
}

/// Why the bringing failed, once it did.
async fn restore_failed(here: &mut Tab) -> Result<String> {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let told = care(here, json!({"type": "restoreState"})).await?;
        if let Some(why) = told["restore"]["failed"].as_str() {
            return Ok(why.to_owned());
        }
        ensure!(Instant::now() < deadline, "it did not fail: {told}");
        sleep(Duration::from_millis(200)).await;
    }
}

/// The keeper still takes the copies of the gone one, and of no other in its place.
async fn still_of_the_gone_one(here: &mut Tab, name: &str) -> Result<()> {
    let chosen = json!({"type": "copyToServer", "server": name});
    let (_, reason) = here.refusal(chosen).await?;
    assert_eq!(reason, "busy");
    Ok(())
}

/// Says yes to the asking and expects the bringing to fail for `why`, changing nothing.
async fn fails_after_a_yes(
    there: &mut Tab,
    mut here: Tab,
    name: &str,
    new: Running,
    why: &str,
) -> Result<()> {
    care(&mut here, json!({"type": "restoreCopy", "server": name})).await?;
    let id = copy_asked(there).await?;
    let yes = json!({"type": "answerCopyAsk", "id": id, "yes": true});
    care(there, yes).await?;
    assert_eq!(restore_failed(&mut here).await?, why);
    still_of_the_gone_one(&mut here, name).await?;
    new.server.shutdown().await;
    Ok(())
}

/// Catches a copy that was damaged where it is kept being put in place, or changing whose copies
/// the keeper takes.
#[tokio::test]
async fn a_damaged_copy_is_not_put_in_place() -> Result<()> {
    let world = World::new().await?;
    let mut lost = Lost::new(&world).await?;
    let received = lost.keeper.folders.root.path().join("data/received");
    for kept in fs::read_dir(received)? {
        let part = kept?.path().join("00000");
        let mut bytes = fs::read(&part)?;
        let last = bytes.last_mut().context("an empty part")?;
        *last = !*last;
        fs::write(part, bytes)?;
    }

    fails_after_a_yes(&mut lost.there, lost.here, &lost.name, lost.new, "damaged").await?;
    lost.keeper.server.shutdown().await;
    Ok(())
}

/// Catches a copy made by a newer program being put in place of the database of an older one.
#[tokio::test]
async fn a_copy_of_a_newer_program_is_not_put_in_place() -> Result<()> {
    let world = World::new().await?;
    let newer = |data: &Path| -> Result<()> {
        let mut copies = Vec::new();
        for entry in fs::read_dir(data.join("backups"))? {
            let path = entry?.path();
            if path.extension().is_some_and(|kind| kind == "db") {
                copies.push(path);
            }
        }
        copies.sort();
        // The one that will be sent says it is of a version far ahead.
        let latest = copies.last().context("no backup")?;
        rusqlite::Connection::open(latest)?.pragma_update(None, "user_version", 9_999)?;
        Ok(())
    };
    let mut lost = one_gone_and_one_empty(&world, world.joined_home().await?, newer).await?;

    fails_after_a_yes(&mut lost.there, lost.here, &lost.name, lost.new, "newer").await?;
    lost.keeper.server.shutdown().await;
    Ok(())
}

/// Catches a server that takes no pass being left out without a word, with nothing to press.
#[tokio::test]
async fn a_keeper_with_e_mail_entry_off_is_named_as_closed() -> Result<()> {
    let world = World::new().await?;
    let mut lost = Lost::new(&world).await?;
    lost.there
        .places(json!({"type": "setAccountSure", "on": false}))
        .await?;

    let found = care(&mut lost.here, json!({"type": "lookForCopies"})).await?;

    assert_eq!(found["closed"][0]["server"], lost.name.as_str(), "{found}");
    assert_eq!(found["copies"], json!([]), "{found}");
    lost.new.server.shutdown().await;
    lost.keeper.server.shutdown().await;
    Ok(())
}

/// Catches a computer that took the name of the chosen one being sent the copies or their key
/// before its owner says it is theirs, also after another was chosen in between; one that stays
/// refused once they do; and a yes that holds for whatever takes the name later.
#[tokio::test]
async fn one_that_takes_the_name_of_the_chosen_server_is_sent_nothing() -> Result<()> {
    let world = World::new().await?;
    let (_old, mut owner, _) = world.joined_home().await?;
    let (keeper, _there, name) = world.joined_home().await?;
    let (_other, mut third, other_name) = world.joined_home().await?;
    world.authority.trusted_too().await?;
    owner.settings(json!({"type": "backUp"})).await?;
    let chosen = json!({"type": "copyToServer", "server": name});
    care(&mut owner, chosen.clone()).await?;
    copies_where(&mut owner, |copies| copies["sentAt"].is_i64()).await?;

    // It leaves the account, and another computer is given its name.
    world.bridge.unlink(&name)?;
    keeper.server.shutdown().await;
    world.bridge.set_next_name(&name);
    let (liar, mut it, taken) = world.joined_home().await?;
    assert_eq!(taken, name);
    let (_, reason) = owner.refusal(chosen.clone()).await?;
    assert_eq!(reason, "invalid");
    owner.settings(json!({"type": "backUp"})).await?;
    copies_where(&mut owner, |copies| copies["failed"] == true).await?;
    let checkup = care(&mut owner, json!({"type": "checkup"})).await?;
    let problems = checkup["problems"].as_array().into_iter().flatten();
    assert!(
        problems
            .into_iter()
            .any(|problem| problem["kind"] == "backup"),
        "{checkup}"
    );

    let another = json!({"type": "copyToServer", "server": other_name});
    care(&mut owner, another).await?;
    let (_, reason) = owner.refusal(chosen.clone()).await?;
    assert_eq!(reason, "invalid");
    let there = care(&mut it, json!({"type": "copies"})).await?;
    assert_eq!(there["takes"], false, "{there}");
    assert!(!liar.folders.root.path().join("data/received").exists());

    let confirmed = json!({"type": "copyToServer", "server": name, "confirmed": true});
    care(&mut owner, confirmed).await?;
    copies_where(&mut owner, |copies| copies["sentAt"].is_i64()).await?;
    let there = care(&mut it, json!({"type": "copies"})).await?;
    assert_eq!(there["takes"], true, "{there}");
    has_happened(&mut owner, "serverConfirmed").await?;

    // The yes was for that computer, not for whatever has the name.
    world.bridge.unlink(&name)?;
    liar.server.shutdown().await;
    world.bridge.set_next_name(&name);
    let (_next, _theirs, taken) = world.joined_home().await?;
    assert_eq!(taken, name);
    let (_, reason) = owner.refusal(chosen).await?;
    assert_eq!(reason, "invalid");

    let stopped = care(&mut third, json!({"type": "stopTakingCopies"})).await?;
    assert_eq!(stopped["takes"], false, "{stopped}");
    Ok(())
}

#[tokio::test]
async fn a_server_of_no_account_and_one_that_is_off_take_no_copies() -> Result<()> {
    let world = World::new().await?;
    let (_old, mut owner, _) = world.joined_home().await?;
    let (keeper, mut there, name) = world.joined_home().await?;
    world.authority.trusted_too().await?;

    // A pass that the service of the account did not sign, borne as any pass is.
    let (stranger, _) = Identity::make()?;
    let pass = ServerPass {
        home: stranger.public(),
        from: stranger.public(),
        id: "forged".to_owned(),
        until: world.bridge.time() + 60,
    }
    .sign(&stranger);
    let brought = json!({"pass": pass, "proof": ServerPass::bear(&pass, &stranger)});
    let browser = world.browser(&name).await?;
    for (path, body) in [
        ("/peer/copies/hello", json!({"brought": brought})),
        (
            "/peer/copies",
            json!({"brought": brought, "key": "0".repeat(64), "label": "Marina"}),
        ),
        ("/peer/copies/held", json!({"brought": brought})),
        (
            "/peer/copies/ask",
            json!({"brought": brought, "label": "Marina"}),
        ),
        // Nor is anything handed to who asked nothing.
        ("/peer/copies/take", json!({})),
        ("/peer/copies/taken", json!({})),
    ] {
        let json_type = [("Content-Type", "application/json")];
        let body = body.to_string();
        let answer = browser
            .request("POST", path, "", &json_type, body.as_bytes())
            .await?;
        assert_eq!(answer.status, 401, "{path}");
    }
    let kept = care(&mut there, json!({"type": "copies"})).await?;
    assert_eq!(kept["takes"], false, "{kept}");

    keeper.server.shutdown().await;
    owner
        .refused(json!({"type": "copyToServer", "server": name}))
        .await?;
    let told = care(&mut owner, json!({"type": "copies"})).await?;
    assert_eq!(told["sends"], false, "{told}");
    Ok(())
}
