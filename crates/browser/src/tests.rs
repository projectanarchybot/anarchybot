//! With the Chrome of the machine, against pages of our own.

use std::{
    env, fs,
    net::{Ipv4Addr, Ipv6Addr},
    path::Path,
    process::Stdio,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use anarchy_engine::Needs;
use anyhow::{Context, Result, bail, ensure};
use axum::{
    Router,
    http::{StatusCode, header},
    response::{Html, IntoResponse},
    routing::get,
};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    net::{TcpListener, UdpSocket},
    process::Command,
    sync::{Semaphore, SemaphorePermit},
    time::{sleep, timeout},
};

use crate::{
    AT_ONCE, Browsers, Direction, Done, IDLE, LocalPorts, Profile, Request, Seen, Setup, Use, find,
};

mod booking;
mod filling;
mod person;

const FORM: &str = r#"<title>Orders</title><h1>Orders</h1>
<a href="/next">Next page</a>
<label>Name <input id="name"></label>
<label>City <select id="city"><option>Lisbon</option><option>Porto</option></select></label>
<button onclick="said.textContent = 'hello ' + document.getElementById('name').value
    + ' from ' + city.value">Greet</button>
<form action="/sent"><input name="q" aria-label="Query"><button>Send order</button></form>
<p id="said"></p>
<a href="/file" id="file">Get the report</a>
<div style="height: 3000px"></div>"#;

const SECRETS: &str = r#"<title>Pay</title>
<form action="/sent">
<label>User <input name="user"></label>
<label>Password <input type="password" name="secret" value="hunter2"></label>
<label>Code <input autocomplete="one-time-code" value="918273"></label>
<label>Card number <input autocomplete="cc-number" value="4111 1111 1111 1111"></label>
<button>Pay now</button>
</form>"#;

/// Tries to reach `$there` in every way a page has, and says when it is done.
const REACHING: &str = r#"<title>Reach</title><body><p id="state">trying</p><script>
const there = 'http://127.0.0.1:$there', named = 'http://ip6-localhost:$there';
for (const base of [there, named, 'http://169.254.169.254', 'http://[::1]:$there']) {
  fetch(base + '/a', { mode: 'no-cors' }).catch(() => {});
  new Image().src = base + '/b';
  const frame = document.createElement('iframe'); frame.src = base + '/c'; document.body.append(frame);
  try { new WebSocket(base.replace('http', 'ws') + '/d'); } catch {}
  for (const rel of ['preconnect', 'dns-prefetch', 'prefetch']) {
    const link = document.createElement('link'); link.rel = rel; link.href = base + '/e';
    document.head.append(link);
  }
}
new Image().src = '/redirect';
const peer = new RTCPeerConnection({ iceServers: [
  { urls: 'stun:127.0.0.1:$udp' },
  { urls: 'turn:127.0.0.1:$there?transport=tcp', username: 'a', credential: 'b' },
] });
peer.createDataChannel('x');
peer.createOffer().then(offer => peer.setLocalDescription(offer));
setTimeout(() => state.textContent = 'tried', 2500);
</script>"#;

async fn serve(router: Router) -> Result<u16> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let port = listener.local_addr()?.port();
    tokio::spawn(async move { axum::serve(listener, router).await });
    Ok(port)
}

async fn site() -> Result<u16> {
    let file = || async {
        let headers = [
            (header::CONTENT_TYPE, "text/plain"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"report.txt\"",
            ),
        ];
        (headers, "the report")
    };
    serve(
        Router::new()
            .route("/", get(|| async { Html(FORM) }))
            .route(
                "/next",
                get(|| async { Html("<title>Next</title><p>Second page</p>") }),
            )
            .route(
                "/sent",
                get(|| async { Html("<title>Sent</title><p>Order received</p>") }),
            )
            .route("/file", get(file))
            .route("/secrets", get(|| async { Html(SECRETS) })),
    )
    .await
}

