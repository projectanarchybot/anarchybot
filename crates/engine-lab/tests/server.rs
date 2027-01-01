//! The whole server, with a real socket and the fake command line tool.

#[path = "server/access.rs"]
mod access;
#[path = "server/anywhere.rs"]
mod anywhere;
#[path = "server/assistant.rs"]
mod assistant;
#[path = "server/automations.rs"]
mod automations;
#[path = "server/awake.rs"]
mod awake;
#[path = "server/backups.rs"]
mod backups;
#[path = "server/between.rs"]
mod between;
#[path = "server/browser.rs"]
mod browser;
#[path = "server/calls.rs"]
mod calls;
#[path = "server/car.rs"]
mod car;
#[path = "server/care.rs"]
mod care;
#[path = "server/chats.rs"]
mod chats;
#[path = "server/codes.rs"]
mod codes;
#[path = "server/conversation_more.rs"]
mod conversation_more;
#[path = "server/conversations.rs"]
mod conversations;
#[path = "server/copies.rs"]
mod copies;
#[path = "server/entering.rs"]
mod entering;
#[path = "server/entry.rs"]
mod entry;
#[path = "server/faces.rs"]
mod faces;
#[path = "server/files.rs"]
mod files;
#[path = "server/forms.rs"]
mod forms;
#[path = "server/general.rs"]
mod general;
#[path = "server/groups.rs"]
mod groups;
#[path = "server/health.rs"]
mod health;
#[path = "server/history.rs"]
mod history;
#[path = "server/https.rs"]
mod https;
#[path = "server/inside.rs"]
mod inside;
#[path = "server/items.rs"]
mod items;
#[path = "server/jump.rs"]
mod jump;
#[path = "server/listing.rs"]
mod listing;
#[path = "server/memory.rs"]
mod memory;
#[path = "server/mending.rs"]
mod mending;
#[path = "server/moving.rs"]
mod moving;
#[path = "server/notices.rs"]
mod notices;
#[path = "server/noting.rs"]
mod noting;
#[path = "server/oauth.rs"]
mod oauth;
#[path = "server/one_touch.rs"]
mod one_touch;
#[path = "server/pages.rs"]
mod pages;
#[path = "server/people.rs"]
mod people;
#[path = "server/permissions.rs"]
mod permissions;
#[path = "server/person_data.rs"]
mod person_data;
#[path = "server/places.rs"]
mod places;
#[path = "server/preparing.rs"]
mod preparing;
#[path = "server/preview.rs"]
mod preview;
#[path = "server/projects.rs"]
mod projects;
#[path = "server/refusals.rs"]
mod refusals;
#[path = "server/removal.rs"]
mod removal;
#[path = "server/reports.rs"]
mod reports;
#[path = "server/routines.rs"]
mod routines;
#[path = "server/settings.rs"]
mod settings;
#[path = "server/shared_files.rs"]
mod shared_files;
#[path = "server/sites.rs"]
mod sites;
#[path = "server/skills.rs"]
mod skills;
#[path = "server/team.rs"]
mod team;
#[path = "server/teamwork.rs"]
mod teamwork;
#[path = "server/terminal.rs"]
mod terminal;
#[path = "server/ties.rs"]
mod ties;
#[path = "server/tools.rs"]
mod tools;
#[path = "server/tying.rs"]
mod tying;
#[path = "server/usage_map.rs"]
mod usage_map;
#[path = "server/versions.rs"]
mod versions;
#[path = "server/visits.rs"]
mod visits;
#[path = "server/way.rs"]
mod way;

use std::{
    collections::HashMap,
    fs,
    net::Ipv4Addr,
    path::{Path, PathBuf},
    time::Duration,
};

use anarchy_platform::{
    files::{canonicalize, symlink},
    program,
};
use anarchy_server::{
    AnywhereSetting, Config, PING_EVERY, Programs, ReportsSetting, Server, Uninstall, Updates,
    UsageMapSetting,
};
use anyhow::{Context, Result, bail, ensure};
use engine_lab::{install_fake, wire_profile as profile};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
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

