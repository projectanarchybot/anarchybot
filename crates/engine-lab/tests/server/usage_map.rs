//! Saying once a day that the server exists, to a receiver of this machine, over a real socket.

use std::sync::{
    Arc,
    atomic::{AtomicU16, Ordering},
};

use anarchy_core::now;
use anarchy_server::{UsageMapSetting, usage_map_choice};
use rusqlite::Connection;
use tokio::{net::TcpListener, sync::mpsc};

use super::*;

const DAY: i64 = 24 * 60 * 60 * 1000;
/// How often the server under test looks.
const LOOK_EVERY: Duration = Duration::from_millis(50);
/// Many looks, to tell that nothing goes.
const QUIET: Duration = Duration::from_millis(600);
/// Less than the server waits for an answer: what closes within it was given up.
const AT_ONCE: Duration = Duration::from_secs(5);
/// The answer of a receiver that never answers.
const HELD: u16 = 0;

/// What the receiver was told.
#[derive(Debug)]
enum Heard {
    /// A whole request, as it came.
    Asked(String),
    /// The server let go of one that was never answered.
    LetGo,
}

/// Where the signals go to, on this machine.
pub(super) struct Receiver {
    pub(super) address: String,
    heard: mpsc::UnboundedReceiver<Heard>,
    /// The status it answers with.
    answer: Arc<AtomicU16>,
}

impl Receiver {
    pub(super) async fn listening() -> Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let address = format!("http://{}", listener.local_addr()?);
        let (told, heard) = mpsc::unbounded_channel();
        let answer = Arc::new(AtomicU16::new(200));
        let status = Arc::clone(&answer);
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let (told, status) = (told.clone(), Arc::clone(&status));
                tokio::spawn(async move {
                    let asked = whole_request(&mut socket).await?;
                    told.send(Heard::Asked(asked))?;
                    let status = status.load(Ordering::Relaxed);
                    if status == HELD {
                        // Ends when the other side closes.
                        let _ = socket.read(&mut [0; 1]).await;
                        told.send(Heard::LetGo)?;
                        return Ok(());
                    }
                    let answer = format!(
                        "HTTP/1.1 {status} X\r\nConnection: close\r\nContent-Length: 2\r\n\r\nno"
                    );
                    socket.write_all(answer.as_bytes()).await?;
                    anyhow::Ok(())
                });
            }
        });
        Ok(Self {
            address,
            heard,
            answer,
        })
    }

    pub(super) fn answers(&self, status: u16) {
        self.answer.store(status, Ordering::Relaxed);
    }

    pub(super) async fn asked(&mut self) -> Result<String> {
        match timeout(PATIENCE, self.heard.recv())
            .await?
            .context("gone")?
        {
            Heard::Asked(asked) => Ok(asked),
            Heard::LetGo => bail!("let go of one instead"),
        }
    }

    async fn let_go(&mut self) -> Result<()> {
        let heard = timeout(AT_ONCE, self.heard.recv()).await?.context("gone")?;
        ensure!(matches!(heard, Heard::LetGo), "asked again instead");
        Ok(())
    }

    pub(super) async fn quiet(&mut self) -> Result<()> {
        ensure!(
            timeout(QUIET, self.heard.recv()).await.is_err(),
            "something was sent"
        );
        Ok(())
    }

    /// Forgets what came while the answer was being changed.
    pub(super) fn forget(&mut self) {
        while self.heard.try_recv().is_ok() {}
    }
}

async fn whole_request(socket: &mut TcpStream) -> Result<String> {
    let mut asked = Vec::new();
    loop {
        let mut piece = [0; 4096];
        let read = socket.read(&mut piece).await?;
        ensure!(read > 0, "it stopped in the middle");
        asked.extend_from_slice(&piece[..read]);
        let text = String::from_utf8_lossy(&asked);
        let Some((head, body)) = text.split_once("\r\n\r\n") else {
            continue;
        };
        let length = head.lines().find_map(|line| {
            let (name, value) = line.split_once(": ")?;
            name.eq_ignore_ascii_case("content-length")
                .then(|| value.parse::<usize>().ok())?
        });
        if body.len() >= length.unwrap_or(0) {
            return Ok(text.into_owned());
        }
    }
}

