//! Going out by the internet of another computer of the account: two homes of one account, the
//! imitated bridge between them, and a real browser for the bot of the one that borrows.

use std::{
    io::Write as _,
    net::SocketAddr,
    sync::{Arc, Mutex, PoisonError},
};

use super::*;
use anarchy_browser::{Reached, Through};
use anarchy_line::{EXPORTER, Event, Identity, Limits, Message, Purpose, Refusal, WAY_ALPN};
use engine_lab::Browser as Watcher;

/// A name only the computer that lends knows how to reach.
const SITE: &str = "site.test";

/// A page that notes what was asked of it.
struct Site {
    at: SocketAddr,
    asked: Arc<Mutex<Vec<String>>>,
    _listening: DropGuard,
}

impl Site {
    async fn start() -> Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let at = listener.local_addr()?;
        let asked = Arc::new(Mutex::new(Vec::new()));
        let noted = Arc::clone(&asked);
        let stop = CancellationToken::new();
        tokio::spawn(stop.clone().run_until_cancelled_owned(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let noted = Arc::clone(&noted);
                tokio::spawn(async move {
                    let mut head = [0; 4096];
                    let read = stream.read(&mut head).await.unwrap_or_default();
                    let head = String::from_utf8_lossy(&head[..read]).into_owned();
                    let Some(path) = head.strip_prefix("GET ") else {
                        return;
                    };
                    let path = path.split(' ').next().unwrap_or_default().to_owned();
                    noted
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push(path);
                    let page = "<title>Site</title><h1>Site</h1>";
                    let answer = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\n\
                         Connection: close\r\n\r\n{page}",
                        page.len()
                    );
                    // The browser may be gone by then.
                    let _ = stream.write_all(answer.as_bytes()).await;
                });
            }
        }));
        Ok(Self {
            at,
            asked,
            _listening: stop.drop_guard(),
        })
    }

    fn was_asked(&self, path: &str) -> bool {
        let asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        asked.iter().any(|one| one == path)
    }
}

/// The home that lends, and the one whose bots go out by it.
struct Two {
    world: World,
    casa: Running,
    owner: Tab,
    casa_name: String,
    server: Running,
    tab: Tab,
    /// The key of the home that lends, as the other has it.
    casa_key: String,
}

impl Two {
    async fn new(tune: impl FnOnce(&mut Lent)) -> Result<Self> {
        let world = World::new().await?;
        let (casa, mut owner) = world
            .home(|config| {
                if let Some(test) = config.anywhere.test.as_mut() {
                    tune(&mut test.lent);
                }
            })
            .await?;
        let casa_name = world.join(&mut owner).await?;
        let chrome = anarchy_browser::find(None).context("this test needs Chrome")?;
        let (server, mut tab) = world.home(|config| config.browser = Some(chrome)).await?;
        world.join(&mut tab).await?;
        owner
            .places(json!({"type": "setLending", "on": true}))
            .await?;
        let account = tab
            .account_where(|account| account["computers"][0]["key"].is_string())
            .await?;
        let casa_key = account["computers"][0]["key"].as_str().context("no key")?;
        let casa_key = casa_key.to_owned();
        Ok(Self {
            world,
            casa,
            owner,
            casa_name,
            server,
            tab,
            casa_key,
        })
    }

    /// Has the browser of the bots go out by the home that lends.
    async fn chooses_home(&mut self) -> Result<()> {
        let home = json!({"key": self.casa_key, "name": COMPUTER, "orHere": false});
        let put = json!({"type": "putBrowserProfile", "id": "first", "name": "",
            "color": "blue", "private": false, "home": home, "agentIds": []});
        self.tab.reply_to(put, "browserProfiles").await?;
        Ok(())
    }

    /// A bot with a browser.
    async fn bot(&mut self, name: &str) -> Result<String> {
        let mut wanted = profile(name, "claude");
        wanted["tools"]["browser"] = true.into();
        let agent = new_id();
        self.tab.done(create_agent(&agent, &wanted)).await?;
        Ok(agent)
    }

