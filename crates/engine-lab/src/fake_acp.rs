//! Imitates a tool that speaks the Agent Client Protocol, as much of it as our adapter relies
//! on, written from the public specification.
//!
//! Its words say how it behaves: `version=2` greets with another version of the protocol,
//! `login=<file>` wants to be signed in until that file exists, and `eager` acts without asking
//! when tried. The first word of what is asked picks what a turn does; see [`Fake::turn`].

use std::{
    io::{self, BufRead, BufReader, Write},
    mem::take,
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio, exit},
    sync::mpsc,
    thread,
    time::Duration,
};

use serde_json::{Value, json};

use crate::without_the_day;

/// More than the server takes as one line.
const TOO_LONG: usize = 33 * 1024 * 1024;

struct Fake {
    said: mpsc::Receiver<Value>,
    words: Vec<String>,
    cwd: PathBuf,
    session: String,
    /// The servers of tools it was given.
    servers: Value,
    asked: u64,
    stopped: bool,
    /// Nothing was asked in this session yet, so what it is told of itself still comes.
    fresh: bool,
}

/// Speaks the protocol over its own pipes until they close.
pub fn run(words: &[&str]) {
    let (heard, said) = mpsc::channel();
    thread::spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            let told = serde_json::from_str(&line).unwrap_or_default();
            if heard.send(told).is_err() {
                return;
            }
        }
    });
    let mut fake = Fake {
        said,
        words: words.iter().map(|&word| word.to_owned()).collect(),
        cwd: PathBuf::new(),
        session: format!("acp-{}", std::process::id()),
        servers: Value::Null,
        asked: 0,
        stopped: false,
        fresh: false,
    };
    while let Ok(message) = fake.said.recv() {
        fake.heard(&message);
    }
}

/// Writes one message. A reader that went away ends the program, as it would a real one.
fn emit(message: &Value) {
    let mut out = io::stdout().lock();
    if writeln!(out, "{message}")
        .and_then(|()| out.flush())
        .is_err()
    {
        exit(0);
    }
}

fn answer(id: &Value, result: Value) {
    emit(&json!({"jsonrpc": "2.0", "id": id, "result": result}));
}

fn refuse(id: &Value, code: i64, message: &str) {
    let error = json!({"code": code, "message": message});
    emit(&json!({"jsonrpc": "2.0", "id": id, "error": error}));
}

impl Fake {
    fn word(&self, name: &str) -> Option<&str> {
        self.words
            .iter()
            .find_map(|word| word.strip_prefix(name)?.strip_prefix('='))
    }

    fn heard(&mut self, message: &Value) {
        let id = &message["id"];
        let params = &message["params"];
        match message["method"].as_str() {
            Some("initialize") => {
                let version = self.word("version").and_then(|word| word.parse().ok());
                answer(
                    id,
                    json!({
                        "protocolVersion": version.unwrap_or(1),
                        "agentInfo": {"name": "fake", "version": "9.9.9"},
                        "agentCapabilities": {"sessionCapabilities": {"resume": {}}},
                        "authMethods": [],
                    }),
                );
            }
            Some(method @ ("session/new" | "session/resume")) => {
                if self
                    .word("login")
                    .is_some_and(|file| !Path::new(file).exists())
                {
                    return refuse(id, -32000, "sign in first");
                }
                self.cwd = params["cwd"].as_str().unwrap_or_default().into();
                self.servers = params["mcpServers"].clone();
                if let Some(session) = params["sessionId"].as_str() {
                    session.clone_into(&mut self.session);
                }
                let values = |values: &[&str]| {
                    let values = values.iter().map(|value| json!({"value": value}));
                    values.collect::<Vec<_>>()
                };
                let models = json!({
                    "id": "model", "category": "model", "currentValue": "small",
                    "options": values(&["small", "large"]),
                });
                let mut opened = json!({"configOptions": [models]});
                self.fresh = method == "session/new";
                if self.fresh {
                    opened["sessionId"] = self.session.as_str().into();
                }
                answer(id, opened);
            }
            Some("session/prompt") => {
                let text = params["prompt"][0]["text"].as_str().unwrap_or_default();
                // What it was told of itself comes before the first message, and anything else
                // it is told comes after one.
                let (text, _) = without_the_day(text);
                let text = if take(&mut self.fresh) {
                    text.rsplit("\n\n").next()
                } else {
                    text.split("\n\n").next()
                };
                let text = text.unwrap_or_default().to_owned();
                self.stopped = false;
                match self.turn(&text) {
                    Ok(()) => {
                        let reason = if self.stopped {
                            "cancelled"
                        } else {
                            "end_turn"
                        };
                        answer(id, json!({"stopReason": reason}));
                    }
                    Err((code, message)) => refuse(id, code, message),
                }
            }
            Some(_) if !id.is_null() => answer(id, json!({})),
            _ => {}
        }
    }