/// The shell of the terminals: the plain one of each system.
fn shell() -> PathBuf {
    if cfg!(windows) {
        program::default_shell()
    } else {
        "/bin/sh".into()
    }
}

/// Where a server keeps its things, so that it can be started again over them.
struct Folders {
    root: TempDir,
    /// Where Telegram and a push service of ours answer, for the tests of the notices.
    away: Option<String>,
}

impl Folders {
    fn new() -> Result<Self> {
        let root = tempfile::tempdir()?;
        for folder in ["project", "web/assets"] {
            fs::create_dir_all(root.path().join(folder))?;
        }
        fs::write(root.path().join("web/index.html"), PAGE)?;
        fs::write(root.path().join("web/assets/app-1a2b.js"), "let a")?;
        fs::write(root.path().join("secret.txt"), "not for the browser")?;
        symlink(
            &root.path().join("secret.txt"),
            &root.path().join("web/leak.txt"),
        )?;
        // Each tool under its own name, so that each has its own account.
        for tool in ["claude", "codex"] {
            let fake = Path::new(env!("CARGO_BIN_EXE_fake-cli"));
            install_fake(fake, root.path(), tool)?;
        }
        Ok(Self { root, away: None })
    }

    /// Takes away one of the tools.
    fn uninstall(&self, tool: &str) -> std::io::Result<()> {
        let program = self.root.path().join(tool);
        fs::remove_file(program.with_extension(std::env::consts::EXE_EXTENSION))
    }

    fn config(&self, ping_every: Duration) -> Config {
        // A Windows runner names its temporary folder by the short name, and the server shows
        // paths under the home folder by the long one.
        let root = canonicalize(self.root.path()).unwrap_or_else(|_| self.root.path().to_owned());
        let path = |name: &str| root.join(name);
        Config {
            port: 0,
            listen: Ipv4Addr::LOCALHOST.into(),
            address: None,
            preview_port: None,
            preview_address: None,
            shell: shell(),
            find: "find".into(),
            data: path("data"),
            files: None,
            project: path("project"),
            assistant: None,
            home: Some(root.clone()),
            web: Some(path("web")),
            programs: Programs {
                claude: path("claude"),
                codex: path("codex"),
            },
            accounts: None,
            sign_in_with: None,
            keys_only: false,
            included_ai: None,
            tools: None,
            tool_runner: None,
            tool_bridge: None,
            search_tools: false,
            ping_every,
            telegram_api: self.away.clone(),
            whatsapp_api: self.away.clone(),
            slack_api: self.away.as_deref().map(|away| format!("{away}/slack/api")),
            discord_api: self.away.as_deref().map(|away| format!("{away}/discord")),
            google: None,
            vault_programs: None,
            found_servers: None,
            push_service: self.away.clone(),
            browser: None,
            browser_releases: None,
            browser_data: None,
            browser_sandbox: true,
            voice: None,
            updates: Updates::default(),
            // Never the real service: who tries the accounts imitates one.
            anywhere: AnywhereSetting {
                off: true,
                ..AnywhereSetting::default()
            },
            usage_map: UsageMapSetting::default(),
            reports: ReportsSetting::default(),
            maker: None,
            https: None,
            autostart: None,
            awake: None,
            internet: Vec::new(),
            uninstall: Uninstall::default(),
        }
    }
}

/// A request to whatever listens at `host`, named as such unless a header says otherwise.
async fn exchange(
    host: &str,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &[u8],
) -> Result<Answer> {
    let socket = TcpStream::connect(host).await?;
    exchange_over(socket, host, method, path, headers, body).await
}