fn told_to(receiver: &Receiver, off: bool) -> impl Fn(&Folders) -> Config {
    let address = receiver.address.clone();
    move |folders| {
        let mut config = folders.config(PING_EVERY);
        // The same look finds newer versions, which must not leave this machine either.
        config.updates.releases = Some("http://127.0.0.1:1/latest".to_owned());
        config.maker = Some(address.clone());
        config.usage_map = UsageMapSetting {
            off,
            look_every: Some(LOOK_EVERY),
        };
        config
    }
}

/// A new server that tells this receiver, and a tab of its owner.
async fn on_the_map(receiver: &Receiver) -> Result<(Running, Tab)> {
    let folders = Folders::new()?;
    let config = told_to(receiver, false)(&folders);
    let running = Running::configured(folders, config).await?;
    let tab = running.tab().await?;
    Ok((running, tab))
}

impl Folders {
    pub(super) fn settings(&self, sql: &str, value: i64) -> Result<()> {
        let database = Connection::open(self.root.path().join("data/anarchy.db"))?;
        database.execute(sql, [value])?;
        Ok(())
    }

    /// A day since this server first started, which is what it waits before saying anything.
    fn a_day_passed(&self) -> Result<()> {
        self.settings("UPDATE settings SET map_since = ?1", now() - DAY)
    }
}

/// What the owner is shown of the map, after this command.
async fn shown(tab: &mut Tab, command: Value) -> Result<Value> {
    let frames = tab.done(command).await?;
    Ok(frames.last().context("no reply")?["general"]["map"].clone())
}

pub(super) fn body_of(asked: &str) -> Result<Value> {
    let (_, body) = asked.split_once("\r\n\r\n").context("no body")?;
    Ok(serde_json::from_str(body)?)
}

fn firsts(day: bool, week: bool, month: bool, ever: bool) -> Value {
    json!({"day": day, "week": week, "month": month, "ever": ever})
}

