//! Reaching a home from anywhere: an imitated bridge and service of accounts, the authority on
//! this computer (Pebble, named by `PEBBLE`) which checks the names through the bridge, and a
//! browser that comes by the name.

use std::{net::SocketAddr, sync::Arc};

use anarchy_line::Message as Said;
use anarchy_server::{CertificateSource, TestService};
use engine_lab::{FakeAway, FakeLog, bridge::Bridge, sha256_hex};
use tokio::{
    io::copy_bidirectional,
    net::TcpListener,
    process::Child,
    time::{Instant, sleep},
};
use tokio_rustls::rustls::{pki_types::CertificateDer, server::ParsedCertificate};
use tokio_util::sync::{CancellationToken, DropGuard};

use super::{
    calls::{call, hang_up, say_something, told},
    https::{Authority, exported, free_port, greet, trusting},
    notices::subscribe,
    *,
};

const DOMAIN: &str = "lab.test";
const COMPUTER: &str = "Casa";
/// A file that takes many turns of the line.
const BIG: usize = 8 * 1024 * 1024;
/// Between two reads of the public records.
const WATCH: Duration = Duration::from_millis(200);

/// The service of the accounts and what stands around it.
struct World {
    authority: Authority,
    bridge: Bridge,
    log: FakeLog,
    /// What signs the certificates of the names.
    root: CertificateDer<'static>,
    _pebble: Child,
}

