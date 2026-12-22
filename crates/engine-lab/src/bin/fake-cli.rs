//! Imitates the parts of Claude Code and Codex that the engine relies on.
//!
//! It runs as Codex when started with `app-server`, and as Claude Code otherwise. The first word
//! of the prompt picks what the turn does; see [`Turn::run`]. It also answers for the version and
//! the account, which are kept in files next to the program it was started as.

use std::{
    collections::HashMap,
    fs,
    io::{self, BufRead, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio, exit},
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use engine_lab::{LOST_SESSIONS, unix_nanos};
use serde_json::{Value, json};

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let words: Vec<&str> = args.iter().skip(1).map(String::as_str).collect();
    let beside = |suffix: &str| PathBuf::from(format!("{}.{suffix}", args[0]));
    match words.as_slice() {
        ["--version"] => emit("9.9.9 (fake)"),
        ["auth", "status"] => {
            let signed_in = beside("signed-in").exists();
            emit(&json!({"loggedIn": signed_in, "email": "person@example.com"}).to_string());
        }
        ["login", "status"] => exit(i32::from(!beside("signed-in").exists())),
        ["auth", "login"] | ["login"] => {
            // Like a person who has not finished signing in.
            while beside("hold").exists() {
                thread::sleep(Duration::from_millis(5));
            }
            if beside("refuse").exists() {
                exit(1);
            }
            fs::write(beside("signed-in"), "")?;
        }
        ["app-server", ..] => return codex(),
        _ => return claude(),
    }
    Ok(())
}

/// Writes one line at once. A reader that went away ends the program, as it would the real ones.
fn emit(line: &str) {
    let mut out = io::stdout().lock();
    if writeln!(out, "{line}").and_then(|()| out.flush()).is_err() {
        exit(0);
    }
}

enum End {
    Completed,
    Interrupted,
    SignedOut,
}

struct Turn<'a> {
    prompt: &'a str,
    /// What the engine was told about the session: the flag and id, or the thread.
    session: &'a str,
    stop: &'a AtomicBool,
    /// The API key the tool was given.
    key: Option<&'a str>,
    /// The folders besides the working one that may be read. Empty when anything may.
    read_also: &'a [String],
    /// Sends one piece of the answer.
    say: &'a dyn Fn(&str),
}

impl Turn<'_> {
    fn run(&self) -> End {
        let (command, argument) = self
            .prompt
            .split_once(char::is_whitespace)
            .unwrap_or((self.prompt, ""));
        let count = argument.parse::<u64>().unwrap_or(0);
        match command {
            // Repeats the argument, one word at a time.
            "echo" => argument
                .split_inclusive(' ')
                .for_each(|word| (self.say)(word)),
            // Works until it is interrupted, talking all along or without a word.
            "slow" | "wait" => {
                while !self.stop.load(Ordering::Acquire) {
                    if command == "slow" {
                        (self.say)(".");
                    }
                    thread::sleep(Duration::from_millis(5));
                }
                return End::Interrupted;
            }
            // Sends the time of each piece, spaced out or as fast as possible.
            "ticks" => (0..count).for_each(|_| {
                thread::sleep(Duration::from_millis(1));
                (self.say)(&format!("{} ", unix_nanos()));
            }),
            "flood" => (0..count).for_each(|_| (self.say)("word ")),
            "pid" => (self.say)(&std::process::id().to_string()),
            "env" => {
                let names: Vec<_> = std::env::vars_os()
                    .map(|(name, _)| name.to_string_lossy().into_owned())
                    .collect();
                (self.say)(&names.join(" "));
            }
            // Leaves a child behind that keeps running after the turn.
            "child" => {
                let child = Command::new("sleep")
                    .arg("300")
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn();
                if let Ok(child) = child {
                    (self.say)(&child.id().to_string());
                }
            }
            "session" => (self.say)(self.session),
            // Writes, deletes and commits as an agent with commands would.
            "sh" => {
                let done = Command::new("sh")
                    .args(["-c", argument])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .status();
                (self.say)(if done.is_ok_and(|status| status.success()) {
                    "done"
                } else {
                    "failed"
                });
            }
            // Opens each attached file the prompt tells of.
            "files" => {
                for path in attached(self.prompt) {
                    let allowed = self.read_also.is_empty()
                        || self.read_also.iter().any(|folder| path.starts_with(folder));
                    let content = fs::read(path).ok().filter(|_| allowed);
                    let start = content.map(|content| {
                        String::from_utf8_lossy(&content[..content.len().min(40)]).into_owned()
                    });
                    (self.say)(&format!("[{}]", start.as_deref().unwrap_or("denied")));
                }
                (self.say)(".");
            }
            // The end of the key in use.
            "key" => (self.say)(
                self.key
                    .map_or("none", |key| &key[key.len().saturating_sub(4)..]),
            ),
            // Several messages at once: repeats all it was told.
            "<message" => (self.say)(self.prompt),
            "junk" => {
                emit("this is not json");
                emit("");
                emit(r#"{"type":"from_the_future","method":"from/the/future","params":{}}"#);
                (self.say)("fine");
            }
            "signed-out" => return End::SignedOut,
            "crash" => {
                eprintln!("fake failure");
                exit(3);
            }
            _ => (self.say)("ok"),
        }
        End::Completed
    }
}

