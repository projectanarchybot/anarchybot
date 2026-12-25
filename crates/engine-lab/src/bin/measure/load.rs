//! Fifty people with two hundred open pages, and twenty bots answering at once, for one minute:
//! small commands stay quick, memory does not keep growing and nothing is lost. What is asked in
//! the first seconds, as every bot starts and every page asks at the same instant, is told apart.

use std::time::{Duration, Instant};

use anarchy_platform::{machine, probe};
use anarchy_server::Server;
use anyhow::{Context, Result, ensure};
use engine_lab::{Browser, Door, percentile, wire_profile};
use rusqlite::Connection;
use serde_json::json;
use tokio::{
    sync::watch,
    task::JoinSet,
    time::{sleep, timeout, timeout_at},
};

const PEOPLE: usize = 50;
const PAGES_EACH: usize = 4;
const BOTS: usize = 20;
/// As many as the program lets work at the same time: the others wait their turn.
const AT_ONCE: u8 = 16;
/// Everything starting at the same instant, which no team does.
const STARTING: Duration = Duration::from_secs(10);
const LASTING: Duration = Duration::from_secs(70);
/// How often each page asks for something.
const EVERY: Duration = Duration::from_secs(1);
const PATIENCE: Duration = Duration::from_secs(30);
/// What the memory may grow by in the second half of the minute.
const GROWTH: u64 = 100 << 20;

pub(crate) async fn run(limit: Duration) -> Result<()> {
    // What the server itself finds slow is said, which tells it apart from the pages' own reading.
    tracing_subscriber::fmt()
        .with_max_level(tracing_subscriber::filter::LevelFilter::WARN)
        .init();
    let folder = tempfile::tempdir()?;
    let server = Server::start(super::config(folder.path())?).await?;
    let mut owner = Browser::open(&server).await?;
    let pace =
        json!({"atOnce": AT_ONCE, "planFirst": true, "learns": false, "outsideOnTouch": true});
    owner.done(json!({"type": "setPace", "pace": pace})).await?;
    for bot in 0..BOTS {
        let profile = wire_profile(&format!("Bot{bot}"), "claude");
        let command =
            json!({"type": "createAgent", "agentId": format!("bot{bot}"), "profile": profile});
        owner.done(command).await?;
    }
    let (start, begun) = watch::channel(None);
    let mut asking = open_pages(&mut owner, &begun).await?;

    probe::begin();
    let ticking = tokio::spawn(async {
        loop {
            let began = Instant::now();
            sleep(Duration::from_millis(10)).await;
            probe::note(
                11,
                began.elapsed().saturating_sub(Duration::from_millis(10)),
            );
        }
    });
    let cpu = std::thread::spawn(|| {
        for second in 0..16 {
            let before = cpu_ticks();
            std::thread::sleep(Duration::from_secs(1));
            if let (Some(before), Some(after)) = (before, cpu_ticks()) {
                let (busy, all) = (after.0 - before.0, after.1 - before.1);
                println!(
                    "probe: cpu second {second}: {}% busy",
                    busy * 100 / all.max(1)
                );
            }
        }
    });
    let started = Instant::now();
    let end = started + LASTING;
    start.send_replace(Some(started));
    let mut bots = JoinSet::new();
    for bot in 0..BOTS {
        bots.spawn(answering(owner.again().await?, bot, end));
    }
    // It would be closed for not reading.
    drop(owner);
    sleep(STARTING + (LASTING - STARTING) / 2).await;
    let halfway = resident();
    let (mut starting, mut waits) = (Vec::new(), Vec::new());
    let mut all = Vec::new();
    let mut firsts = Vec::new();
    while let Some(page) = asking.join_next().await {
        let page = page??;
        firsts.extend(page.first().map(|one| one.1));
        for (asked, wait) in page {
            all.push((asked, wait));
            if asked < STARTING {
                starting.push(wait);
            } else {
                waits.push(wait);
            }
        }
    }
    let grew = resident().saturating_sub(halfway);
    let mut answered = Vec::with_capacity(BOTS);
    while let Some(bot) = bots.join_next().await {
        answered.push(bot??);
    }
    server.shutdown().await;
    ticking.abort();
    drop(cpu.join());
    print!("{}", probe::report());
    for second in 0..12 {
        let mut of: Vec<_> = all
            .iter()
            .filter(|(asked, _)| asked.as_secs() == second)
            .map(|one| one.1)
            .collect();
        of.sort_unstable();
        if let (Some(p50), Some(worst)) = (percentile(&of, 50), percentile(&of, 100)) {
            println!(
                "probe: asked in second {second}: {} p50 {p50:?} worst {worst:?}",
                of.len()
            );
        }
    }

    let database = Connection::open(folder.path().join("data/anarchy.db"))?;
    let mut messages = 0;
    for (conversation, asked) in &answered {
        let sql = "SELECT count(*) FROM messages WHERE conversation_id = ?1";
        let kept: i64 = database.query_row(sql, [conversation], |row| row.get(0))?;
        let kept = usize::try_from(kept)?;
        ensure!(
            kept == asked * 2,
            "{conversation}: {kept} messages kept of {asked} asked"
        );
        messages += kept;
    }
    waits.sort_unstable();
    let p99 = percentile(&waits, 99).context("no samples")?;
    println!(
        "load: {} small commands, {messages} messages kept",
        waits.len()
    );
    println!("load: grew {} MB in the second half", grew >> 20);
    firsts.sort_unstable();
    super::report_percentiles("load: the first picture of a page", &firsts, &[50, 99, 100])?;
    starting.sort_unstable();
    super::report_percentiles("load: as everything starts", &starting, &[50, 99, 100])?;
    super::report_percentiles("load: a small command", &waits, &[50, 95, 99])?;
    ensure!(grew <= GROWTH, "the memory keeps growing");
    ensure!(p99 <= limit, "p99 of {p99:?} is above {limit:?}");
    Ok(())
}