/// The same over a connection already made.
async fn exchange_over(
    mut socket: impl AsyncRead + AsyncWrite + Unpin,
    host: &str,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &[u8],
) -> Result<Answer> {
    let mut request = format!("{method} {path} HTTP/1.1\r\nConnection: close\r\n");
    if !headers.iter().any(|(name, _)| *name == "Host") {
        request.push_str(&format!("Host: {host}\r\n"));
    }
    for (name, value) in headers {
        request.push_str(&format!("{name}: {value}\r\n"));
    }
    if !body.is_empty() {
        request.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    request.push_str("\r\n");
    socket.write_all(request.as_bytes()).await?;
    socket.write_all(body).await?;
    let mut answer = Vec::new();
    timeout(PATIENCE, socket.read_to_end(&mut answer)).await??;
    let answer = String::from_utf8_lossy(&answer);
    let (head, body) = answer.split_once("\r\n\r\n").context("not an answer")?;
    let status = head.split(' ').nth(1).context("no status")?.parse()?;
    Ok(Answer {
        status,
        raw_head: head.to_owned(),
        head: head.to_lowercase(),
        body: body.to_owned(),
    })
}

/// The request that opens the socket of a tab.
fn upgrade(host: &str, headers: &[(&'static str, &str)]) -> Result<http::Request<()>> {
    let mut request = format!("ws://{host}/live").into_client_request()?;
    for (name, value) in headers {
        request.headers_mut().insert(*name, value.parse()?);
    }
    Ok(request)
}

/// Enters by the path of the printed link, and returns the cookie of who came in.
async fn entered(host: &str, path: &str) -> Result<String> {
    let entered = exchange(host, "GET", path, &[], b"").await?;
    ensure!(entered.status == 303, "did not get in: {}", entered.status);
    entered.cookie()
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
    /// As it came, for the values that care about case.
    raw_head: String,
    /// Lower case.
    head: String,
    body: String,
}

impl Answer {
    /// The `name=value` of the cookie it sets.
    fn cookie(&self) -> Result<String> {
        let line = self
            .raw_head
            .lines()
            .find(|line| line.to_lowercase().starts_with("set-cookie: "))
            .context("no cookie")?;
        let value = line["set-cookie: ".len()..].split(';').next();
        Ok(value.context("an empty cookie")?.to_owned())
    }
}

impl Running {
    async fn start() -> Result<Self> {
        Self::over(Folders::new()?, PING_EVERY).await
    }

    async fn over(folders: Folders, ping_every: Duration) -> Result<Self> {
        let config = folders.config(ping_every);
        Self::configured(folders, config).await
    }

    async fn configured(folders: Folders, config: Config) -> Result<Self> {
        let port = config.port;
        let server = Server::start(config).await?;
        let link = server.link();
        let (address, path) = link
            .split_once("/enter")
            .context("the link does not enter")?;
        // With an address of the web, the link does not say where this machine answers.
        let host = match port {
            0 => address
                .strip_prefix("http://")
                .context("not local")?
                .to_owned(),
            port => format!("127.0.0.1:{port}"),
        };
        let mut running = Self {
            host,
            enter: format!("/enter{path}"),
            cookie: String::new(),
            server,
            folders,
        };
        running.cookie = entered(&running.host, &running.enter).await?;
        Ok(running)
    }

    /// Stopped, and started again over the same data.
    async fn restarted(self) -> Result<Self> {
        let Running {
            server, folders, ..
        } = self;
        server.shutdown().await;
        Self::over(folders, PING_EVERY).await
    }

    /// One request written by hand, to say exactly what is meant.
    async fn request(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: impl AsRef<[u8]>,
    ) -> Result<Answer> {
        exchange(&self.host, method, path, headers, body.as_ref()).await
    }

    async fn get(&self, path: &str, headers: &[(&str, &str)]) -> Result<Answer> {
        self.request("GET", path, headers, "").await
    }

    fn upgrade(&self, headers: &[(&'static str, &str)]) -> Result<http::Request<()>> {
        upgrade(&self.host, headers)
    }

    /// A tab that has not said `start` yet.
    async fn connect(&self) -> Result<Tab> {
        self.connect_as(&self.cookie).await
    }

    /// A tab of the browser with this cookie.
    async fn connect_as(&self, cookie: &str) -> Result<Tab> {
        Tab::open(&self.host, cookie).await
    }

    async fn tab_with(&self, start: Value) -> Result<Tab> {
        self.connect().await?.begun(start).await
    }
    async fn tab(&self) -> Result<Tab> {
        self.tab_with(json!({"type": "start", "open": []})).await
    }
}

/// A server, the owner in a tab of it, and the id of a bot they made.
async fn with_nina() -> Result<(Running, Tab, String)> {
    let running = Running::start().await?;
    let mut tab = running.tab().await?;
    let nina = tab.new_agent("Nina").await?;
    Ok((running, tab, nina))
}

/// A server with the owner in a tab of it and Bia, of the house, in another: with the cookie of
/// Bia and what the server said of them.
async fn with_bia() -> Result<(Running, Tab, String, Tab, Value)> {
    let running = Running::start().await?;
    let mut owner = running.tab().await?;
    let cookie = running.joined(&mut owner, "Bia", "member").await?;
    let (bia, me) = running.greeted(&cookie).await?;
    Ok((running, owner, cookie, bia, me))
}

/// A server with the imitated voice, on, and a tab of it.
async fn voiced() -> Result<(Running, Tab)> {
    let folders = Folders::new()?;
    let mut config = folders.config(PING_EVERY);
    config.voice = Some(env!("CARGO_BIN_EXE_fake-voice").into());
    let running = Running::configured(folders, config).await?;
    let mut tab = running.tab().await?;
    tab.done(json!({"type": "voiceInstall", "english": false}))
        .await?;
    tab.workspace_where(|it| it["calls"] == true).await?;
    Ok((running, tab))
}

struct Tab {
    socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
    requests: u64,
    run: String,
    /// The latest number seen of each conversation.
    seen: HashMap<String, u64>,
    /// The latest one that came.
    workspace: Value,
}

impl Tab {
    /// A tab of the browser with this cookie, at the server that answers at `host`.
    async fn open(host: &str, cookie: &str) -> Result<Self> {
        let origin = format!("http://{host}");
        let request = upgrade(host, &[("cookie", cookie), ("origin", &origin)])?;
        let (socket, _) = connect_async(request).await?;
        Ok(Self::over(socket))
    }

    /// A tab over a socket already open, which has not said `start`.
    fn over(socket: WebSocketStream<MaybeTlsStream<TcpStream>>) -> Self {
        Self {
            socket,
            requests: 0,
            run: String::new(),
            seen: HashMap::new(),
            workspace: Value::Null,
        }
    }

    /// Says `start` and reads the greeting.
    async fn begun(mut self, start: Value) -> Result<Self> {
        self.say(start).await?;
        let welcome = self.next().await?;
        ensure!(welcome["type"] == "welcome", "first came {welcome}");
        self.run = welcome["run"].as_str().context("no run")?.to_owned();
        // The order the person gave comes first, so that no list is drawn and then moved.
        let order = self.next().await?;
        ensure!(order["type"] == "arranged", "then came {order}");
        let background = self.next().await?;
        ensure!(background["type"] == "background", "then came {background}");
        let workspace = self.next().await?;
        ensure!(workspace["type"] == "workspace", "then came {workspace}");
        Ok(self)
    }

    /// The next frame about a conversation: the workspace may change at any time, and a tab
    /// that only was greeted still has to read what comes as it opens.
    async fn next_change(&mut self) -> Result<Value> {
        loop {
            let frame = self.next().await?;
            if !["workspace", "arranged", "background"]
                .iter()
                .any(|kind| frame["type"] == *kind)
            {
                return Ok(frame);
            }
        }
    }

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

    /// How the server ended the connection: `None` when it gave no reason.
    async fn closing_code(&mut self) -> Result<Option<u16>> {
        loop {
            match timeout(PATIENCE, self.socket.next()).await? {
                Some(Ok(Message::Ping(_))) => {}
                Some(Ok(Message::Text(text)))
                    if text.contains(r#""type":"workspace""#)
                        || text.contains(r#""type":"arranged""#) => {}
                Some(Ok(Message::Close(close))) => {
                    return Ok(close.map(|close| close.code.into()));
                }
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
                if frame["type"] == "workspace" {
                    self.workspace.clone_from(&frame["workspace"]);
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

    /// Sends a command and reads up to its reply.
    async fn answered(&mut self, command: Value) -> Result<Vec<Value>> {
        let request = self.ask(command).await?;
        self.until(|frame| frame["request"] == request).await
    }

    /// Sends a command and waits for its reply, which must not be an error.
    async fn done(&mut self, command: Value) -> Result<Vec<Value>> {
        let frames = self.answered(command).await?;
        let reply = frames.last().context("no reply")?;
        ensure!(reply["error"].is_null(), "refused: {reply}");
        Ok(frames)
    }

    async fn refused(&mut self, command: Value) -> Result<String> {
        Ok(self.refusal(command).await?.0)
    }

    /// The text and the reason of a command that must be refused.
    async fn refusal(&mut self, command: Value) -> Result<(String, String)> {
        let frames = self.answered(command).await?;
        let reply = frames.last().context("no reply")?;
        let text = |name: &str| reply[name].as_str().map(str::to_owned);
        let error = text("error").context("it was accepted")?;
        Ok((error, text("reason").context("no reason")?))
    }

    /// Waits until the workspace is as expected, whether it already came or not.
    async fn workspace_where(&mut self, matches: impl Fn(&Value) -> bool) -> Result<Value> {
        while !matches(&self.workspace) {
            self.next().await?;
        }
        Ok(self.workspace.clone())
    }

    /// Follows a conversation until the view is as expected.
    async fn read_until(
        &mut self,
        id: &str,
        view: &mut View,
        matches: impl Fn(&View) -> bool,
    ) -> Result<()> {
        while !matches(view) {
            let frame = self.next().await?;
            view.take(id, &frame);
        }
        Ok(())
    }

    /// Follows a conversation until it has so many messages, all of them whole.
    async fn whole(&mut self, id: &str, view: &mut View, messages: usize) -> Result<()> {
        self.read_until(id, view, |view| view.is_whole(messages))
            .await
    }

    /// Sends a command and follows its conversation until it has so many whole messages.
    async fn converse(
        &mut self,
        id: &str,
        view: &mut View,
        command: Value,
        messages: usize,
    ) -> Result<()> {
        view.take_all(id, &self.done(command).await?);
        self.whole(id, view, messages).await
    }

    async fn new_agent(&mut self, name: &str) -> Result<String> {
        self.done(create_agent(&new_id(), &profile(name, "claude")))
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

fn create_agent(id: &str, profile: &Value) -> Value {
    json!({"type": "createAgent", "agentId": id, "profile": profile})
}

/// The first bot of whoever asks, with the conversation where it greets.
fn start_assistant(agent: &str, conversation: &str) -> Value {
    json!({"type": "startAssistant", "agentId": agent, "conversationId": conversation,
        "messageId": new_id(), "name": "Lia", "role": "Ajudar", "instructions": "Ajude.",
        "shape": "shield", "color": "violet", "greeting": "Oi, aqui é Lia."})
}

/// How a person has the program, as the workspace tells it.
fn mode_of<'a>(workspace: &'a Value, person: &str) -> Option<&'a Value> {
    let modes = workspace["modes"].as_array()?;
    modes.iter().find(|mode| mode["personId"] == person)
}

/// A message with an id of its own.
fn written(text: &str) -> Value {
    json!({"id": uuid::Uuid::new_v4().to_string(), "text": text})
}

impl Tab {
    /// What the reply to a command carries under a name.
    async fn reply_to(&mut self, command: Value, field: &str) -> Result<Value> {
        let frames = self.done(command).await?;
        Ok(frames.last().context("no reply")?[field].clone())
    }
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

    fn is_whole(&self, messages: usize) -> bool {
        self.messages.len() == messages && self.messages.iter().all(|one| !one.2)
    }

    /// The text of the answer to the first message.
    fn answer(&self) -> Option<&str> {
        self.messages.get(1).map(|one| one.1.as_str())
    }
}

/// Words that show any gap or repetition.
fn story(words: usize) -> String {
    (0..words).map(|n| format!("w{n} ")).collect()
}

/// An answer long enough to be caught in the middle.
const LONG: usize = 1500;

/// A server, a tab and an agent to talk to: how most tests begin.
struct Team {
    running: Running,
    tab: Tab,
    nina: String,
}

impl Team {
    async fn start() -> Result<Self> {
        let running = Running::start().await?;
        let mut tab = running.tab().await?;
        let nina = tab.new_agent("Nina").await?;
        Ok(Self { running, tab, nina })
    }

    /// A conversation whose first answer has ended.
    async fn answered(&mut self, text: &str) -> Result<(String, View)> {
        let id = new_id();
        let mut view = View::default();
        let command = create(&id, &self.nina, text);
        self.tab.converse(&id, &mut view, command, 2).await?;
        Ok((id, view))
    }
}

#[tokio::test]
async fn a_message_goes_the_whole_way() -> Result<()> {
    let Team {
        running,
        mut tab,
        nina,
    } = Team::start().await?;
    let id = new_id();

    let frames = tab.done(create(&id, &nina, "echo bom dia")).await?;
    let snapshot = frames
        .iter()
        .find(|frame| frame["type"] == "conversation")
        .context("the snapshot comes before the reply")?;
    assert_eq!(snapshot["conversation"]["title"], "echo bom dia");

    let mut view = View::default();
    view.take_all(&id, &frames);
    tab.whole(&id, &mut view, 2).await?;
    assert_eq!(view.answer(), Some("bom dia"));

    let workspace = tab
        .workspace_where(|it| it["conversations"][0]["latest"] == "Nina: bom dia")
        .await?;
    assert_eq!(workspace["project"]["name"], "project");
    assert_eq!(workspace["conversations"][0]["id"], id.as_str());
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn what_is_said_during_an_answer_reaches_it() -> Result<()> {
    let Team {
        running,
        mut tab,
        nina,
    } = Team::start().await?;
    let id = new_id();
    let mut frames = tab.done(create(&id, &nina, "hear")).await?;
    let has = |frames: &[Value], piece: &str| {
        frames.iter().any(|frame| frame.to_string().contains(piece))
    };
    if !has(&frames, "waiting ") {
        frames.extend(
            tab.until(|frame| frame.to_string().contains("waiting "))
                .await?,
        );
    }

    let said = written("mais isto");
    let steer = json!({
        "type": "steer", "conversationId": id, "agentId": nina, "message": said,
    });
    let mut frames = tab.done(steer).await?;
    let is_answer = |frame: &Value| frame["type"] == "text" && frame["text"] == "mais isto";
    if !frames.iter().any(is_answer) {
        frames.extend(tab.until(is_answer).await?);
    }

    let marked = frames.iter().find(|frame| frame["type"] == "marked");
    let marked = marked.context("not marked")?;
    assert_eq!(marked["messageId"], said["id"]);
    assert_eq!(marked["readBy"], nina.as_str());
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_repeated_command_changes_nothing() -> Result<()> {
    let Team {
        running,
        mut tab,
        nina,
    } = Team::start().await?;
    let id = new_id();
    let mut view = View::default();
    let first = create(&id, &nina, "echo um");
    tab.converse(&id, &mut view, first.clone(), 2).await?;
    let second = send(&id, "echo dois");
    tab.converse(&id, &mut view, second.clone(), 4).await?;

    tab.done(first.clone()).await?;
    tab.done(second).await?;
    // The same message under another conversation creates nothing.
    let mut elsewhere = first;
    elsewhere["conversationId"] = new_id().into();
    tab.done(elsewhere).await?;
    let listed = &running.tab().await?.workspace["conversations"];
    assert_eq!(listed.as_array().map(Vec::len), Some(1));
    let frames = tab
        .done(json!({"type": "open", "conversationId": id}))
        .await?;

    assert!(frames.iter().any(|frame| frame["type"] == "conversation"));
    view.take_all(&id, &frames);
    let texts: Vec<_> = view.messages.iter().map(|one| one.1.as_str()).collect();
    assert_eq!(texts, ["echo um", "um", "echo dois", "dois"]);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn older_messages_come_in_pages() -> Result<()> {
    let mut team = Team::start().await?;
    let (id, mut view) = team.answered("echo 0").await?;
    let Team {
        running, mut tab, ..
    } = team;
    for n in 1..10 {
        let command = send(&id, &format!("echo {n}"));
        tab.converse(&id, &mut view, command, 2 * (n + 1)).await?;
    }
    let frames = tab
        .done(json!({"type": "open", "conversationId": id}))
        .await?;
    let conversation = &frames
        .iter()
        .find(|frame| frame["type"] == "conversation")
        .context("no snapshot")?["conversation"];
    assert_eq!(conversation["hasOlder"], true);
    assert_eq!(conversation["messages"].as_array().map(Vec::len), Some(15));
    let before = &conversation["messages"][0]["id"];
    let frames = tab
        .done(json!({"type": "older", "conversationId": id, "before": before}))
        .await?;

    let older = &frames.last().context("no reply")?["older"];
    assert_eq!(older["hasOlder"], false);
    assert_eq!(older["messages"].as_array().map(Vec::len), Some(5));
    assert_eq!(older["messages"][0]["text"], "echo 0");
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn what_the_person_can_correct_is_told() -> Result<()> {
    let running = Running::start().await?;
    let mut tab = running.tab().await?;
    tab.new_agent("Nina").await?;

    let taken = tab
        .refused(create_agent(&new_id(), &profile("Nina", "codex")))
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
    let Team { running, nina, .. } = Team::start().await?;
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
    // The first one is the main bot of the owner, which stays.
    tab.new_agent("Lia").await?;
    let nina = tab.new_agent("Nina").await?;
    let is_it = |agent: &&Value| agent["id"] == nina.as_str();
    let kept = |workspace: &Value| workspace["agents"].as_array()?.iter().find(is_it).cloned();

    let profile = profile("Dora", "codex");
    tab.ask(json!({"type": "updateAgent", "agentId": nina, "profile": profile}))
        .await?;
    tab.workspace_where(|it| kept(it).is_some_and(|agent| agent["name"] == "Dora"))
        .await?;
    tab.ask(json!({"type": "removeAgent", "agentId": nina}))
        .await?;
    let workspace = tab
        .workspace_where(|it| kept(it).is_some_and(|agent| agent["removed"] == true))
        .await?;

    assert_eq!(kept(&workspace).context("no agent")?["engine"], "codex");
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn opening_in_the_middle_of_an_answer_gives_all_of_it() -> Result<()> {
    let Team {
        running,
        tab: mut writer,
        nina,
    } = Team::start().await?;
    let expected = story(LONG);
    for _ in 0..ROUNDS {
        let id = new_id();
        let mut reader = running.tab().await?;
        let mut written = View::default();
        let command = create(&id, &nina, &format!("echo {expected}"));
        written.take_all(&id, &writer.done(command).await?);
        writer
            .read_until(&id, &mut written, |view| {
                view.answer().is_some_and(|text| !text.is_empty())
            })
            .await?;

        let mut view = View::default();
        let open = json!({"type": "open", "conversationId": id});
        reader.converse(&id, &mut view, open, 2).await?;

        assert_eq!(view.answer(), Some(expected.as_str()));
        writer.whole(&id, &mut written, 2).await?;
    }
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_tab_that_comes_back_misses_nothing() -> Result<()> {
    let Team {
        running,
        mut tab,
        nina,
    } = Team::start().await?;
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
            if view.is_whole(2) {
                break;
            }
            let frame = tab.next().await?;
            view.take(&id, &frame);
        }
        let seen = tab.seen.clone();
        let start = tab.start_again(&[&id]);

        tab = running.tab_with(start).await?;
        tab.seen = seen;
        while !view.is_whole(2) {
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
    let mut team = Team::start().await?;
    let ids = [
        team.answered("echo oi").await?.0,
        team.answered("echo oi").await?.0,
    ];
    let running = team.running;
    // A tab that shows both but knows nothing of them, and falls after the first one arrives.
    let open = json!([{"id": ids[0]}, {"id": ids[1]}]);
    let mut falling = running
        .tab_with(json!({"type": "start", "open": open}))
        .await?;
    let mut views = [View::default(), View::default()];
    views[0].take(&ids[0], &falling.next_change().await?);
    let start = falling.start_again(&[&ids[0], &ids[1]]);
    drop(falling);

    let mut back = running.tab_with(start).await?;
    let frame = back.next_change().await?;
    views[1].take(&ids[1], &frame);

    assert_eq!(frame["conversation"]["id"], ids[1].as_str(), "{frame}");
    assert_eq!(views[0].answer(), Some("oi"));
    assert_eq!(views[1].answer(), Some("oi"));
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_tab_from_another_run_reads_it_whole() -> Result<()> {
    let mut team = Team::start().await?;
    let (id, _) = team.answered("echo oi").await?;
    let Team { running, tab, .. } = team;
    let start = tab.start_again(&[&id]);

    // Another run, and a number this run has not reached.
    let ahead = json!([{"id": id, "seq": 9_000_000}]);
    for start in [
        json!({"type": "start", "run": "other", "open": [{"id": id, "seq": 1}]}),
        json!({"type": "start", "run": tab.run, "open": ahead}),
    ] {
        let mut back = running.tab_with(start).await?;
        let frame = back.next_change().await?;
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
    let mut back = again.connect_as(&cookie).await?.begun(start).await?;
    assert_ne!(back.run, tab.run);
    assert_eq!(back.next_change().await?["type"], "conversation");
    again.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn two_tabs_see_the_same() -> Result<()> {
    let mut team = Team::start().await?;
    let (id, mut first_view) = team.answered("echo um").await?;
    let Team {
        running,
        tab: mut first,
        ..
    } = team;
    let mut second = running
        .tab_with(json!({"type": "start", "open": [{"id": id}]}))
        .await?;

    first
        .converse(&id, &mut first_view, send(&id, "echo dois tres"), 4)
        .await?;

    let mut second_view = View::default();
    second.whole(&id, &mut second_view, 4).await?;
    assert_eq!(first_view.messages, second_view.messages);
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
async fn only_who_entered_reaches_the_server() -> Result<()> {
    let running = Running::start().await?;
    let cookie = ("Cookie", running.cookie.as_str());
    let (name, _) = running.cookie.split_once('=').context("no name")?;
    let wrong = format!("{name}={}", "0".repeat(64));

    for (path, headers) in [
        ("/live", vec![]),
        ("/live", vec![("Cookie", wrong.as_str())]),
        ("/session", vec![]),
        ("/session", vec![("Cookie", wrong.as_str())]),
        ("/enter?code=00", vec![]),
        ("/enter", vec![cookie]),
    ] {
        let answer = running.get(path, &headers).await?;
        assert_eq!(answer.status, 401, "{path}");
    }
    assert_eq!(running.get("/session", &[cookie]).await?.status, 204);
    // The page and its files are for anyone on this machine.
    for path in ["/", "/assets/app-1a2b.js"] {
        assert_eq!(running.get(path, &[]).await?.status, 200, "{path}");
    }
    for host in ["evil.example", "127.0.0.1", "127.0.0.1:1"] {
        for path in ["/", "/session", &running.enter] {
            let answer = running.get(path, &[cookie, ("Host", host)]).await?;
            assert_eq!(answer.status, 403, "{host} {path}");
        }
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
    let posted = running.request("POST", "/", &[cookie], "").await?;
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
    let refused = running.get("/live", &[]).await?;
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