    /// Asks the bot to open `path` of the site: the conversation it was asked in.
    async fn asks(&mut self, agent: &str, path: &str) -> Result<String> {
        let conversation = new_id();
        let url = format!("http://{SITE}{path}");
        let open = format!("tool browser_open {}", json!({"url": url}));
        self.tab.done(create(&conversation, agent, &open)).await?;
        Ok(conversation)
    }

    /// The bot opens `path`, allowed by the person: the conversation, once it did what it could.
    async fn visits(&mut self, agent: &str, path: &str) -> Result<String> {
        let conversation = self.asks(agent, path).await?;
        self.allows(1).await?;
        self.ends(&[&conversation]).await?;
        Ok(conversation)
    }

    /// Waits for the turn of each of these conversations to end.
    async fn ends(&mut self, conversations: &[&str]) -> Result<()> {
        let mut left: Vec<&str> = conversations.to_vec();
        while !left.is_empty() {
            let told = self.tab.next().await.context("an opening did not end")?;
            if told["activities"][0]["state"] == "done" {
                left.retain(|one| told["conversationId"] != *one);
            }
        }
        Ok(())
    }

    /// Allows the `count` openings that wait for the person.
    async fn allows(&mut self, count: usize) -> Result<()> {
        let workspace = self
            .tab
            .workspace_where(|it| {
                it["requests"]
                    .as_array()
                    .is_some_and(|all| all.len() == count)
            })
            .await?;
        for request in workspace["requests"].as_array().context("no requests")? {
            let id = request["approval"]["id"].clone();
            self.tab
                .done(json!({"type": "answer", "approvalId": id, "answer": "once"}))
                .await?;
        }
        Ok(())
    }

    /// Waits for the page of the browser of `conversation` to say that nothing goes out.
    async fn says_home_is_gone(&self, conversation: &str) -> Result<()> {
        let watcher = Watcher::open(&self.server.server).await?;
        let mut watching = watcher.watch(conversation).await?;
        watching
            .state(|state| state["homeGone"] == COMPUTER)
            .await
            .context("the page does not say it")?;
        Ok(())
    }

    async fn down(self) {
        self.server.server.shutdown().await;
        self.casa.server.shutdown().await;
    }
}

/// Catches the way not opening, what was used not being kept for the owner, the switch not
/// cutting, and a bot going out by its own server once the home is not lending.
#[tokio::test]
async fn a_bot_goes_out_by_the_home_only_while_it_lends() -> Result<()> {
    let site = Site::start().await?;
    let stand_in = (SITE.to_owned(), site.at);
    let mut two = Two::new(|lent| lent.stand_ins.push(stand_in)).await?;
    two.chooses_home().await?;

    let nina = two.bot("Nina").await?;
    let tobias = two.bot("Tobias").await?;
    // Two bots at once.
    let first = two.asks(&nina, "/one").await?;
    let second = two.asks(&tobias, "/two").await?;
    two.allows(2).await?;
    two.ends(&[&first, &second]).await?;
    ensure!(
        site.was_asked("/one") && site.was_asked("/two"),
        "the site was not reached by home"
    );
    two.owner
        .account_where(|account| {
            let used = &account["lending"]["used"][0];
            used["name"] == COMPUTER && used["bytes"].as_u64().is_some_and(|bytes| bytes > 0)
        })
        .await?;

    two.owner
        .places(json!({"type": "setLending", "on": false}))
        .await?;
    two.tab
        .account_where(|account| account["computers"].is_null())
        .await?;
    let conversation = two.visits(&nina, "/off").await?;
    assert!(!site.was_asked("/off"), "it still went out by home");
    two.says_home_is_gone(&conversation).await?;

    two.owner
        .places(json!({"type": "setLending", "on": true}))
        .await?;
    two.tab
        .account_where(|account| account["computers"][0]["key"].is_string())
        .await?;
    two.visits(&nina, "/again").await?;
    ensure!(site.was_asked("/again"), "turned on again, it is not used");
    // The bridge falls in the middle and comes back.
    two.world.returns(&mut two.owner).await?;
    two.owner
        .account_where(|account| account["trouble"].is_null())
        .await?;
    two.tab
        .account_where(|account| account["trouble"].is_null())
        .await?;
    // The person tries again until it does: nothing is started over.
    let until = Instant::now() + 3 * PATIENCE;
    for attempt in 1.. {
        let path = format!("/back-{attempt}");
        let conversation = two.visits(&nina, &path).await?;
        if site.was_asked(&path) {
            break;
        }
        if Instant::now() > until {
            let lends = two.owner.places(json!({"type": "places"})).await?;
            let borrows = two.tab.places(json!({"type": "places"})).await?;
            let watcher = Watcher::open(&two.server.server).await?;
            let mut watching = watcher.watch(&conversation).await?;
            let page = watching.state(|state| state["url"].is_string()).await?;
            bail!(
                "the way did not come back: lends {}, borrows {}, page {page}",
                lends["account"],
                borrows["account"]
            );
        }
        sleep(Duration::from_millis(500)).await;
    }
    two.down().await;
    Ok(())
}

