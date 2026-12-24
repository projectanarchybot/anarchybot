//! From a press on a page to the picture of what it changed on the screen of who watches, through
//! the browser, the server and the socket, on a near line and on far ones; how many pictures a
//! page that moves gives; and what the browser takes of the machine.

use std::{
    path::Path,
    time::{Duration, Instant},
};

use anarchy_server::Server;
use anyhow::{Context, Result};
use engine_lab::{Browser, Watching, delayed, serve_folder, wire_profile};
use serde_json::json;
use tokio::time::{sleep, timeout};

use super::{config, report_percentiles, within};

const PRESSES: usize = 100;
/// Presses on a far line, which each take long.
const FAR_PRESSES: usize = 30;
/// How long each far line takes to go and come back, in milliseconds.
const FAR: [u64; 3] = [20, 60, 120];
/// Longer than the browser takes to draw what is left of the press before, the clear picture of
/// a page that is still again included.
const QUIET: Duration = Duration::from_millis(300);
/// How long a page that moves is looked at.
const MOVING_FOR: Duration = Duration::from_secs(3);
/// How long what a browser takes is let settle, and then looked at.
const SETTLING: Duration = Duration::from_secs(3);
const PAGE: &str = "<title>Measured</title><body style='margin:0;height:100vh' \
    onmousedown=\"document.body.style.background = \
    document.body.style.background === 'black' ? 'white' : 'black'\">";
const MOVING: &str = "<title>Moving</title><style>@keyframes go{to{translate:600px}}\
    div{width:200px;height:200px;margin:40px;background:#1f6feb;\
    animation:go 1s linear infinite alternate}</style><div></div><p>Moving</p>";
/// Small letters all over it, which a picture takes many bytes to say.
const DETAILED: &str = "<title>Detailed</title><style>@keyframes go{to{translate:0 -300px}}\
    body{font:13px sans-serif;overflow:hidden}p{animation:go 1s linear infinite alternate}\
    </style><p></p><script>document.querySelector('p').textContent = \
    Array.from({length: 2000}, (_, at) => 'word ' + at).join(' ')</script>";

pub(crate) async fn run(limit: Option<Duration>) -> Result<()> {
    let folder = tempfile::tempdir()?;
    std::fs::write(folder.path().join("index.html"), PAGE)?;
    std::fs::write(folder.path().join("moving.html"), MOVING)?;
    std::fs::write(folder.path().join("detailed.html"), DETAILED)?;
    let (_site, url) = serve_folder(folder.path()).await?;
    let mut config = config(folder.path())?;
    config.browser = Some(anarchy_browser::find(None).context("no browser to measure")?);
    let profiles = config.data.join("browser");
    let server = Server::start(config).await?;
    let mut tab = Browser::open(&server).await?;
    tab.next("workspace").await?;
    let mut profile = wire_profile("Nina", "claude");
    profile["tools"]["browser"] = true.into();
    profile["autonomy"] = "act".into();
    let create =
        json!({"type": "createAgent", "request": 1, "agentId": "nina", "profile": profile});
    tab.say(&create).await?;
    let started = Instant::now();
    open(&mut tab, "measured", &url).await?;
    // Watched once it is there: the answers are to the agent and to the conversation.
    tab.next("reply").await?;
    tab.next("reply").await?;

    let mut watching = tab.watch("measured").await?;
    watching.state(|state| state["title"] == "Measured").await?;
    // What starting the browser ahead saves is the difference to the second conversation.
    shown_after("browser not running", started);
    held(&mut watching, "Measured").await?;
    let delays = presses(&mut watching, PRESSES, QUIET).await?;
    let p95 = report_percentiles(
        "browser: from a press to its picture",
        &delays,
        &[50, 95, 99],
    )?;
    moving(
        &mut watching,
        &url,
        ("moving.html", "Moving"),
        "moving, 0 ms away",
    )
    .await?;
    drop(watching);

    for round_trip in FAR {
        let one_way = Duration::from_millis(round_trip / 2);
        let via = delayed(tab.host(), one_way).await?;
        let mut watching = tab.watch_via(&via, "measured").await?;
        held(&mut watching, "Moving").await?;
        go(&mut watching, &url, "index.html", "Measured").await?;
        let quiet = QUIET + Duration::from_millis(round_trip * 2);
        let delays = presses(&mut watching, FAR_PRESSES, quiet).await?;
        let name = format!("browser: a press, {round_trip} ms away");
        report_percentiles(&name, &delays, &[50, 95])?;
        let name = format!("moving, {round_trip} ms away");
        moving(&mut watching, &url, ("moving.html", "Moving"), &name).await?;
    }

    taken(&profiles, "one page").await?;
    let mut tab = tab.again().await?;
    for conversation in ["second", "third", "fourth"] {
        let started = Instant::now();
        open(&mut tab, conversation, &format!("{url}moving.html")).await?;
        tab.next("reply").await?;
        let mut watching = tab.watch(conversation).await?;
        watching.state(|state| state["title"] == "Moving").await?;
        if conversation == "second" {
            shown_after("browser running", started);
        }
    }
    taken(&profiles, "four pages").await?;
    // On a screen of twice as many points, where a far line is given lighter pictures.
    for (round_trip, showing) in [(0, "Moving")]
        .into_iter()
        .chain([(FAR[2], "Detailed"); 10])
    {
        let via = delayed(tab.host(), Duration::from_millis(round_trip / 2)).await?;
        let mut watching = tab.watch_via(&via, "measured").await?;
        held(&mut watching, showing).await?;
        let size = json!({"type": "size", "width": 800, "height": 600, "scale": 2});
        watching.say(size).await?;
        let name = format!("detailed, {round_trip} ms away");
        moving(&mut watching, &url, ("detailed.html", "Detailed"), &name).await?;
    }
    server.shutdown().await;
    within(p95, limit)
}