/// The paths of the files listed in a prompt.
fn attached(prompt: &str) -> impl Iterator<Item = &Path> {
    prompt
        .lines()
        .filter(|line| line.starts_with("- \""))
        .filter_map(|line| line.rsplit_once("): "))
        .map(|(_, path)| Path::new(path))
}

fn claude() -> io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let session = args
        .windows(2)
        .find(|pair| pair[0] == "--resume" || pair[0] == "--session-id")
        .map(|pair| pair.join(" "))
        .unwrap_or_default();
    let lost = session.starts_with("--resume") && Path::new(LOST_SESSIONS).exists();
    let read_also: Vec<String> = args
        .windows(2)
        .filter(|pair| pair[0] == "--add-dir")
        .map(|pair| pair[1].clone())
        .collect();
    let stop = Arc::new(AtomicBool::new(false));
    let mut turns = 0_u32;
    let mut running: Option<thread::JoinHandle<()>> = None;
    for line in io::stdin().lock().lines() {
        let message: Value = serde_json::from_str(&line?)?;
        if message["type"] == "control_request" {
            stop.store(true, Ordering::Release);
            let response = json!({"subtype": "success", "request_id": message["request_id"]});
            emit(&json!({"type": "control_response", "response": response}).to_string());
            continue;
        }
        if lost {
            // Like the real one asked to resume a session it does not have.
            let result = json!({
                "type": "result",
                "subtype": "error_during_execution",
                "is_error": true,
                "startup_failure_reason": "resume_target_not_found",
            });
            emit(&result.to_string());
            exit(1);
        }
        if let Some(running) = running.take() {
            // A turn never panics; if it did, the test sees the missing result.
            let _ = running.join();
        }
        turns += 1;
        stop.store(false, Ordering::Release);
        let stop = Arc::clone(&stop);
        let session = session.clone();
        let read_also = read_also.clone();
        running = Some(thread::spawn(move || {
            let prompt = message["message"]["content"][0]["text"]
                .as_str()
                .unwrap_or_default();
            claude_turn(prompt, &session, &read_also, turns, &stop);
        }));
    }
    Ok(())
}

fn claude_turn(prompt: &str, session: &str, read_also: &[String], number: u32, stop: &AtomicBool) {
    emit(&json!({"type": "system", "subtype": "init", "session_id": "fake"}).to_string());
    let say = |text: &str| {
        let delta = json!({"type": "text_delta", "text": text});
        let event = json!({"type": "content_block_delta", "index": 0, "delta": delta});
        emit(
            &json!({"type": "stream_event", "event": event, "parent_tool_use_id": null})
                .to_string(),
        );
    };
    let key = std::env::var("ANTHROPIC_API_KEY").ok();
    let end = Turn {
        prompt,
        session,
        stop,
        key: key.as_deref(),
        read_also,
        say: &say,
    }
    .run();
    let (subtype, is_error, text) = match end {
        End::Completed => ("success", false, ""),
        End::Interrupted => ("error_during_execution", true, ""),
        End::SignedOut => {
            emit(&json!({"type": "assistant", "error": "authentication_failed"}).to_string());
            ("success", true, "Please sign in")
        }
    };
    let result = json!({
        "type": "result",
        "subtype": subtype,
        "is_error": is_error,
        "result": text,
        "total_cost_usd": f64::from(number) * 0.5,
        "usage": {
            "input_tokens": 2,
            "cache_creation_input_tokens": 3,
            "cache_read_input_tokens": 100,
            "output_tokens": 7,
        },
    });
    emit(&result.to_string());
}