/// Catches the month of what is lent not ending what is opened.
#[tokio::test]
async fn the_month_of_what_is_lent_has_an_end() -> Result<()> {
    let site = Site::start().await?;
    let stand_in = (SITE.to_owned(), site.at);
    let mut two = Two::new(|lent| {
        lent.stand_ins.push(stand_in);
        lent.bytes_a_month = 1;
    })
    .await?;
    two.chooses_home().await?;
    let nina = two.bot("Nina").await?;
    two.visits(&nina, "/first").await?;
    two.owner
        .account_where(|account| account["lending"]["bytes"].as_u64() >= Some(1))
        .await?;
    let conversation = two.visits(&nina, "/after").await?;
    assert!(!site.was_asked("/after"), "it went past the month");
    two.says_home_is_gone(&conversation).await?;
    two.down().await;
    Ok(())
}

/// Catches another account, or a service that lists no computers, being offered or taken.
#[tokio::test]
async fn only_computers_of_the_same_account_are_offered() -> Result<()> {
    let mut two = Two::new(|_| {}).await?;
    two.world.bridge.move_account(&two.casa_name, 1)?;
    two.tab
        .account_where(|account| account["computers"].is_null())
        .await?;
    two.world.bridge.move_account(&two.casa_name, 0)?;
    two.tab
        .account_where(|account| account["computers"][0]["key"].is_string())
        .await?;

    two.world.bridge.set_lists_nobody(true);
    for tab in [&mut two.tab, &mut two.owner] {
        tab.account_where(|account| account["computers"].is_null() && account["lending"].is_null())
            .await?;
    }
    two.down().await;
    Ok(())
}

/// Catches a computer that is not of the account being let in because it speaks the protocol.
#[tokio::test]
async fn a_stranger_that_speaks_the_protocol_is_refused() -> Result<()> {
    let two = Two::new(|_| {}).await?;
    let socket = TcpStream::connect((Ipv4Addr::LOCALHOST, two.world.bridge.port())).await?;
    let connection = trusting(&two.world.root)?
        .with_alpn(vec![WAY_ALPN.to_vec()])
        .connect(two.casa_name.clone().try_into()?, socket)
        .await?;
    let tls = connection.get_ref().1;
    let session = tls.export_keying_material([0; 32], EXPORTER, None)?;
    let limits = Limits {
        streams: 1,
        window: 64 * 1024,
        ping_every: None,
        silence: PATIENCE,
    };
    let (line, mut events, driving) = anarchy_line::run(connection, limits);
    let driving = tokio::spawn(driving);
    let (stranger, _) = Identity::make()?;
    line.say(&Message::Hello {
        version: anarchy_line::VERSION,
        key: stranger.public(),
        proof: stranger.sign(Purpose::Way, &session),
    });
    let heard = timeout(PATIENCE, events.recv()).await?;
    assert!(
        matches!(
            heard,
            Some(Event::Said(Message::Refused {
                reason: Refusal::Proof
            }))
        ),
        "{heard:?}"
    );
    driving.abort();
    two.down().await;
    Ok(())
}

/// Connections held at once to measure what each side keeps for them.
const HELD: usize = 50;
const OPENED: usize = 200;
const DOWNLOADED: usize = 32 * 1024 * 1024;