type Waits = Result<Vec<(Duration, Duration)>>;

/// The pages of everybody: those of the owner and of each person invited. They all come in at the
/// instant the clock starts, as they do when the server is started again.
async fn open_pages(
    owner: &mut Browser,
    begun: &watch::Receiver<Option<Instant>>,
) -> Result<JoinSet<Waits>> {
    let mut pages = JoinSet::new();
    for person in 0..PEOPLE {
        let door = if person == 0 {
            owner.door()
        } else {
            let name = format!("Person{person}");
            let invite = json!({"type": "invite", "label": name, "role": "member"});
            let link = owner.done(invite).await?;
            let token = link["link"]
                .as_str()
                .and_then(|link| link.split_once("/#invite="));
            owner
                .invited(token.context("no token in the link")?.1, &name)
                .await?
                .door()
        };
        for _ in 0..PAGES_EACH {
            pages.spawn(using(door.clone(), begun.clone()));
        }
    }
    Ok(pages)
}

/// Opens a page, asks one small thing a second, reading all the time, and returns when and how long
/// each took. The first counts the opening too, which is over once the thing is answered.
async fn using(door: Door, mut begun: watch::Receiver<Option<Instant>>) -> Waits {
    let started = *begun.wait_for(Option::is_some).await?;
    let started = started.context("the clock did not start")?;
    let mut waits = Vec::new();
    let mut asked = Instant::now();
    let mut page = timeout(PATIENCE, door.open()).await??;
    while started.elapsed() < LASTING {
        timeout(PATIENCE, page.done(json!({"type": "rules"}))).await??;
        waits.push((asked - started, asked.elapsed()));
        while let Ok(frame) = timeout_at((asked + EVERY).into(), page.frame()).await {
            frame?;
        }
        asked = Instant::now();
    }
    Ok(waits)
}

/// Keeps one bot answering, and returns its conversation and how many messages it was sent.
async fn answering(mut page: Browser, bot: usize, end: Instant) -> Result<(String, usize)> {
    let conversation = format!("talk{bot}");
    let mut asked = 0;
    while Instant::now() < end {
        let message = json!({"id": format!("asked{bot}-{asked}"), "text": "nap 300"});
        let mut command = if asked == 0 {
            json!({"type": "create", "conversationId": conversation,
                "agentIds": [format!("bot{bot}")], "message": message})
        } else {
            json!({"type": "send", "conversationId": conversation, "message": message})
        };
        command["request"] = (asked + 1).into();
        timeout(PATIENCE, async {
            // Not `done`: the answer may end before the reply to the command is read.
            page.say(&command).await?;
            while page.next("closed").await?["conversationId"] != conversation.as_str() {}
            anyhow::Ok(())
        })
        .await??;
        asked += 1;
    }
    Ok((conversation, asked))
}

/// Busy and all the time of the processors of the machine, where there is a file to read it from.
fn cpu_ticks() -> Option<(u64, u64)> {
    let stat = std::fs::read_to_string("/proc/stat").ok()?;
    let ticks: Vec<u64> = stat
        .lines()
        .next()?
        .split_whitespace()
        .skip(1)
        .filter_map(|one| one.parse().ok())
        .collect();
    let all: u64 = ticks.iter().take(8).sum();
    Some((all - ticks.get(3)? - ticks.get(4)?, all))
}

/// The memory of the server, which runs here, and of the tools it started.
fn resident() -> u64 {
    machine::memory_of_own().iter().map(|one| one.1).sum()
}
