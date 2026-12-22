//! The whole server, with a real socket and the fake command line tool.

use std::{collections::HashMap, path::Path, time::Duration};

use anarchy_server::{Config, PING_EVERY, Programs, Server};
use anyhow::{Context, Result, bail, ensure};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::timeout,
};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async,
    tungstenite::{Message, client::IntoClientRequest, http},
};

const PATIENCE: Duration = Duration::from_secs(20);
const PAGE: &str = "<!doctype html><title>anarchy</title>";
/// Races are tried this many times.
const ROUNDS: usize = 15;

/// Where a server keeps its things, so that it can be started again over them.
struct Folders {
    root: TempDir,
}

impl Folders {
    fn new() -> Result<Self> {
        let root = tempfile::tempdir()?;
        for folder in ["project", "web/assets"] {
            std::fs::create_dir_all(root.path().join(folder))?;
        }
        std::fs::write(root.path().join("web/index.html"), PAGE)?;
        std::fs::write(root.path().join("web/assets/app-1a2b.js"), "let a")?;
        std::fs::write(root.path().join("secret.txt"), "not for the browser")?;
        std::os::unix::fs::symlink(
            root.path().join("secret.txt"),
            root.path().join("web/leak.txt"),
        )?;
        Ok(Self { root })
    }

    fn config(&self, ping_every: Duration) -> Config {
        let path = |name: &str| self.root.path().join(name);
        let fake = Path::new(env!("CARGO_BIN_EXE_fake-cli"));
        Config {
            port: 0,
            data: path("data"),
            project: path("project"),
            web: path("web"),
            programs: Programs {
                claude: fake.to_owned(),
                codex: fake.to_owned(),
            },
            ping_every,
        }
    }
}

struct Running {
    server: Server,
    /// `127.0.0.1:port`
    host: String,
    /// The path and query of the printed link.
    enter: String,
    cookie: String,
    folders: Folders,
}

struct Answer {
    status: u16,
    /// Lower case.
    head: String,
    body: String,
}

impl Running {
    async fn start() -> Result<Self> {
        Self::over(Folders::new()?, PING_EVERY).await
    }

    async fn over(folders: Folders, ping_every: Duration) -> Result<Self> {
        let server = Server::start(folders.config(ping_every)).await?;
        let link = server.link();
        let (host, path) = link
            .strip_prefix("http://")
            .and_then(|link| link.split_once('/'))
            .context("the link is not an address")?;
        let mut running = Self {
            host: host.to_owned(),
            enter: format!("/{path}"),
            cookie: String::new(),
            server,
            folders,
        };
        let entered = running.get(&running.enter, &[]).await?;
        ensure!(entered.status == 303, "did not get in: {}", entered.status);
        let cookie = entered
            .head
            .lines()
            .find_map(|line| line.strip_prefix("set-cookie: "))
            .and_then(|line| line.split(';').next())
            .context("no cookie")?;
        running.cookie = cookie.to_owned();
        Ok(running)
    }

    /// One request written by hand, to say exactly what is meant.
    async fn request(&self, method: &str, path: &str, headers: &[(&str, &str)]) -> Result<Answer> {
        let mut request = format!("{method} {path} HTTP/1.1\r\nConnection: close\r\n");
        if !headers.iter().any(|(name, _)| *name == "Host") {
            request.push_str(&format!("Host: {}\r\n", self.host));
        }
        for (name, value) in headers {
            request.push_str(&format!("{name}: {value}\r\n"));
        }
        request.push_str("\r\n");
        let mut socket = TcpStream::connect(&self.host).await?;
        socket.write_all(request.as_bytes()).await?;
        let mut answer = String::new();
        timeout(PATIENCE, socket.read_to_string(&mut answer)).await??;
        let (head, body) = answer.split_once("\r\n\r\n").context("not an answer")?;
        let status = head.split(' ').nth(1).context("no status")?.parse()?;
        Ok(Answer {
            status,
            head: head.to_lowercase(),
            body: body.to_owned(),
        })
    }