/// Answers one byte to `p`, sends a great deal to `d` and keeps who says `h`.
async fn source() -> Result<(SocketAddr, DropGuard)> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let at = listener.local_addr()?;
    let stop = CancellationToken::new();
    tokio::spawn(stop.clone().run_until_cancelled_owned(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            tokio::spawn(async move {
                let sent = match stream.read_u8().await {
                    Ok(b'd') => stream.write_all(&vec![7; DOWNLOADED]).await,
                    Ok(byte) => {
                        let sent = stream.write_u8(byte).await;
                        if byte == b'h' {
                            // Until the other end leaves.
                            let _ = stream.read_u8().await;
                        }
                        sent
                    }
                    Err(error) => Err(error),
                };
                // One that left is not told.
                let _ = sent;
            });
        }
    }));
    Ok((at, stop.drop_guard()))
}

async fn says(stream: &mut Reached, byte: u8) -> Result<()> {
    stream.write_u8(byte).await?;
    ensure!(stream.read_u8().await? == byte, "another answer");
    Ok(())
}

/// Connections opened a second, and megabits a second of one download.
async fn speed<F>(open: impl Fn() -> F) -> Result<(f64, f64)>
where
    F: Future<Output = Result<Reached>>,
{
    let began = Instant::now();
    for _ in 0..OPENED {
        says(&mut open().await?, b'p').await?;
    }
    let opened = OPENED as f64 / began.elapsed().as_secs_f64();
    let mut stream = open().await?;
    let began = Instant::now();
    stream.write_u8(b'd').await?;
    let mut piece = vec![0; 64 * 1024];
    let mut had = 0;
    while had < DOWNLOADED {
        let read = stream.read(&mut piece).await?;
        ensure!(read > 0, "it ended at {had}");
        had += read;
    }
    let megabits = (had * 8) as f64 / began.elapsed().as_secs_f64() / 1e6;
    Ok((opened, megabits))
}

/// The memory this process holds, in KiB, where the system says it.
fn memory() -> Option<i64> {
    let status = fs::read_to_string("/proc/self/status").ok()?;
    let line = status
        .lines()
        .find_map(|line| line.strip_prefix("VmRSS:"))?;
    line.trim().trim_end_matches(" kB").parse().ok()
}

async fn by_home(through: &Through, key: &str) -> Result<Reached> {
    through(key.to_owned(), "speed.test".to_owned(), 80)
        .await
        .map_err(|why| anyhow::anyhow!("not by home: {why:?}"))
}

/// Says in the log of the run how fast the way by home is against going straight, and what
/// connections held open cost. Both sides and the bridge are this one process.
#[tokio::test]
async fn the_way_by_home_is_measured() -> Result<()> {
    let (at, _source) = source().await?;
    let stand_in = ("speed.test".to_owned(), at);
    let two = Two::new(|lent| {
        lent.stand_ins.push(stand_in);
        (lent.bytes_a_month, lent.bytes_a_second) = (u64::MAX, u64::MAX);
    })
    .await?;
    let through = two.server.server.through();
    let (direct_opened, direct_megabits) = speed(|| async move {
        let stream: Reached = Box::new(TcpStream::connect(at).await?);
        Ok(stream)
    })
    .await?;
    let (home_opened, home_megabits) = speed(|| by_home(&through, &two.casa_key)).await?;

    let before = memory();
    let mut held = Vec::with_capacity(HELD);
    for _ in 0..HELD {
        let mut stream = by_home(&through, &two.casa_key).await?;
        says(&mut stream, b'h').await?;
        held.push(stream);
    }
    let cost = memory().zip(before).map(|(after, before)| after - before);
    // Straight to the stream of errors, which the harness of the tests does not hold back.
    writeln!(
        std::io::stderr(),
        "BY HOME: {home_opened:.0} connections/s, {home_megabits:.0} Mbit/s; \
         straight: {direct_opened:.0} connections/s, {direct_megabits:.0} Mbit/s; \
         {HELD} held open: {cost:?} KiB more, both sides and the bridge together"
    )?;
    drop(held);
    two.down().await;
    Ok(())
}
