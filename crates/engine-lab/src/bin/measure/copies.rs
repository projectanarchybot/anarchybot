//! What keeping a copy of 1 GB on another server takes: memory, processor, and what it does to an
//! answer meanwhile. Both servers and the tab are in this program, so memory and processor count
//! the three.

use std::{
    fs,
    time::{Duration, Instant},
};

use anarchy_server::Server;
use anyhow::{Context, Result, ensure};
use engine_lab::{Browser, wire_profile};
use rusqlite::Connection;
use serde_json::{Value, json};
use tokio::time::sleep;

use super::{config, report, report_percentiles, since};

/// What is put in the database, in blobs of [`BLOB`] that do not compress.
const BLOBS: u32 = 256;
const BLOB: u32 = 4 * 1024 * 1024;
const PIECES: usize = 200;
/// Answers measured with nothing being sent.
const IDLE: usize = 20;
/// Between two answers, so that the processor counted is of the copy and not of answering.
const PAUSE: Duration = Duration::from_secs(2);
/// Clock ticks a second, as Linux counts the time of a program.
const TICKS: u64 = 100;

struct Tab {
    browser: Browser,
    asked: u64,
}

impl Tab {
    async fn open(server: &Server) -> Result<Self> {
        let mut browser = Browser::open(server).await?;
        browser.next("workspace").await?;
        Ok(Self { browser, asked: 0 })
    }

    /// The reply to a command.
    async fn ask(&mut self, mut command: Value) -> Result<Value> {
        self.asked += 1;
        command["request"] = self.asked.into();
        self.browser.say(&command).await?;
        loop {
            let reply = self.browser.next("reply").await?;
            if reply["request"] == self.asked {
                ensure!(reply["error"].is_null(), "refused: {reply}");
                return Ok(reply);
            }
        }
    }

    /// One answer in a conversation of its own, and how long each piece of it took.
    async fn answer(&mut self, delays: &mut Vec<Duration>) -> Result<()> {
        self.asked += 1;
        let id = format!("measured-{}", self.asked);
        let message = json!({"id": format!("asked-{id}"), "text": format!("ticks {PIECES}")});
        let begin = json!({"type": "create", "request": self.asked, "conversationId": id,
            "agentIds": ["nina"], "message": message});
        self.browser.say(&begin).await?;
        for _ in 0..PIECES {
            let frame = self.browser.next("text").await?;
            delays.push(since(frame["text"].as_str().context("no text")?)?);
        }
        Ok(())
    }
}

/// A number of `/proc`, on the systems that have it.
pub(super) fn status(name: &str) -> Option<u64> {
    let status = fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find_map(|line| line.strip_prefix(name))?;
    line.split_whitespace().next()?.parse().ok()
}

pub(super) fn processor() -> Option<Duration> {
    let stat = fs::read_to_string("/proc/self/stat").ok()?;
    // After the name, which may have spaces, the user and system times are the 12th and 13th.
    let mut fields = stat.rsplit_once(')')?.1.split_whitespace().skip(11);
    let user: u64 = fields.next()?.parse().ok()?;
    let system: u64 = fields.next()?.parse().ok()?;
    Some(Duration::from_millis((user + system) * 1000 / TICKS))
}

pub(crate) async fn run() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let server = Server::start(config(folder.path())?).await?;
    let mut tab = Tab::open(&server).await?;
    let create = json!({"type": "createAgent", "agentId": "nina",
        "profile": wire_profile("Nina", "claude")});
    tab.ask(create).await?;
    let other = tempfile::tempdir()?;
    let keeper = Server::start(config(other.path())?).await?;
    let mut keeping = Tab::open(&keeper).await?;
    let taken = keeping
        .ask(json!({"type": "acceptCopies", "on": true}))
        .await?;

    let database = Connection::open(folder.path().join("data").join("anarchy.db"))?;
    database.execute("CREATE TABLE filler (bytes BLOB)", [])?;
    for _ in 0..BLOBS {
        database.execute("INSERT INTO filler VALUES (randomblob(?1))", [BLOB])?;
    }
    drop(database);
    tab.ask(json!({"type": "backUp"})).await?;

    let mut idle = Vec::new();
    for _ in 0..IDLE {
        tab.answer(&mut idle).await?;
    }
    // From here on, the most memory is counted anew.
    let _ = fs::write("/proc/self/clear_refs", "5");
    let (memory, spent) = (status("VmRSS:"), processor());
    let key = tab.ask(json!({"type": "copyKey"})).await?;
    let set = json!({"type": "setCopies", "kind": "server",
        "address": taken["care"]["address"], "secret": taken["care"]["key"],
        "lockedWith": key["care"]["key"]});
    let started = Instant::now();
    tab.ask(set).await?;
    let mut busy = Vec::new();
    loop {
        tab.answer(&mut busy).await?;
        let copies = tab.ask(json!({"type": "copies"})).await?;
        ensure!(copies["care"]["failed"] == false, "not sent: {copies}");
        if copies["care"]["sentAt"].is_i64() {
            break;
        }
        sleep(PAUSE).await;
    }
    report("copies: 1 GB locked, sent and read back", started.elapsed());
    if let (Some(spent), Some(now)) = (spent, processor()) {
        report(
            "copies: processor time meanwhile",
            now.saturating_sub(spent),
        );
    }
    if let (Some(memory), Some(peak)) = (memory, status("VmHWM:")) {
        let added = peak.saturating_sub(memory) / 1024;
        println!("{:<44} {added:>10} MB", "copies: memory added at the peak");
    }
    for (name, mut delays) in [("nothing sent", idle), ("while sending", busy)] {
        delays.sort_unstable();
        let name = format!("answer piece, {name}");
        report_percentiles(&name, &delays, &[50, 95, 99])?;
    }
    server.shutdown().await;
    keeper.shutdown().await;
    Ok(())
}