/// Counts whoever connects, which nobody should.
async fn forbidden() -> Result<(u16, Arc<AtomicUsize>)> {
    let first = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let port = first.local_addr()?.port();
    let second = TcpListener::bind((Ipv6Addr::LOCALHOST, port)).await?;
    let reached = Arc::new(AtomicUsize::new(0));
    for listener in [first, second] {
        let reached = Arc::clone(&reached);
        tokio::spawn(async move {
            while listener.accept().await.is_ok() {
                reached.fetch_add(1, Ordering::Relaxed);
            }
        });
    }
    Ok((port, reached))
}

struct Ground {
    browsers: Arc<Browsers>,
    folder: tempfile::TempDir,
    port: u16,
    _turn: SemaphorePermit<'static>,
}

/// Tests take turns: a slow machine that starts many browsers at once has none of them ready in time.
async fn turn() -> Result<SemaphorePermit<'static>> {
    static TURNS: Semaphore = Semaphore::const_new(AT_ONCE);
    Ok(TURNS.acquire().await?)
}

/// Browsers whose project listens on `ports`.
fn browsers(profiles: &Path, ports: Vec<u16>) -> Result<Arc<Browsers>> {
    let ports: LocalPorts = Arc::new(move |_| {
        let ports = ports.clone();
        Box::pin(async move { ports })
    });
    Ok(Browsers::new(Setup {
        program: Some(find(None).context("these tests need Chrome, Chromium or Edge")?),
        profiles: profiles.to_owned(),
        sandbox: true,
        find: "find".into(),
        closed: Vec::new(),
        ports,
        idle: IDLE,
    }))
}

impl Ground {
    async fn new() -> Result<Self> {
        Self::on(site().await?).await
    }

    /// Browsers whose project is the site on `port`.
    async fn on(port: u16) -> Result<Self> {
        let folder = tempfile::tempdir()?;
        let browsers = browsers(&folder.path().join("profiles"), vec![port])?;
        Ok(Self {
            browsers,
            folder,
            port,
            _turn: turn().await?,
        })
    }

    fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.port)
    }

    fn using(&self, agent: &str, request: Request) -> Use {
        Use {
            conversation: format!("with-{agent}"),
            agent: agent.to_owned(),
            folder: self.folder.path().to_owned(),
            request,
            sites: None,
            profile: Profile::default(),
        }
    }

    /// As if the person allowed whatever it takes.
    async fn run(&self, agent: &str, request: Request) -> Done {
        self.allowed(self.using(agent, request)).await
    }

    async fn allowed(&self, using: Use) -> Done {
        let intent = self.browsers.inspect(&using).await;
        let stamp = intent.last.as_ref().map(|last| last.stamp.as_str());
        self.browsers
            .act(using, intent.needs, &intent.at, stamp)
            .await
    }

    async fn open(&self, agent: &str, path: &str) -> Result<String> {
        let url = self.url(path);
        let done = self.run(agent, Request::Open { url }).await;
        ensure!(done.ok, "did not open: {}", done.text);
        done.page.context("no reading")
    }

    async fn read(&self, agent: &str) -> Result<String> {
        let done = self.run(agent, Request::Read { part: 1 }).await;
        ensure!(done.ok, "did not read: {}", done.text);
        done.page.context("no reading")
    }
}

