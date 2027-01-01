//! With the Chrome of the machine, against pages of our own.

use std::{
    collections::HashSet,
    env, fs,
    net::{Ipv4Addr, Ipv6Addr},
    path::Path,
    process::Stdio,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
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
    AT_ONCE, Browsers, Direction, Done, IDLE, LocalPorts, Profile, Request, Room, Seen, Setup, Use,
    find,
};

mod booking;
mod certificate;
mod filling;
mod kept;
mod person;
mod proof;
mod video;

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

/// What a person sees, and in many ways what nobody does.
const HIDING: &str = r#"<title>Hiding</title>
<style>.faint { color: #777 } .gone { opacity: 0 }</style>
<h1>Offers <span style="font-size: 0">SECRET</span></h1>
<p class="faint">faint but read</p>
<div style="background: #000"><p style="color: #fff">white on black</p></div>
<div style="background: linear-gradient(red, blue)"><p style="color: #fff">on a gradient</p></div>
<p style="color: white">SECRET</p>
<p style="color: #fefefe">SECRET</p>
<div style="background: #000"><p style="color: #000">SECRET</p></div>
<div style="position: relative; height: 40px"><div style="position: absolute; inset: 0; background: #222"></div><span style="position: relative; color: #fff">over a panel</span></div>
<p class="gone">SECRET</p>
<div style="opacity: 0"><p>SECRET</p></div>
<p style="visibility: hidden">SECRET</p>
<p style="position: absolute; left: -9999px">SECRET</p>
<div style="height: 0; overflow: hidden">SECRET</div>
<p style="position: absolute; clip: rect(0, 0, 0, 0)">SECRET</p>
<!-- SECRET -->
<button aria-label="Close"></button>"#;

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
            .route("/hiding", get(|| async { Html(HIDING) }))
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
    with_room(profiles, ports, Room::of(|| None))
}

/// [`browsers`] on a machine whose memory is told by `room`.
fn with_room(profiles: &Path, ports: Vec<u16>, room: Room) -> Result<Arc<Browsers>> {
    let ports: LocalPorts = Arc::new(move |_| {
        let ports = ports.clone();
        Box::pin(async move { ports })
    });
    Ok(Browsers::new(Setup {
        program: Some(find(None).context("these tests need Chrome, Chromium or Edge")?),
        own: None,
        profiles: profiles.to_owned(),
        sandbox: true,
        find: "find".into(),
        closed: Vec::new(),
        ports,
        trusted: Vec::new(),
        idle: IDLE,
        room,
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
            bot: agent.to_owned(),
            person: None,
            folder: self.folder.path().to_owned(),
            request,
            sites: None,
            profile: Profile::default(),
            paid: None,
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
    let waited = ground.run("nina", waited).await;
    assert!(waited.ok, "{}", waited.text);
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
async fn what_nobody_sees_on_a_page_is_not_read() -> Result<()> {
    let ground = Ground::new().await?;
    let page = ground.open("nina", "/hiding").await?;
    for seen in [
        "Offers",
        "faint but read",
        "white on black",
        "on a gradient",
        "over a panel",
        "\"Close\"",
    ] {
        assert!(page.contains(seen), "{seen}: {page}");
    }
    assert!(!page.contains("SECRET"), "{page}");
    assert!(page.contains(anarchy_tools::text::LEFT_OUT), "{page}");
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
        proof: false,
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

    // The browser holds back after a few it was not told of: ones replaced before anybody
    // took them are told of, or what is taken late would be old.
    let tick = "setInterval(() => document.querySelector('h1').textContent = Date.now(), 50)";
    page.evaluate(tick.to_owned()).await?;
    let mut frames = page.frames.subscribe();
    let mut came = 0;
    let until = std::time::Instant::now() + Duration::from_secs(2);
    while came < 10 && std::time::Instant::now() < until {
        came += u32::from(
            timeout(Duration::from_millis(200), frames.changed())
                .await
                .is_ok(),
        );
    }
    ensure!(came >= 10, "only {came} came while none was taken");

    drop(viewer);
    // How long the browser takes to stop is its machine's, but once stopped nothing comes.
    timeout(Duration::from_secs(10), frames.wait_for(Option::is_none)).await??;
    let down = Request::Scroll {
        direction: Direction::Down,
    };
    assert!(ground.run("nina", down).await.ok);
    sleep(Duration::from_millis(500)).await;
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

#[tokio::test(flavor = "multi_thread")]
async fn short_of_memory_one_at_rest_is_closed_and_opens_again_where_it_was() -> Result<()> {
    let mut ground = Ground::new().await?;
    let profiles = ground.folder.path().join("profiles");
    let short = Arc::new(AtomicBool::new(false));
    let reading = Arc::clone(&short);
    let room = Room {
        left: Arc::new(move || Some(u64::from(!reading.load(Ordering::Relaxed)))),
        least: 1,
        rest: Duration::ZERO,
    };
    ground.browsers = with_room(&profiles, vec![ground.port], room)?;
    for agent in ["ana", "bia"] {
        ground.open(agent, "/next").await?;
    }

    short.store(true, Ordering::Relaxed);
    let asking = HashSet::from(["with-bia".to_owned()]);
    ground.browsers.make_room(&asking).await;
    short.store(false, Ordering::Relaxed);

    // The helpers of a browser may take a moment more than it to end.
    gone(&profiles.join("ana")).await?;
    assert!(running_in(&profiles.join("bia"))? > 0);
    let again = ground.read("ana").await?;
    assert!(again.contains("Second page"), "{again}");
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