#[tokio::test]
async fn after_the_first_day_exactly_this_is_sent_once_a_day() -> Result<()> {
    let mut receiver = Receiver::listening().await?;
    let (running, mut tab) = on_the_map(&receiver).await?;
    receiver.quiet().await?;
    // Ending the first time does not cut the day short.
    tab.done(json!({"type": "prepare", "step": 2})).await?;
    tab.done(json!({"type": "botLater"})).await?;
    receiver.quiet().await?;
    running.folders.a_day_passed()?;

    let asked = receiver.asked().await?;

    let (head, body) = asked.split_once("\r\n\r\n").context("no body")?;
    let mut lines: Vec<&str> = head.lines().collect();
    let request = lines.remove(0);
    lines.sort_unstable();
    let host = receiver.address.trim_start_matches("http://");
    let host = format!("host: {host}");
    let length = format!("content-length: {}", body.len());
    assert_eq!(request, "POST /map HTTP/1.1");
    assert_eq!(
        lines,
        [
            length.as_str(),
            "content-type: application/json",
            host.as_str(),
            "user-agent: anarchy-bot",
        ]
    );
    let sent = json!({
        "version": env!("CARGO_PKG_VERSION"),
        "system": std::env::consts::OS,
        "first": firsts(true, true, true, true),
    });
    assert_eq!(serde_json::from_str::<Value>(body)?, sent);
    receiver.quiet().await?;
    let map = shown(&mut tab, json!({"type": "general"})).await?;
    assert_eq!(map["on"], true);
    assert!(map["sentAt"].as_i64().is_some());
    // The next is of tomorrow.
    assert_eq!(map["next"]["first"]["day"], true);
    assert_eq!(map["next"]["first"]["ever"], false);

    // Weeks later, as after being off, it is the first of each again, but never ever.
    let back = now() - 40 * DAY;
    running
        .folders
        .settings("UPDATE settings SET map_sent_at = ?1", back)?;
    let again = body_of(&receiver.asked().await?)?;
    assert_eq!(again["first"], firsts(true, true, true, false));
    receiver.quiet().await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_new_server_waits_a_whole_day() -> Result<()> {
    let mut receiver = Receiver::listening().await?;
    let (running, _tab) = on_the_map(&receiver).await?;
    let started = "UPDATE settings SET map_since = ?1";

    running.folders.settings(started, now() - DAY + 60_000)?;
    receiver.quiet().await?;
    running.folders.settings(started, now() - DAY)?;

    let sent = body_of(&receiver.asked().await?)?;
    assert_eq!(sent["first"], firsts(true, true, true, true));
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn what_was_not_taken_is_sent_again_and_noted_only_then() -> Result<()> {
    let mut receiver = Receiver::listening().await?;
    receiver.answers(500);
    let (running, mut tab) = on_the_map(&receiver).await?;
    running.folders.a_day_passed()?;

    receiver.asked().await?;
    receiver.asked().await?;
    let map = shown(&mut tab, json!({"type": "general"})).await?;
    assert!(map["sentAt"].is_null());
    receiver.answers(204);
    let sent = body_of(&receiver.asked().await?)?;
    assert_eq!(sent["first"]["ever"], true);
    // What was on its way before the answer changed may have come meanwhile.
    tokio::time::sleep(QUIET).await;
    receiver.forget();
    receiver.quiet().await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn turning_it_off_holds_at_once_from_the_screen_and_from_a_terminal() -> Result<()> {
    let mut receiver = Receiver::listening().await?;
    receiver.answers(HELD);
    let (running, mut tab) = on_the_map(&receiver).await?;
    running.folders.a_day_passed()?;
    let data = running.folders.root.path().join("data");

    receiver.asked().await?;
    let map = shown(&mut tab, json!({"type": "setUsageMap", "on": false})).await?;
    assert_eq!(map["on"], false);
    receiver.let_go().await?;
    receiver.quiet().await?;

    usage_map_choice(&data, Some(true))?;
    receiver.asked().await?;
    usage_map_choice(&data, Some(false))?;
    receiver.let_go().await?;
    receiver.quiet().await?;
    let map = shown(&mut tab, json!({"type": "general"})).await?;
    assert_eq!(map["on"], false);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn who_asks_at_the_start_to_stay_off_never_sends() -> Result<()> {
    let mut receiver = Receiver::listening().await?;
    let folders = Folders::new()?;
    let config = told_to(&receiver, true)(&folders);
    let running = Running::configured(folders, config).await?;
    assert_eq!(running.server.usage_map_notice(), None);
    running.folders.a_day_passed()?;
    receiver.quiet().await?;
    running.server.shutdown().await;

    // Nor when it is started again without being asked.
    let config = told_to(&receiver, false)(&running.folders);
    let again = Running::configured(running.folders, config).await?;
    let map = shown(&mut again.tab().await?, json!({"type": "general"})).await?;
    assert_eq!(map["on"], false);
    receiver.quiet().await?;
    again.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_terminal_is_told_once_and_turns_it_off_with_the_server_stopped() -> Result<()> {
    let mut receiver = Receiver::listening().await?;
    let (running, mut tab) = on_the_map(&receiver).await?;
    let told = running.server.usage_map_notice().context("not told")?;
    assert!(told[1].starts_with("To turn it off: anarchy-bot") || told[1].starts_with("Para"));
    tab.done(json!({"type": "prepare", "step": 2})).await?;
    running.server.shutdown().await;

    usage_map_choice(&running.folders.root.path().join("data"), Some(false))?;

    let config = told_to(&receiver, false)(&running.folders);
    let again = Running::configured(running.folders, config).await?;
    assert_eq!(again.server.usage_map_notice(), None);
    again.folders.a_day_passed()?;
    receiver.quiet().await?;
    again.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn with_nowhere_to_tell_nothing_of_it_is_shown() -> Result<()> {
    let running = Running::start().await?;
    let mut tab = running.tab().await?;

    let map = shown(&mut tab, json!({"type": "general"})).await?;

    assert!(map.is_null());
    assert_eq!(running.server.usage_map_notice(), None);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_member_neither_sees_it_nor_changes_it() -> Result<()> {
    let receiver = Receiver::listening().await?;
    let (running, mut owner) = on_the_map(&receiver).await?;
    let (mut member, _) = running.member(&mut owner, "Bia").await?;

    let map = shown(&mut member, json!({"type": "general"})).await?;
    assert!(map.is_null());
    member
        .refused(json!({"type": "setUsageMap", "on": false}))
        .await?;
    let map = shown(&mut owner, json!({"type": "general"})).await?;
    assert_eq!(map["on"], true);
    running.server.shutdown().await;
    Ok(())
}