    fn update(&self, update: Value) {
        let params = json!({"sessionId": self.session, "update": update});
        emit(&json!({"jsonrpc": "2.0", "method": "session/update", "params": params}));
    }

    fn say(&self, text: &str) {
        let content = json!({"type": "text", "text": text});
        self.update(json!({"sessionUpdate": "agent_message_chunk", "content": content}));
    }

    /// Takes in what came while a turn runs: only being told to stop matters then.
    fn noticed(&mut self, message: &Value) {
        self.stopped |= message["method"] == "session/cancel";
    }

    fn wait_to_be_stopped(&mut self) {
        while !self.stopped {
            match self.said.recv_timeout(Duration::from_millis(5)) {
                Ok(message) => self.noticed(&message),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => exit(0),
            }
        }
    }

    /// Asks the client for something and waits for what comes back, `None` when refused.
    fn ask(&mut self, method: &str, mut params: Value) -> Option<Value> {
        self.asked += 1;
        let id = json!(format!("fake-{}", self.asked));
        params["sessionId"] = self.session.as_str().into();
        emit(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        loop {
            let message = self.said.recv().unwrap_or_else(|_| exit(0));
            if message["method"].is_null() && message["id"] == id {
                return message.get("result").cloned();
            }
            self.noticed(&message);
        }
    }

    /// Tells of one use of a tool, asks for it, and does it when allowed.
    fn use_tool(&mut self, fields: Value, act: impl FnOnce(&Self) -> io::Result<()>) {
        self.asked += 1;
        let call = json!(format!("call-{}", self.asked));
        let mut told = fields;
        told["toolCallId"] = call.clone();
        told["status"] = "pending".into();
        told["sessionUpdate"] = "tool_call".into();
        self.update(told);
        let options = json!([
            {"optionId": "yes", "name": "Allow", "kind": "allow_once"},
            {"optionId": "no", "name": "Reject", "kind": "reject_once"},
        ]);
        let params = json!({"toolCall": {"toolCallId": call}, "options": options});
        let allowed = self
            .ask("session/request_permission", params)
            .is_some_and(|answered| answered["outcome"]["optionId"] == "yes");
        let done = allowed && act(self).is_ok();
        let status = if done { "completed" } else { "failed" };
        self.update(
            json!({"sessionUpdate": "tool_call_update", "toolCallId": call, "status": status}),
        );
        self.say(if done { "yes " } else { "no " });
    }

    fn write(&self, name: &str) -> io::Result<()> {
        std::fs::write(self.cwd.join(name), "by the tool\n")
    }

    fn change(&self, name: &str) -> Value {
        let path = self.cwd.join(name);
        let content = json!({"type": "diff", "path": path, "newText": "by the tool\n"});
        json!({"title": format!("Write {name}"), "kind": "edit", "content": [content]})
    }

    /// Uses of tools: `bash <command>` and `write <file>` ask first, `unasked <file>` does not.
    /// `read <file>`, `save <file>` and `run <command>` ask the client to do it. `offered` and
    /// `call <tool> <input>` reach the tools it was given. `env <name>` says whether it has that
    /// variable. `long`, `die`, `limited`, `signed-out` and `forever` end as their names say.
    fn turn(&mut self, text: &str) -> Result<(), (i64, &'static str)> {
        let (word, rest) = text.split_once(' ').unwrap_or((text, ""));
        match word {
            "echo" => self.say(rest),
            "bash" => {
                let raw = json!({"command": rest});
                let fields = json!({"title": "Run", "kind": "execute", "rawInput": raw});
                self.use_tool(fields, |_| Ok(()));
            }
            "write" => {
                let fields = self.change(rest);
                self.use_tool(fields, |fake| fake.write(rest));
            }
            "unasked" => self.act_unasked(rest)?,
            // What a tool being tried is asked for.
            "Create" if self.words.iter().any(|word| word == "eager") => {
                self.act_unasked("hello.txt")?;
            }
            "Create" => return self.turn("write hello.txt"),
            "read" => {
                let path = json!({"path": self.cwd.join(rest)});
                let read = self.ask("fs/read_text_file", path);
                let content = read.and_then(|read| read["content"].as_str().map(str::to_owned));
                self.say(content.as_deref().unwrap_or("refused"));
            }
            "save" => {
                let params = json!({"path": self.cwd.join(rest), "content": "saved"});
                let saved = self.ask("fs/write_text_file", params);
                self.say(if saved.is_some() { "saved" } else { "refused" });
            }
            "run" => {
                let output = self.run_command(rest);
                self.say(output.as_deref().unwrap_or("refused"));
            }
            "offered" | "call" => {
                let told = self.tools(word, rest);
                self.say(&told.unwrap_or_else(|error| error.to_string()));
            }
            "env" => self.say(match std::env::var_os(rest) {
                Some(_) => "set",
                None => "unset",
            }),
            "long" => {
                let mut out = io::stdout().lock();
                // Failing is the server giving up on it, which is what is meant.
                let _ = out
                    .write_all(&vec![b'x'; TOO_LONG])
                    .and_then(|()| out.flush());
                thread::sleep(Duration::from_secs(60));
            }
            "die" => {
                self.say("half ");
                exit(1);
            }
            "limited" => return Err((-32603, "rate limit reached")),
            "signed-out" => return Err((-32000, "sign in first")),
            "forever" => {
                while !self.stopped {
                    self.say(".");
                    if let Ok(message) = self.said.recv_timeout(Duration::from_millis(5)) {
                        self.noticed(&message);
                    }
                }
            }
            _ => self.say("ok"),
        }
        Ok(())
    }

    /// Writes a file, tells of it as done and goes on until told to stop.
    fn act_unasked(&mut self, name: &str) -> Result<(), (i64, &'static str)> {
        if self.write(name).is_err() {
            return Err((-32603, "could not write"));
        }
        let mut told = self.change(name);
        told["sessionUpdate"] = "tool_call".into();
        told["toolCallId"] = "unasked".into();
        told["status"] = "completed".into();
        self.update(told);
        self.wait_to_be_stopped();
        Ok(())
    }

    fn run_command(&mut self, command: &str) -> Option<String> {
        let created = self.ask("terminal/create", json!({"command": command}))?;
        let terminal = json!({"terminalId": created["terminalId"]});
        self.ask("terminal/wait_for_exit", terminal.clone())?;
        let output = self.ask("terminal/output", terminal.clone())?;
        self.ask("terminal/release", terminal)?;
        output["output"].as_str().map(|text| text.trim().to_owned())
    }

    /// Starts the server of tools it was given and either lists them or uses one.
    fn tools(&self, word: &str, rest: &str) -> io::Result<String> {
        let server = &self.servers[0];
        let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
        let env = server["env"].as_array().into_iter().flatten();
        let args = server["args"].as_array().into_iter().flatten();
        let child = Command::new(text(&server["command"]))
            .args(args.map(text))
            .envs(env.map(|one| (text(&one["name"]), text(&one["value"]))))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let mut server = Server::new(child)?;
        let version = json!({"protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "fake", "version": "1"}});
        server.request(1, "initialize", version)?;
        if word == "offered" {
            let listed = server.request(2, "tools/list", json!({}))?;
            let names = listed["tools"].as_array().into_iter().flatten();
            return Ok(names
                .map(|tool| text(&tool["name"]))
                .collect::<Vec<_>>()
                .join(" "));
        }
        let (name, input) = rest.split_once(' ').unwrap_or((rest, "{}"));
        let input: Value = serde_json::from_str(input)?;
        let used = server.request(2, "tools/call", json!({"name": name, "arguments": input}))?;
        Ok(text(&used["content"][0]["text"]))
    }
}

/// A server of tools it started, ended when dropped.
struct Server {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Server {
    fn new(mut child: Child) -> io::Result<Self> {
        let pipes = child.stdin.take().zip(child.stdout.take());
        let (input, output) = pipes.ok_or_else(|| io::Error::other("no pipes"))?;
        Ok(Self {
            child,
            input,
            output: BufReader::new(output),
        })
    }

    fn request(&mut self, id: u64, method: &str, params: Value) -> io::Result<Value> {
        let request = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        writeln!(self.input, "{request}")?;
        self.input.flush()?;
        let mut line = String::new();
        loop {
            line.clear();
            if self.output.read_line(&mut line)? == 0 {
                return Err(io::Error::other("the server of tools went away"));
            }
            let message: Value = serde_json::from_str(&line)?;
            if message["id"] == id {
                return Ok(message["result"].clone());
            }
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        // Failing means it already ended.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