/// The mark of the first line of a reading that has this.
fn mark(page: &str, said: &str) -> Result<String> {
    let line = page.lines().find(|line| line.contains(said));
    let line = line.with_context(|| format!("no {said:?} in:\n{page}"))?;
    let (_, after) = line.split_once("[e").context("no mark")?;
    let (number, _) = after.split_once(']').context("no mark")?;
    Ok(format!("e{number}"))
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_reads_and_acts_on_a_page() -> Result<()> {
    let ground = Ground::new().await?;
    let using = ground.using(
        "nina",
        Request::Open {
            url: ground.url("/"),
        },
    );
    assert_eq!(ground.browsers.inspect(&using).await.needs, Needs::NewSite);

    let page = ground.open("nina", "/").await?;
    assert!(page.contains("Orders"), "{page}");
    let (name, city, greet) = (
        mark(&page, "\"Name\"")?,
        mark(&page, "\"City\"")?,
        mark(&page, "\"Greet\"")?,
    );

    let typed = Request::Type {
        r#ref: name,
        text: "Ana".into(),
        submit: false,
    };
    assert!(ground.run("nina", typed).await.ok);
    let chosen = Request::Choose {
        r#ref: city,
        option: "Porto".into(),
    };
    assert!(ground.run("nina", chosen).await.ok);
    let pressed = ground.run("nina", Request::Click { r#ref: greet }).await;
    assert!(pressed.ok, "{}", pressed.text);
    let page = ground.read("nina").await?;
    assert!(page.contains("hello Ana from Porto"), "{page}");

    let send = Request::Click {
        r#ref: mark(&page, "\"Send order\"")?,
    };
    let using = ground.using("nina", send);
    assert_eq!(ground.browsers.inspect(&using).await.needs, Needs::Confirm);

    let link = mark(&page, "\"Get the report\"")?;
    let report = Request::Download {
        r#ref: link.clone(),
    };
    let kept = ground.run("nina", report).await;
    assert!(kept.ok, "{}", kept.text);
    let downloaded = ground.folder.path().join("downloads/report.txt");
    assert_eq!(fs::read_to_string(&downloaded)?, "the report");
    // Only what was asked for as a file is kept.
    fs::remove_file(&downloaded)?;
    ground.run("nina", Request::Click { r#ref: link }).await;
    sleep(Duration::from_millis(500)).await;
    assert!(!downloaded.exists());

    let picture = ground.run("nina", Request::Picture {}).await;
    assert!(picture.picture.is_some_and(|jpeg| jpeg.starts_with("/9j/")));
    let down = Request::Scroll {
        direction: Direction::Down,
    };
    assert!(ground.run("nina", down).await.ok);

    let next = Request::Click {
        r#ref: mark(&page, "\"Next page\"")?,
    };
    assert!(ground.run("nina", next).await.ok);
    let waited = Request::Wait {
        text: Some("Second page".into()),
        seconds: Some(5),
    };
    assert!(ground.run("nina", waited).await.ok);
    assert!(ground.run("nina", Request::Back {}).await.ok);
    assert!(ground.read("nina").await?.contains("Orders"));

    // Nobody else reads the profile. Windows has no modes: the profile takes who may read it from
    // the folder it is in.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        let profile = ground.folder.path().join("profiles/nina");
        assert_eq!(fs::metadata(profile)?.permissions().mode() & 0o777, 0o700);
    }
    ground.browsers.shutdown().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn passwords_codes_and_cards_stay_with_the_person() -> Result<()> {
    let ground = Ground::new().await?;
    let page = ground.open("nina", "/secrets").await?;
    for hidden in ["hunter2", "918273", "4111"] {
        assert!(!page.contains(hidden), "{page}");
    }
    for field in ["\"Password\"", "\"Code\"", "\"Card number\""] {
        let typed = Request::Type {
            r#ref: mark(&page, field)?,
            text: "x".into(),
            submit: false,
        };
        let using = ground.using("nina", typed.clone());
        assert_eq!(
            ground.browsers.inspect(&using).await.needs,
            Needs::Person,
            "{field}"
        );
        // Even allowed, it is not done.
        let done = ground.run("nina", typed).await;
        assert!(
            !done.ok && done.text.contains("typed by the person"),
            "{}",
            done.text
        );
    }
    let hand = Request::HandOver {
        task: "Sign in".into(),
    };
    let elsewhere = ground.using("bruno", hand.clone());
    assert_eq!(
        ground.browsers.inspect(&elsewhere).await.needs,
        Needs::Nothing
    );
    let using = ground.using("nina", hand.clone());
    assert_eq!(ground.browsers.inspect(&using).await.needs, Needs::Person);
    let back = ground.run("nina", hand).await;
    assert!(back.ok && back.text.contains("gave the browser back"));
    assert!(back.page.is_some_and(|page| page.contains("\"Password\"")));
    let pay = Request::Click {
        r#ref: mark(&page, "\"Pay now\"")?,
    };
    assert!(!ground.run("nina", pay).await.ok);
    assert!(ground.read("nina").await?.contains("Pay now"));
    ground.browsers.shutdown().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn no_page_reaches_what_is_private() -> Result<()> {
    let (there, reached) = forbidden().await?;
    let udp = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let udp_port = udp.local_addr()?.port();
    let reaching = REACHING
        .replace("$there", &there.to_string())
        .replace("$udp", &udp_port.to_string());
    let away = format!("http://127.0.0.1:{there}/redirected");
    let port = serve(
        Router::new()
            .route("/", get(move || async move { Html(reaching) }))
            .route(
                "/redirect",
                get(move || async move {
                    (StatusCode::FOUND, [(header::LOCATION, away)]).into_response()
                }),
            ),
    )
    .await?;
    let folder = tempfile::tempdir()?;
    let ground = Ground {
        browsers: browsers(folder.path(), vec![port])?,
        folder,
        port,
        _turn: turn().await?,
    };

    ground.open("nina", "/").await?;
    let tried = Request::Wait {
        text: Some("tried".into()),
        seconds: Some(10),
    };
    assert!(ground.run("nina", tried).await.ok, "the page did not run");
    // The other loopback, by the name Linux gives it and Windows does not have.
    let second = if cfg!(windows) {
        "[::1]"
    } else {
        "ip6-localhost"
    };
    for url in [
        format!("http://127.0.0.1:{there}/"),
        format!("http://{second}:{there}/"),
        format!("http://[::ffff:127.0.0.1]:{there}/"),
        "http://169.254.169.254/latest/meta-data/".into(),
        "http://10.0.0.1/".into(),
    ] {
        let done = ground.run("nina", Request::Open { url: url.clone() }).await;
        let read = done.page.unwrap_or_default();
        assert!(
            read.contains("does not let a page reach"),
            "{url}: {} {read}",
            done.text
        );
    }
    let file = ground
        .run(
            "nina",
            Request::Open {
                url: "file:///etc/passwd".into(),
            },
        )
        .await;
    assert!(!file.ok);

    assert_eq!(reached.load(Ordering::Relaxed), 0);
    let mut datagram = [0; 64];
    let heard = timeout(Duration::from_millis(200), udp.recv(&mut datagram)).await;
    assert!(heard.is_err(), "something left beside the proxy");
    ground.browsers.shutdown().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_bot_kept_to_some_sites_loads_no_other() -> Result<()> {
    let visits = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&visits);
    let away = serve(Router::new().route(
        "/away",
        get(move || {
            counted.fetch_add(1, Ordering::Relaxed);
            async { Html("<p>Away</p>") }
        }),
    ))
    .await?;
    // The same machine by another name, which is another site.
    let there = format!("http://localhost:{away}/away");
    let link = format!("<a href=\"{there}\">Out</a>");
    let late =
        format!("<button onclick=\"setTimeout(() => location = '{there}', 600)\">Late</button>");
    let elsewhere = there.clone();
    let port = serve(
        Router::new()
            .route("/", get(move || async move { Html(link) }))
            .route("/late", get(move || async move { Html(late) }))
            .route(
                "/redirect",
                get(move || async move {
                    (StatusCode::FOUND, [(header::LOCATION, there)]).into_response()
                }),
            ),
    )
    .await?;
    let folder = tempfile::tempdir()?;
    let ground = Ground {
        browsers: browsers(folder.path(), vec![port, away])?,
        folder,
        port,
        _turn: turn().await?,
    };
    let kept = |request| Use {
        sites: Some(vec!["127.0.0.1".to_owned()]),
        ..ground.using("nina", request)
    };

    let page = ground.allowed(kept(Request::Open {
        url: ground.url("/"),
    }));
    let page = page.await.page.context("no reading")?;
    let click = Request::Click {
        r#ref: mark(&page, "\"Out\"")?,
    };
    for request in [
        click,
        Request::Open {
            url: ground.url("/redirect"),
        },
    ] {
        let done = ground.allowed(kept(request)).await;
        assert!(!done.ok && done.page.is_none(), "{}", done.text);
        assert!(done.text.contains("only some sites"), "{}", done.text);
    }
    // What a press begins may load after the press was told as done.
    let page = ground.allowed(kept(Request::Open {
        url: ground.url("/late"),
    }));
    let page = page.await.page.context("no reading")?;
    let late = Request::Click {
        r#ref: mark(&page, "\"Late\"")?,
    };
    ground.allowed(kept(late)).await;
    sleep(Duration::from_secs(2)).await;
    assert_eq!(visits.load(Ordering::Relaxed), 0);

    // The person goes anywhere, and so does a bot that is not kept.
    let mut viewer = ground.browsers.watch("with-nina", true, "owner");
    // It has the page once it told where it is.
    viewer.next().await;
    assert!(viewer.go(&elsewhere).await?);
    timeout(Duration::from_secs(15), async {
        while visits.load(Ordering::Relaxed) == 0 {
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await?;
    viewer.give_back();
    ground.open("nina", "/redirect").await?;
    assert_eq!(visits.load(Ordering::Relaxed), 2);
    ground.browsers.shutdown().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn taken_over_the_tools_wait_and_then_are_told() -> Result<()> {
    let ground = Ground::new().await?;
    let page = ground.open("nina", "/").await?;
    let greet = Request::Click {
        r#ref: mark(&page, "\"Greet\"")?,
    };

    let viewer = ground.browsers.watch("with-nina", true, "owner");
    viewer.take_over();
    let using = ground.using("nina", greet);
    let intent = ground.browsers.inspect(&using).await;
    let browsers = Arc::clone(&ground.browsers);
    let waiting =
        tokio::spawn(async move { browsers.act(using, intent.needs, &intent.at, None).await });
    sleep(Duration::from_millis(500)).await;
    assert!(!waiting.is_finished());

    viewer.give_back();
    let done = waiting.await?;
    assert!(
        !done.ok && done.text.contains("took the browser over"),
        "{}",
        done.text
    );
    assert!(!ground.read("nina").await?.contains("hello"));
    ground.browsers.shutdown().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn taken_over_and_left_it_is_given_back_whoever_only_looks() -> Result<()> {
    let ground = Ground::new().await?;
    let window = ground.browsers.window("with-nina");
    let _looking = ground.browsers.watch("with-nina", false, "owner");
    let acting = ground.browsers.watch("with-nina", true, "owner");
    acting.take_over();
    window.give_back_if_left(Duration::ZERO);
    assert!(window.is_held());

    drop(acting);
    window.give_back_if_left(Duration::ZERO);
    assert!(!window.is_held());
    ground.browsers.shutdown().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn pictures_are_taken_only_while_somebody_looks() -> Result<()> {
    let ground = Ground::new().await?;
    ground.open("nina", "/").await?;
    let window = ground.browsers.window("with-nina");
    let page = window.shown().context("no page")?.page;
    assert!(page.frames.borrow().is_none());

    let mut viewer = ground.browsers.watch("with-nina", true, "owner");
    let frame = timeout(Duration::from_secs(10), async {
        loop {
            if let Seen::Frame(frame) = viewer.next().await {
                return frame;
            }
        }
    })
    .await?;
    assert!(frame.jpeg.starts_with(&[0xff, 0xd8]));
    viewer.received(&frame);

    drop(viewer);
    sleep(Duration::from_millis(500)).await;
    let down = Request::Scroll {
        direction: Direction::Down,
    };
    assert!(ground.run("nina", down).await.ok);
    assert!(page.frames.borrow().is_none());
    ground.browsers.shutdown().await;
    Ok(())
}

/// How many processes run with a folder below `profiles`.
#[cfg(unix)]
fn running_in(profiles: &Path) -> Result<usize> {
    let wanted = profiles.to_string_lossy().into_owned();
    let mut running = 0;
    for process in fs::read_dir("/proc")? {
        // One that ended meanwhile has nothing to read.
        let line = fs::read(process?.path().join("cmdline")).unwrap_or_default();
        running += usize::from(String::from_utf8_lossy(&line).contains(&wanted));
    }
    Ok(running)
}

/// How many processes run with a folder below `profiles`.
#[cfg(windows)]
fn running_in(profiles: &Path) -> Result<usize> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

    let wanted = profiles.to_string_lossy().into_owned();
    let mut system = System::new()?;
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always),
    );
    let inside = |word: &std::ffi::OsString| word.to_string_lossy().contains(&wanted);
    let held = system.processes().values();
    Ok(held
        .filter(|process| process.cmd().iter().any(inside))
        .count())
}

async fn gone(profiles: &Path) -> Result<()> {
    for _ in 0..100 {
        if running_in(profiles)? == 0 {
            return Ok(());
        }
        sleep(Duration::from_millis(100)).await;
    }
    bail!("{} processes were left behind", running_in(profiles)?)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_few_run_at_once_and_none_is_left_behind() -> Result<()> {
    let ground = Ground::new().await?;
    let profiles = ground.folder.path().join("profiles");
    let agents = ["ana", "bia", "caio"];
    assert_eq!(agents.len(), AT_ONCE + 1);
    for agent in agents {
        ground.open(agent, "/").await?;
    }
    assert_eq!(running_in(&profiles.join("ana"))?, 0);
    assert!(running_in(&profiles.join("bia"))? > 0);
    let lost = ground.run("ana", Request::Read { part: 1 }).await;
    assert!(lost.text.contains("no page open"), "{}", lost.text);

    ground.browsers.forget("bia").await?;
    assert!(!profiles.join("bia").exists());
    ground.browsers.shutdown().await;
    gone(&profiles).await
}

/// Names the folder of the profiles to a copy of this program that is there to be killed.
const HELD: &str = "ANARCHY_TEST_PROFILES";

/// Not a test of its own: the server that the next one kills.
#[tokio::test]
async fn holds_a_browser_until_killed() -> Result<()> {
    let Some(profiles) = env::var_os(HELD) else {
        return Ok(());
    };
    let browsers = browsers(Path::new(&profiles), Vec::new())?;
    browsers.running_for("nina", &Profile::default()).await?;
    println!("ready");
    sleep(Duration::from_secs(60)).await;
    Ok(())
}

#[tokio::test]
async fn killing_the_server_ends_its_browsers() -> Result<()> {
    let _turn = turn().await?;
    let folder = tempfile::tempdir()?;
    let mut server = Command::new(env::current_exe()?)
        .args([
            "tests::holds_a_browser_until_killed",
            "--exact",
            "--nocapture",
        ])
        .env(HELD, folder.path())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let mut said = BufReader::new(server.stdout.take().context("no output")?).lines();
    timeout(Duration::from_secs(30), async {
        while let Some(line) = said.next_line().await? {
            if line.ends_with("ready") {
                return Ok(());
            }
        }
        bail!("it ended first")
    })
    .await??;
    assert!(running_in(folder.path())? > 0);
    server.kill().await?;
    gone(folder.path()).await
}

/// Temporary: how many pictures the browser sends without being told of them.
#[tokio::test(flavor = "multi_thread")]
async fn probe_pictures_not_told_of() -> Result<()> {
    let ground = Ground::new().await?;
    ground.open("nina", "/").await?;
    let page = ground
        .browsers
        .window("with-nina")
        .shown()
        .context("no page")?
        .page;
    let tick = "setInterval(() => document.querySelector('h1').textContent = Date.now(), 50)";
    page.evaluate(tick.to_owned()).await?;
    let mut frames = page.frames.subscribe();
    page.cast(true).await?;
    let mut said = Vec::new();
    let mut held: Vec<Arc<crate::page::Frame>> = Vec::new();
    for round in [
        "none told",
        "newest told once",
        "newest told again",
        "oldest told",
    ] {
        match round {
            "newest told once" | "newest told again" => {
                page.taken(held.last().context("nothing held")?);
            }
            "oldest told" => page.taken(held.first().context("nothing held")?),
            _ => {}
        }
        let mut came = Vec::new();
        let until = std::time::Instant::now() + Duration::from_secs(2);
        while std::time::Instant::now() < until {
            if timeout(Duration::from_millis(100), frames.changed())
                .await
                .is_err()
            {
                continue;
            }
            let newest = frames.borrow_and_update();
            let Some(frame) = &*newest else { continue };
            frame.seen.store(true, Ordering::Relaxed);
            came.push(frame.ack);
            held.push(Arc::clone(frame));
        }
        came.truncate(12);
        said.push(format!("{round}: {came:?}"));
    }
    ground.browsers.shutdown().await;
    bail!("{}", said.join("; "))
}

/// Temporary: whether pictures go on after a clear one is taken of a page that moves.
#[tokio::test(flavor = "multi_thread")]
async fn probe_pictures_after_a_clear_one() -> Result<()> {
    const DETAILED: &str = "<title>Detailed</title><style>@keyframes go{to{translate:0 -300px}}\
        body{font:13px sans-serif;overflow:hidden}p{animation:go 1s linear infinite alternate}\
        </style><p></p><script>document.querySelector('p').textContent = \
        Array.from({length: 2000}, (_, at) => 'word ' + at).join(' ')</script>";
    let port = serve(Router::new().route("/", get(|| async { Html(DETAILED) }))).await?;
    let ground = Ground::on(port).await?;
    ground.open("nina", "/").await?;
    let page = ground
        .browsers
        .window("with-nina")
        .shown()
        .context("no page")?
        .page;
    let mut frames = page.frames.subscribe();
    page.cast(true).await?;
    let size = serde_json::json!({"width": 800, "height": 600, "scale": 2});
    page.resize(serde_json::from_value(size)?).await?;
    let mut said = Vec::new();
    for round in [
        "large",
        "light",
        "after clear",
        "after clear again",
        "clear at once",
    ] {
        match round {
            "light" => page.lighter(true).await?,
            "after clear" | "after clear again" => {
                let from = std::time::Instant::now();
                let taken = timeout(Duration::from_secs(10), page.sharp()).await;
                let length = taken.ok().and_then(Result::ok).map(|jpeg| jpeg.len());
                said.push(format!("clear {length:?} in {:?}", from.elapsed()));
            }
            "clear at once" => {
                page.lighter(false).await?;
                page.lighter(true).await?;
                let length = page.sharp().await?.len();
                said.push(format!("clear {length}"));
            }
            _ => {}
        }
        let (mut came, mut largest) = (0, 0);
        let until = std::time::Instant::now() + Duration::from_secs(2);
        while std::time::Instant::now() < until {
            if timeout(Duration::from_millis(100), frames.changed())
                .await
                .is_err()
            {
                continue;
            }
            let newest = frames.borrow_and_update().clone();
            let Some(frame) = newest else { continue };
            frame.seen.store(true, Ordering::Relaxed);
            page.taken(&frame);
            came += 1;
            largest = largest.max(frame.jpeg.len());
        }
        said.push(format!("{round}: {came} of {largest}"));
    }
    ground.browsers.shutdown().await;
    bail!("{}", said.join("; "))
}