    async fn get(&self, path: &str, headers: &[(&str, &str)]) -> Result<Answer> {
        self.request("GET", path, headers).await
    }

    fn upgrade(&self, headers: &[(&'static str, &str)]) -> Result<http::Request<()>> {
        let mut request = format!("ws://{}/live", self.host).into_client_request()?;
        for (name, value) in headers {
            request.headers_mut().insert(*name, value.parse()?);
        }
        Ok(request)
    }

    /// A tab that has not said `start` yet.
    async fn connect(&self) -> Result<Tab> {
        let origin = format!("http://{}", self.host);
        let request = self.upgrade(&[("cookie", &self.cookie), ("origin", &origin)])?;
        let (socket, _) = connect_async(request).await?;
        Ok(Tab {
            socket,
            requests: 0,
            run: String::new(),
            seen: HashMap::new(),
        })
    }

    async fn tab_with(&self, start: Value) -> Result<Tab> {
        let mut tab = self.connect().await?;
        tab.say(start).await?;
        let welcome = tab.next().await?;
        ensure!(welcome["type"] == "welcome", "first came {welcome}");
        tab.run = welcome["run"].as_str().context("no run")?.to_owned();
        let workspace = tab.next().await?;
        ensure!(workspace["type"] == "workspace", "then came {workspace}");
        Ok(tab)
    }

    async fn tab(&self) -> Result<Tab> {
        self.tab_with(json!({"type": "start", "open": []})).await
    }
}

struct Tab {
    socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
    requests: u64,
    run: String,
    /// The latest number seen of each conversation.
    seen: HashMap<String, u64>,
}

impl Tab {
    /// The `start` of a tab that comes back still showing these conversations.
    fn start_again(&self, conversations: &[&str]) -> Value {
        let open: Vec<_> = conversations
            .iter()
            .map(|id| json!({"id": id, "seq": self.seen.get(*id)}))
            .collect();
        json!({"type": "start", "run": self.run, "open": open})
    }

    async fn say(&mut self, value: Value) -> Result<()> {
        let text = value.to_string().into();
        Ok(self.socket.send(Message::Text(text)).await?)
    }

    /// How the server ended the connection: `None` when it broke before a reason arrived.
    async fn closing_code(&mut self) -> Result<Option<u16>> {
        loop {
            match timeout(PATIENCE, self.socket.next()).await? {
                Some(Ok(Message::Ping(_))) => {}
                Some(Ok(Message::Close(Some(close)))) => return Ok(Some(close.code.into())),
                Some(Ok(message)) => bail!("not closed: {message}"),
                Some(Err(_)) | None => return Ok(None),
            }
        }
    }

    /// Sends a command and returns its number.
    async fn ask(&mut self, mut command: Value) -> Result<u64> {
        self.requests += 1;
        command["request"] = self.requests.into();
        self.say(command).await?;
        Ok(self.requests)
    }

    async fn next(&mut self) -> Result<Value> {
        loop {
            let message = timeout(PATIENCE, self.socket.next())
                .await
                .context("nothing came")?
                .context("the server closed")??;
            if let Message::Text(text) = message {
                let frame: Value = serde_json::from_str(&text)?;
                if let Some(seq) = frame["seq"].as_u64() {
                    let conversation = frame["conversationId"]
                        .as_str()
                        .or_else(|| frame["conversation"]["id"].as_str())
                        .context("a number without a conversation")?;
                    let seen = self.seen.entry(conversation.to_owned()).or_default();
                    ensure!(seq >= *seen, "out of order: {frame} after {seen}");
                    *seen = seq;
                }
                return Ok(frame);
            }
        }
    }

    /// Every frame up to the first one that matches.
    async fn until(&mut self, matches: impl Fn(&Value) -> bool) -> Result<Vec<Value>> {
        let mut frames = Vec::new();
        loop {
            frames.push(self.next().await?);
            if frames.last().is_some_and(&matches) {
                return Ok(frames);
            }
        }
    }

    /// Sends a command and waits for its reply, which must not be an error.
    async fn done(&mut self, command: Value) -> Result<Vec<Value>> {
        let request = self.ask(command).await?;
        let frames = self.until(|frame| frame["request"] == request).await?;
        let reply = frames.last().context("no reply")?;
        ensure!(reply["error"].is_null(), "refused: {reply}");
        Ok(frames)
    }

    async fn refused(&mut self, command: Value) -> Result<String> {
        let request = self.ask(command).await?;
        let frames = self.until(|frame| frame["request"] == request).await?;
        let error = frames.last().and_then(|reply| reply["error"].as_str());
        Ok(error.context("it was accepted")?.to_owned())
    }

    async fn workspace_where(&mut self, matches: impl Fn(&Value) -> bool) -> Result<Value> {
        let frames = self
            .until(|frame| frame["type"] == "workspace" && matches(&frame["workspace"]))
            .await?;
        let last = frames.last().context("no workspace")?;
        Ok(last["workspace"].clone())
    }

    async fn new_agent(&mut self, name: &str) -> Result<String> {
        let profile = json!({
            "name": name, "role": "Tests", "instructions": "", "engine": "claude",
            "model": "fake", "shape": "ring", "color": "blue",
        });
        self.done(json!({"type": "createAgent", "profile": profile}))
            .await?;
        let is_it = |agent: &Value| agent["name"] == name;
        let workspace = self
            .workspace_where(|it| it["agents"].as_array().is_some_and(|a| a.iter().any(is_it)))
            .await?;
        let agent = workspace["agents"]
            .as_array()
            .and_then(|agents| agents.iter().find(|agent| is_it(agent)))
            .context("no such agent")?;
        Ok(agent["id"].as_str().context("no id")?.to_owned())
    }
}

/// A message with an id of its own.
fn written(text: &str) -> Value {
    json!({"id": uuid::Uuid::new_v4().to_string(), "text": text})
}

fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

fn create(id: &str, agent: &str, text: &str) -> Value {
    json!({"type": "create", "conversationId": id, "agentIds": [agent], "message": written(text)})
}

fn send(id: &str, text: &str) -> Value {
    json!({"type": "send", "conversationId": id, "message": written(text)})
}

/// What a screen keeps of one conversation, following the rules of the contract.
#[derive(Debug, Default)]
struct View {
    /// Id, text and whether it is open.
    messages: Vec<(String, String, bool)>,
}

impl View {
    fn take(&mut self, id: &str, frame: &Value) {
        let read = |message: &Value| {
            (
                message["id"].as_str().unwrap_or_default().to_owned(),
                message["text"].as_str().unwrap_or_default().to_owned(),
                message["open"] == true,
            )
        };
        if frame["type"] == "conversation" && frame["conversation"]["id"] == id {
            let messages = frame["conversation"]["messages"].as_array();
            self.messages = messages.into_iter().flatten().map(read).collect();
        }
        if frame["conversationId"] != id {
            return;
        }
        let known = self
            .messages
            .iter()
            .position(|one| frame["messageId"] == one.0.as_str());
        match (frame["type"].as_str(), known) {
            (Some("message"), _) => {
                let message = read(&frame["message"]);
                if self.messages.iter().all(|one| one.0 != message.0) {
                    self.messages.push(message);
                }
            }
            (Some("text"), Some(at)) if self.messages[at].2 => {
                self.messages[at].1 += frame["text"].as_str().unwrap_or_default();
            }
            (Some("closed"), Some(at)) => {
                self.messages[at].2 = false;
                if self.messages[at].1.is_empty() {
                    self.messages.remove(at);
                }
            }
            _ => {}
        }
    }

    fn take_all(&mut self, id: &str, frames: &[Value]) {
        for frame in frames {
            self.take(id, frame);
        }
    }

    /// The text of the answer to the first message.
    fn answer(&self) -> Option<&str> {
        self.messages.get(1).map(|one| one.1.as_str())
    }
}

fn is_closed(frame: &Value) -> bool {
    frame["type"] == "closed"
}

/// Words that show any gap or repetition.
fn story(words: usize) -> String {
    (0..words).map(|n| format!("w{n} ")).collect()
}

/// An answer long enough to be caught in the middle.
const LONG: usize = 1500;

#[tokio::test]
async fn a_message_goes_the_whole_way() -> Result<()> {
    let running = Running::start().await?;
    let mut tab = running.tab().await?;
    let nina = tab.new_agent("Nina").await?;
    let id = new_id();

    let frames = tab.done(create(&id, &nina, "echo bom dia")).await?;
    let snapshot = frames
        .iter()
        .position(|frame| frame["type"] == "conversation")
        .context("the snapshot comes before the reply")?;
    assert_eq!(frames[snapshot]["conversation"]["title"], "echo bom dia");

    let mut view = View::default();
    view.take_all(&id, &frames);
    let rest = tab
        .until(|frame| frame["type"] == "activities" && frame["activities"][0]["state"] == "done")
        .await?;
    view.take_all(&id, &rest);
    assert_eq!(view.answer(), Some("bom dia"));
    assert!(view.messages.iter().all(|one| !one.2));

    let workspace = tab
        .workspace_where(|it| it["conversations"][0]["latest"] == "Nina: bom dia")
        .await?;
    assert_eq!(workspace["project"]["name"], "project");
    assert_eq!(workspace["conversations"][0]["id"], id.as_str());
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_repeated_command_changes_nothing() -> Result<()> {
    let running = Running::start().await?;
    let mut tab = running.tab().await?;
    let nina = tab.new_agent("Nina").await?;
    let id = new_id();
    let first = create(&id, &nina, "echo um");
    tab.done(first.clone()).await?;
    tab.until(is_closed).await?;
    let second = send(&id, "echo dois");
    tab.done(second.clone()).await?;
    tab.until(is_closed).await?;

    tab.done(first).await?;
    tab.done(second).await?;
    let frames = tab
        .done(json!({"type": "open", "conversationId": id}))
        .await?;

    let mut view = View::default();
    view.take_all(&id, &frames);
    let texts: Vec<_> = view.messages.iter().map(|one| one.1.as_str()).collect();
    assert_eq!(texts, ["echo um", "um", "echo dois", "dois"]);
    assert!(frames.iter().any(|frame| frame["type"] == "conversation"));
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn older_messages_come_in_pages() -> Result<()> {
    let running = Running::start().await?;
    let mut tab = running.tab().await?;
    let nina = tab.new_agent("Nina").await?;
    let id = new_id();
    tab.done(create(&id, &nina, "echo 0")).await?;
    tab.until(is_closed).await?;
    for n in 1..30 {
        tab.done(send(&id, &format!("echo {n}"))).await?;
        tab.until(is_closed).await?;
    }

    let frames = tab
        .done(json!({"type": "open", "conversationId": id}))
        .await?;
    let conversation = &frames
        .iter()
        .find(|frame| frame["type"] == "conversation")
        .context("no snapshot")?["conversation"];
    assert_eq!(conversation["hasOlder"], true);
    assert_eq!(conversation["messages"].as_array().map(Vec::len), Some(50));
    let before = &conversation["messages"][0]["id"];
    let frames = tab
        .done(json!({"type": "older", "conversationId": id, "before": before}))
        .await?;

    let older = &frames.last().context("no reply")?["older"];
    assert_eq!(older["hasOlder"], false);
    assert_eq!(older["messages"].as_array().map(Vec::len), Some(10));
    assert_eq!(older["messages"][0]["text"], "echo 0");
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn what_the_person_can_correct_is_told() -> Result<()> {
    let running = Running::start().await?;
    let mut tab = running.tab().await?;
    tab.new_agent("Nina").await?;

    let profile = json!({
        "name": "Nina", "role": "", "instructions": "", "engine": "codex",
        "model": "fake", "shape": "leaf", "color": "green",
    });
    let taken = tab
        .refused(json!({"type": "createAgent", "profile": profile}))
        .await?;
    assert!(taken.contains("taken"), "{taken}");
    let nobody = tab.refused(create(&new_id(), "nobody", "oi")).await?;
    assert_eq!(nobody, "choose at least one agent");
    let missing = tab
        .refused(json!({"type": "open", "conversationId": "missing"}))
        .await?;
    assert!(missing.contains("conversation"), "{missing}");

    running.server.shutdown().await;
    Ok(())
}

/// What the screen relies on when the connection fell before a conversation was created.
#[tokio::test]
async fn a_conversation_not_created_yet_is_ignored_at_the_start() -> Result<()> {
    let running = Running::start().await?;
    let mut tab = running.tab().await?;
    let nina = tab.new_agent("Nina").await?;
    let id = new_id();

    let mut back = running
        .tab_with(json!({"type": "start", "open": [{"id": id}]}))
        .await?;
    let frames = back.done(create(&id, &nina, "echo oi")).await?;

    let types: Vec<_> = frames
        .iter()
        .map(|frame| frame["type"].as_str().unwrap_or_default())
        .filter(|kind| *kind != "workspace")
        .collect();
    assert_eq!(types.first(), Some(&"conversation"), "{types:?}");
    assert_eq!(types.last(), Some(&"reply"), "{types:?}");
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn an_agent_is_changed_and_removed() -> Result<()> {
    let running = Running::start().await?;
    let mut tab = running.tab().await?;
    let nina = tab.new_agent("Nina").await?;

    let profile = json!({
        "name": "Dora", "role": "Reviews", "instructions": "", "engine": "codex",
        "model": "fake", "shape": "leaf", "color": "green",
    });
    let request = tab
        .ask(json!({"type": "updateAgent", "agentId": nina, "profile": profile}))
        .await?;
    tab.workspace_where(|it| it["agents"][0]["name"] == "Dora")
        .await?;
    tab.ask(json!({"type": "removeAgent", "agentId": nina}))
        .await?;
    let workspace = tab
        .workspace_where(|it| it["agents"][0]["removed"] == true)
        .await?;

    assert_eq!(workspace["agents"][0]["engine"], "codex");
    assert!(request > 0);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn opening_in_the_middle_of_an_answer_gives_all_of_it() -> Result<()> {
    let running = Running::start().await?;
    let mut writer = running.tab().await?;
    let nina = writer.new_agent("Nina").await?;
    let expected = story(LONG);
    for _ in 0..ROUNDS {
        let id = new_id();
        let mut reader = running.tab().await?;
        writer
            .done(create(&id, &nina, &format!("echo {expected}")))
            .await?;
        writer.until(|frame| frame["type"] == "text").await?;

        let mut view = View::default();
        view.take_all(
            &id,
            &reader
                .done(json!({"type": "open", "conversationId": id}))
                .await?,
        );
        while view.messages.len() < 2 || view.messages[1].2 {
            view.take(&id, &reader.next().await?);
        }

        assert_eq!(view.answer(), Some(expected.as_str()));
        writer.until(is_closed).await?;
    }
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_tab_that_comes_back_misses_nothing() -> Result<()> {
    let running = Running::start().await?;
    let mut tab = running.tab().await?;
    let nina = tab.new_agent("Nina").await?;
    let expected = story(LONG);
    for round in 0..ROUNDS {
        let id = new_id();
        let mut view = View::default();
        view.take_all(
            &id,
            &tab.done(create(&id, &nina, &format!("echo {expected}")))
                .await?,
        );
        for _ in 0..round * 20 {
            let frame = tab.next().await?;
            view.take(&id, &frame);
            if is_closed(&frame) {
                break;
            }
        }
        let seen = tab.seen.clone();
        let start = tab.start_again(&[&id]);

        tab = running.tab_with(start).await?;
        tab.seen = seen;
        while view.messages.len() < 2 || view.messages[1].2 {
            let frame = tab.next().await?;
            ensure!(frame["type"] != "conversation", "read again: {frame}");
            view.take(&id, &frame);
        }

        assert_eq!(view.answer(), Some(expected.as_str()), "round {round}");
    }
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_connection_lost_between_two_snapshots_leaves_neither_behind() -> Result<()> {
    let running = Running::start().await?;
    let mut tab = running.tab().await?;
    let nina = tab.new_agent("Nina").await?;
    let ids = [new_id(), new_id()];
    for id in &ids {
        tab.done(create(id, &nina, "echo oi")).await?;
        tab.until(is_closed).await?;
    }
    // A tab that shows both but knows nothing of them, and falls after the first one arrives.
    let open = json!([{"id": ids[0]}, {"id": ids[1]}]);
    let mut falling = running
        .tab_with(json!({"type": "start", "open": open}))
        .await?;
    let mut views = [View::default(), View::default()];
    views[0].take(&ids[0], &falling.next().await?);
    let start = falling.start_again(&[&ids[0], &ids[1]]);
    drop(falling);

    let mut back = running.tab_with(start).await?;
    let frame = back.next().await?;
    views[1].take(&ids[1], &frame);

    assert_eq!(frame["conversation"]["id"], ids[1].as_str(), "{frame}");
    assert_eq!(views[0].answer(), Some("oi"));
    assert_eq!(views[1].answer(), Some("oi"));
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_tab_from_another_run_reads_it_whole() -> Result<()> {
    let running = Running::start().await?;
    let mut tab = running.tab().await?;
    let nina = tab.new_agent("Nina").await?;
    let id = new_id();
    tab.done(create(&id, &nina, "echo oi")).await?;
    tab.until(is_closed).await?;
    let start = tab.start_again(&[&id]);

    // Another run, and a number this run has not reached.
    let ahead = json!([{"id": id, "seq": 9_000_000}]);
    for start in [
        json!({"type": "start", "run": "other", "open": [{"id": id, "seq": 1}]}),
        json!({"type": "start", "run": tab.run, "open": ahead}),
    ] {
        let mut back = running.tab_with(start).await?;
        let frame = back.next().await?;
        assert_eq!(frame["type"], "conversation", "{frame}");
        assert_eq!(frame["conversation"]["messages"][1]["text"], "oi");
    }

    // The server starts again over the same data: the cookie still opens it.
    let Running {
        server,
        folders,
        cookie,
        ..
    } = running;
    server.shutdown().await;
    let again = Running::over(folders, PING_EVERY).await?;
    assert_eq!(again.cookie, cookie);
    let mut back = again.tab_with(start).await?;
    assert_ne!(back.run, tab.run);
    assert_eq!(back.next().await?["type"], "conversation");
    again.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn two_tabs_see_the_same() -> Result<()> {
    let running = Running::start().await?;
    let mut first = running.tab().await?;
    let nina = first.new_agent("Nina").await?;
    let id = new_id();
    first.done(create(&id, &nina, "echo um")).await?;
    first.until(is_closed).await?;
    let mut second = running
        .tab_with(json!({"type": "start", "open": [{"id": id}]}))
        .await?;

    first.done(send(&id, "echo dois tres")).await?;

    let one = first.until(is_closed).await?;
    let other = second.until(is_closed).await?;
    let changes = |frames: &[Value]| -> Vec<Value> {
        let numbered = frames.iter().filter(|frame| !frame["seq"].is_null());
        numbered
            .filter(|frame| frame["type"] != "conversation")
            .cloned()
            .collect()
    };
    let other = changes(&other);
    let one = changes(&one);
    assert!(other.ends_with(&one), "{one:?} {other:?}");
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_tab_that_says_nothing_is_closed() -> Result<()> {
    let running = Running::over(Folders::new()?, Duration::from_millis(100)).await?;
    let mut tab = running.tab().await?;
    let MaybeTlsStream::Plain(socket) = tab.socket.get_mut() else {
        bail!("not a plain socket");
    };

    // Read by hand, so that no ping is ever answered.
    let mut received = Vec::new();
    timeout(PATIENCE, socket.read_to_end(&mut received))
        .await
        .context("the server kept a silent tab")??;

    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_frame_that_makes_no_sense_closes_the_connection() -> Result<()> {
    let running = Running::start().await?;
    let big = "a".repeat(2 * 1024 * 1024);
    for bad in ["not json", r#"{"type":"send"}"#, big.as_str()] {
        let mut tab = running.tab().await?;
        // A frame too big may break the connection while it is still being sent.
        let _ = tab.socket.send(Message::Text(bad.into())).await;
        let code = tab.closing_code().await?;
        assert!(code.is_none_or(|code| code == 1008), "{code:?}");
    }
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn shutting_down_tells_the_tabs() -> Result<()> {
    let running = Running::start().await?;
    let mut tab = running.tab().await?;

    let (code, ()) = tokio::join!(tab.closing_code(), running.server.shutdown());

    assert_eq!(code?, Some(1001));
    Ok(())
}

#[tokio::test]
async fn only_who_received_the_link_gets_in() -> Result<()> {
    let running = Running::start().await?;
    let cookie = ("Cookie", running.cookie.as_str());
    let wrong = format!("anarchy={}", "0".repeat(64));

    for (path, headers) in [
        ("/", vec![]),
        ("/assets/app-1a2b.js", vec![]),
        ("/live", vec![]),
        ("/", vec![("Cookie", wrong.as_str())]),
        ("/enter?code=00", vec![]),
        ("/enter", vec![cookie]),
    ] {
        let answer = running.get(path, &headers).await?;
        assert_eq!(answer.status, 401, "{path}");
        assert!(answer.body.contains("link"), "{}", answer.body);
    }
    for host in ["evil.example", "127.0.0.1", "127.0.0.1:1"] {
        let answer = running.get("/", &[cookie, ("Host", host)]).await?;
        assert_eq!(answer.status, 403, "{host}");
        let answer = running.get(&running.enter, &[("Host", host)]).await?;
        assert_eq!(answer.status, 403, "{host}");
    }
    let localhost = running.host.replace("127.0.0.1", "localhost");
    let answer = running.get("/", &[cookie, ("Host", &localhost)]).await?;
    assert_eq!(answer.status, 200);

    let origin = format!("http://{}", running.host);
    for headers in [
        vec![("origin", origin.as_str())],
        vec![("cookie", wrong.as_str()), ("origin", origin.as_str())],
        vec![("cookie", running.cookie.as_str())],
        vec![
            ("cookie", running.cookie.as_str()),
            ("origin", "http://evil.example"),
        ],
        vec![("cookie", running.cookie.as_str()), ("origin", "null")],
    ] {
        let result = connect_async(running.upgrade(&headers)?).await;
        assert!(result.is_err(), "{headers:?}");
    }
    let posted = running.request("POST", "/", &[cookie]).await?;
    assert_eq!(posted.status, 405);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn files_come_from_the_web_folder_with_their_headers() -> Result<()> {
    let running = Running::start().await?;
    let cookie = ("Cookie", running.cookie.as_str());

    let page = running.get("/", &[cookie]).await?;
    assert_eq!((page.status, page.body.as_str()), (200, PAGE));
    for header in [
        "content-security-policy: default-src 'none';",
        "x-content-type-options: nosniff",
        "referrer-policy: no-referrer",
        "cache-control: no-cache",
        "content-type: text/html",
    ] {
        assert!(page.head.contains(header), "{header}: {}", page.head);
    }
    let script = running.get("/assets/app-1a2b.js", &[cookie]).await?;
    assert!(script.head.contains("max-age=31536000, immutable"));
    assert!(script.head.contains("content-type: text/javascript"));
    let refused = running.get("/", &[]).await?;
    assert!(refused.head.contains("content-security-policy"));

    for path in [
        "/../secret.txt",
        "/assets/../../secret.txt",
        "/%2e%2e/secret.txt",
        "/..%2fsecret.txt",
        "//etc/passwd",
        "/leak.txt",
        "/assets",
        "/nothing",
    ] {
        let answer = running.get(path, &[cookie]).await?;
        assert_eq!(answer.status, 404, "{path}");
        assert!(!answer.body.contains("not for the browser"), "{path}");
    }
    running.server.shutdown().await;
    Ok(())
}