impl World {
    async fn new() -> Result<Self> {
        let authority = Authority::new()?;
        let leaf = authority
            .signer
            .leaf(&format!("bridge.{DOMAIN}"), (2020, 2090))?;
        let bridge = Bridge::start(DOMAIN, &leaf.certificate, &leaf.key).await?;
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

    /// A home of its own, in no account yet, and a tab of the person at its computer.
    async fn home(&self, tune: impl FnOnce(&mut Config)) -> Result<(Running, Tab)> {
        let folders = Folders::new()?;
        let mut config = self.config(&folders)?;
        tune(&mut config);
        let running = Running::configured(folders, config).await?;
        let tab = running.tab().await?;
        Ok((running, tab))
    }

    /// A home whose owner is told on a phone, of the push service `fake`.
    async fn home_of_a_phone(&self, fake: &FakeAway) -> Result<(Running, Tab)> {
        let away = fake.origin().to_owned();
        let (running, mut owner) = self.home(|config| config.push_service = Some(away)).await?;
        owner.settings(subscribe(&fake.endpoint("ok"))).await?;
        Ok((running, owner))
    }

    /// The settings of a home over `folders` that reaches what stands around the service.
    fn config(&self, folders: &Folders) -> Result<Config> {
        let CertificateSource::Authority { directory, root } = self.authority.source() else {
            bail!("not an authority");
        };
        let mut config = folders.config(PING_EVERY);
        config.anywhere.test = Some(TestService {
            domain: DOMAIN.to_owned(),
            bridge: SocketAddr::from((Ipv4Addr::LOCALHOST, self.bridge.port())),
            root: root.context("no root")?,
            authority: directory,
            port: free_port()?,
            retry: Duration::from_millis(100),
            log: self.log.address()?,
            watch: WATCH,
        });
        Ok(config)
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

    /// Puts the home in the account and waits until it serves its name.
    async fn join(&self, owner: &mut Tab) -> Result<String> {
        let link = Self::link(owner).await?;
        let name = self.bridge.confirm(&link, COMPUTER).await?;
        owner
            .account_where(|account| {
                account["name"] == name.as_str() && account["preparing"] == false
            })
            .await?;
        Ok(name)
    }

    /// The link a home makes to be put in an account: of its code and the mark of its key.
    async fn link(owner: &mut Tab) -> Result<String> {
        let places = owner.places(json!({"type": "joinAccount"})).await?;
        let joining = &places["account"]["joining"];
        let code = joining["code"].as_str().context("no code")?;
        let url = joining["url"].as_str().context("no link")?;
        let start = format!("https://{DOMAIN}/link#{code}.");
        ensure!(url.starts_with(&start), "{url} has no mark of the key");
        Ok(url.to_owned())
    }

    /// What a browser does to reach `name`: TLS that asks for it, through the bridge.
    async fn browser(&self, name: &str) -> Result<Browser> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let host = listener.local_addr()?.to_string();
        let client = Arc::new(trusting(&self.root)?);
        let (port, asked) = (self.bridge.port(), name.to_owned());
        let stop = CancellationToken::new();
        tokio::spawn(stop.clone().run_until_cancelled_owned(async move {
            while let Ok((mut plain, _)) = listener.accept().await {
                let (client, name) = (Arc::clone(&client), asked.clone());
                tokio::spawn(async move {
                    // Refused, the connection is closed, and the request has no answer.
                    if let Ok(mut secure) = greet(&client, port, &name).await {
                        let _ = copy_bidirectional(&mut plain, &mut secure).await;
                    }
                });
            }
        }));
        Ok(Browser {
            host,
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
    name: String,
    _listening: DropGuard,
}

impl Browser {
    fn origin(&self) -> String {
        format!("https://{}", self.name)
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
            ("Host", self.name.as_str()),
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
        let ticket = world.bridge.ticket(&self.name)?;
        let answer = self.get(&format!("/enter?ticket={ticket}"), "").await?;
        assert_eq!(answer.status, 303);
        let kept = "; httponly; secure; samesite=strict; path=/; max-age=300";
        assert!(answer.head.contains(kept), "{}", answer.head);
        let held = answer.cookie()?;
        assert!(held.starts_with("__Host-anarchy-arrival-"), "{held}");
        Ok(held)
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
            ("host", self.name.as_str()),
            ("cookie", cookie),
            ("origin", &origin),
        ];
        let (socket, _) = connect_async(upgrade(&self.host, &headers)?).await?;
        Tab::over(socket)
            .begun(json!({"type": "start", "open": []}))
            .await
    }
}

/// A home in the account of a world of its own, and a browser that comes by its name.
async fn joined() -> Result<(World, Running, Tab, String, Browser)> {
    let world = World::new().await?;
    let (running, mut owner) = world.home(|_| {}).await?;
    let name = world.join(&mut owner).await?;
    let browser = world.browser(&name).await?;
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
    assert_eq!(account["site"], format!("https://{DOMAIN}/"));
    assert!(account["name"].is_null());

    let name = world.join(&mut owner).await?;
    let browser = world.browser(&name).await?;

    // Who has no ticket sees the page and nothing else.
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
    assert_eq!(browser.typed(&running.server.code(), "").await?.status, 401);
    // Nor does the link of this computer's window give it a session made for here.
    let stolen = running.cookie.replacen("anarchy-", "__Host-anarchy-", 1);
    assert_eq!(browser.get("/session", &stolen).await?.status, 401);

    let session = browser.enters(&world, &mut owner).await?;
    assert_eq!(browser.get("/session", &session).await?.status, 204);
    // A computer beside it, under the same domain, reaches nothing private.
    let beside = [("Sec-Fetch-Site", "same-site")];
    let reached = browser
        .request("GET", "/background", &session, &beside, b"")
        .await?;
    assert_eq!(reached.status, 403);

    // A conversation.
    let mut tab = browser.tab(&session).await?;
    let nina = tab.new_agent("Nina").await?;
    let conversation = new_id();
    let mut view = View::default();
    let said = create(&conversation, &nina, "echo oi");
    tab.converse(&conversation, &mut view, said, 2).await?;
    assert_eq!(view.answer(), Some("oi"));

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
    let late = world.bridge.ticket_until(&name, world.bridge.time() - 1)?;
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

    // A home whose clock is behind the service's still tells a good ticket from a late one.
    world.bridge.set_lie(None);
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
async fn a_bridge_that_gives_another_key_for_the_code_links_nothing() -> Result<()> {
    let world = World::new().await?;
    let (running, mut owner) = world.home(|_| {}).await?;
    let link = World::link(&mut owner).await?;

    world.bridge.set_impostor(true);
    ensure!(
        world.bridge.confirm(&link, COMPUTER).await.is_err(),
        "linked another"
    );
    world.bridge.set_impostor(false);
    // Nor does a code alone, as typed by hand.
    let typed = link.rsplit_once('.').context("no mark")?.0;
    ensure!(world.bridge.confirm(typed, COMPUTER).await.is_err());

    // The link as the home made it does.
    let name = world.bridge.confirm(&link, COMPUTER).await?;
    owner
        .account_where(|account| account["name"] == name.as_str())
        .await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_certificate_of_another_is_told_once_and_to_the_phone() -> Result<()> {
    let world = World::new().await?;
    let fake = FakeAway::start().await?;
    let (running, mut owner) = world.home_of_a_phone(&fake).await?;
    let name = world.join(&mut owner).await?;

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
    let fake = FakeAway::start().await?;
    let (running, mut owner) = world.home_of_a_phone(&fake).await?;
    world.join(&mut owner).await?;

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
    let fake = FakeAway::start().await?;
    let (running, mut owner) = world.home_of_a_phone(&fake).await?;
    let name = world.join(&mut owner).await?;
    let browser = world.browser(&name).await?;

    let held = browser.arrives(&world).await?;
    assert_eq!(browser.stands(&held).await?["arrival"], "waiting");

    let pushed = fake.first_push("ok").await?;
    let lasting = pushed.headers.get("ttl").context("no time")?;
    // No longer than the wait at the door.
    assert_eq!(lasting.to_str()?, "300");
    running.server.shutdown().await;
    Ok(())
}