fn shown_after(how: &str, started: Instant) {
    let took = started.elapsed().as_millis();
    println!("browser: asked to its page, {how}: {took} ms");
}

/// A conversation whose first message has the bot open an address.
async fn open(tab: &mut Browser, conversation: &str, url: &str) -> Result<()> {
    let open = format!("tool browser_open {}", json!({"url": url}));
    let message = format!("asked-{conversation}");
    let begin = json!({
        "type": "create", "request": 2, "conversationId": conversation,
        "agentIds": ["nina"], "message": {"id": message, "text": open},
    });
    tab.say(&begin).await
}

/// Waits for the page to be there and takes the browser over.
async fn held(watching: &mut Watching, title: &str) -> Result<()> {
    let state = watching.state(|state| state["title"] == title).await?;
    if state["held"] != true {
        watching.say(json!({"type": "take"})).await?;
        watching.state(|state| state["held"] == true).await?;
    }
    Ok(())
}

async fn go(watching: &mut Watching, url: &str, path: &str, title: &str) -> Result<()> {
    watching
        .say(json!({"type": "go", "url": format!("{url}{path}")}))
        .await?;
    watching.state(|state| state["title"] == title).await?;
    Ok(())
}

async fn presses(watching: &mut Watching, many: usize, quiet: Duration) -> Result<Vec<Duration>> {
    let press = |kind: &str| {
        json!({"type": "input", "input":
            {"type": "mouse", "kind": kind, "x": 100, "y": 100, "button": "left", "count": 1}})
    };
    let mut delays = Vec::with_capacity(many);
    for _ in 0..many {
        while timeout(quiet, watching.picture()).await.is_ok() {}
        let started = Instant::now();
        watching.say(press("down")).await?;
        watching.picture().await?;
        delays.push(started.elapsed());
        watching.say(press("up")).await?;
    }
    delays.sort_unstable();
    Ok(delays)
}

/// How many pictures of a page that moves come in a second, and how large they are.
async fn moving(
    watching: &mut Watching,
    url: &str,
    (path, title): (&str, &str),
    name: &str,
) -> Result<()> {
    go(watching, url, path, title).await?;
    let started = Instant::now();
    let (mut pictures, mut bytes): (u32, usize) = (0, 0);
    while let Some(left) = MOVING_FOR.checked_sub(started.elapsed()) {
        let Ok(picture) = timeout(left, watching.picture()).await else {
            break;
        };
        pictures += 1;
        bytes += picture?.len();
    }
    let a_second = f64::from(pictures) / MOVING_FOR.as_secs_f64();
    let each = bytes / usize::try_from(pictures.max(1))?;
    println!("browser: {name}: {a_second:.1} pictures a second, {each} bytes each");
    Ok(())
}

/// The memory and, over a moment, the processor the browser takes, where the system tells it.
async fn taken(profiles: &Path, what: &str) -> Result<()> {
    sleep(SETTLING).await;
    let Some((_, before)) = used(profiles) else {
        return Ok(());
    };
    sleep(SETTLING).await;
    let (memory_kb, after) = used(profiles).context("the browser left")?;
    println!(
        "browser: {what}: {} MB of memory, {} ms of processor in {} s",
        memory_kb / 1024,
        after.saturating_sub(before),
        SETTLING.as_secs()
    );
    Ok(())
}

/// Of the processes started with a folder below `profiles`, and of theirs: their memory in kB,
/// with their share of what is shared, and the processor time they took in ms.
#[cfg(target_os = "linux")]
fn used(profiles: &Path) -> Option<(u64, u64)> {
    use std::{collections::HashMap, fs};

    let wanted = profiles.to_string_lossy().into_owned();
    let mut processes = HashMap::new();
    let mut roots = Vec::new();
    for entry in fs::read_dir("/proc").ok()?.flatten() {
        let Ok(id) = entry.file_name().to_string_lossy().parse::<u64>() else {
            continue;
        };
        // One that ended meanwhile has nothing to read.
        let Ok(stat) = fs::read_to_string(entry.path().join("stat")) else {
            continue;
        };
        let words: Vec<_> = stat.rsplit_once(')')?.1.split_whitespace().collect();
        let number = |at: usize| words.get(at)?.parse::<u64>().ok();
        processes.insert(id, (number(1)?, number(11)? + number(12)?));
        let line = fs::read(entry.path().join("cmdline")).unwrap_or_default();
        if String::from_utf8_lossy(&line).contains(&wanted) {
            roots.push(id);
        }
    }
    let ours = |mut id: u64| loop {
        if roots.contains(&id) {
            return true;
        }
        match processes.get(&id) {
            Some(&(parent, _)) if parent > 1 => id = parent,
            _ => return false,
        }
    };
    let (mut memory_kb, mut processor_ms) = (0, 0);
    for (&id, &(_, ticks)) in processes.iter().filter(|(id, _)| ours(**id)) {
        let shared = fs::read_to_string(format!("/proc/{id}/smaps_rollup")).unwrap_or_default();
        memory_kb += shared
            .lines()
            .find_map(|line| line.strip_prefix("Pss:")?.split_whitespace().next())
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or_default();
        // The clock of the system ticks a hundred times a second.
        processor_ms += ticks * 10;
    }
    Some((memory_kb, processor_ms))
}

#[cfg(not(target_os = "linux"))]
fn used(_: &Path) -> Option<(u64, u64)> {
    None
}