type Stops = Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>;

fn codex() -> io::Result<()> {
    let stops = Stops::default();
    let mut threads = 0_u32;
    let mut turns = 0_u32;
    let mut key = None;
    for line in io::stdin().lock().lines() {
        let message: Value = serde_json::from_str(&line?)?;
        let params = &message["params"];
        let result = match message["method"].as_str() {
            Some("initialize") => json!({"userAgent": "fake"}),
            Some("account/login/start") => {
                key = params["apiKey"].as_str().map(str::to_owned);
                json!({"type": "apiKey"})
            }
            Some("model/list") => json!({"data": [
                {"model": "fake-codex", "hidden": false},
                {"model": "fake-hidden", "hidden": true},
            ], "nextCursor": null}),
            Some("thread/start") => {
                threads += 1;
                json!({"thread": {"id": format!("thread-{threads}")}})
            }
            Some("thread/resume")
                if params["threadId"] == "missing"
                    || params["cwd"]
                        .as_str()
                        .is_some_and(|cwd| Path::new(cwd).join(LOST_SESSIONS).exists()) =>
            {
                let error = json!({"code": -32600, "message": "no such thread"});
                emit(&json!({"id": message["id"], "error": error}).to_string());
                continue;
            }
            Some("thread/resume") => json!({"thread": {"id": params["threadId"]}}),
            Some("turn/interrupt") => {
                let turn = params["turnId"].as_str().unwrap_or_default();
                let stops = stops.lock().unwrap_or_else(PoisonError::into_inner);
                if let Some(stop) = stops.get(turn) {
                    stop.store(true, Ordering::Release);
                }
                json!({})
            }
            Some("turn/start") => {
                turns += 1;
                let turn = format!("turn-{turns}");
                let stop = Arc::new(AtomicBool::new(false));
                stops
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .insert(turn.clone(), Arc::clone(&stop));
                let status = json!({"id": turn, "status": "inProgress", "error": null});
                emit(&json!({"id": message["id"], "result": {"turn": status}}).to_string());
                let key = key.clone();
                thread::spawn(move || {
                    codex_turn(&message["params"], &turn, key.as_deref(), &stop);
                });
                continue;
            }
            // Notifications, and answers to our own requests.
            _ => continue,
        };
        emit(&json!({"id": message["id"], "result": result}).to_string());
    }
    Ok(())
}

fn codex_turn(params: &Value, turn: &str, key: Option<&str>, stop: &AtomicBool) {
    let thread = &params["threadId"];
    let notify = |method: &str, params: Value| {
        emit(&json!({"method": method, "params": params}).to_string());
    };
    let prompt = params["input"][0]["text"].as_str().unwrap_or_default();
    let end = Turn {
        prompt,
        session: thread.as_str().unwrap_or_default(),
        stop,
        key,
        read_also: &[],
        say: &|text| {
            notify(
                "item/agentMessage/delta",
                json!({"threadId": thread, "turnId": turn, "itemId": "item", "delta": text}),
            );
        },
    }
    .run();
    let status = match end {
        End::Completed => "completed",
        End::Interrupted => "interrupted",
        End::SignedOut => {
            // Like the real one, it keeps retrying until someone stops it.
            let error = json!({
                "message": "Reconnecting...",
                "codexErrorInfo": {"responseStreamDisconnected": {"httpStatusCode": 401}},
            });
            while !stop.load(Ordering::Acquire) {
                notify(
                    "error",
                    json!({"threadId": thread, "turnId": turn, "error": error, "willRetry": true}),
                );
                thread::sleep(Duration::from_millis(20));
            }
            "interrupted"
        }
    };
    let usage = json!({
        "totalTokens": 112,
        "inputTokens": 105,
        "cachedInputTokens": 100,
        "outputTokens": 7,
        "reasoningOutputTokens": 0,
    });
    notify(
        "thread/tokenUsage/updated",
        json!({"threadId": thread, "turnId": turn, "tokenUsage": {"last": usage, "total": usage}}),
    );
    notify(
        "account/rateLimits/updated",
        json!({"rateLimits": {"primary": {"usedPercent": 12, "windowDurationMins": 300}}}),
    );
    notify(
        "turn/completed",
        json!({"threadId": thread, "turn": {"id": turn, "status": status, "error": null}}),
    );
}
