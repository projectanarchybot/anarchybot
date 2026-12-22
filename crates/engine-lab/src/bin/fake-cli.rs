//! Imitates the parts of Claude Code and Codex that the engine relies on.
//!
//! It runs as Codex when started with `app-server`, and as Claude Code otherwise. The first word
//! of the prompt picks what the turn does; see [`Turn::run`].

use std::{
    collections::HashMap,
    io::{self, BufRead, Write},
    process::{Command, Stdio, exit},
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use engine_lab::unix_nanos;
use serde_json::{Value, json};

fn main() -> io::Result<()> {
    if std::env::args().any(|arg| arg == "app-server") {
        codex()
    } else {
        claude()
    }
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
    stop: &'a AtomicBool,
    /// Sends one piece of the answer.
    say: &'a dyn Fn(&str),
}

impl Turn<'_> {
    fn run(&self) -> End {
        let (command, argument) = self.prompt.split_once(' ').unwrap_or((self.prompt, ""));
        let count = argument.parse::<u64>().unwrap_or(0);
        match command {
            // Repeats the argument, one word at a time.
            "echo" => argument
                .split_inclusive(' ')
                .for_each(|word| (self.say)(word)),
            // Talks until it is interrupted.
            "slow" => {
                while !self.stop.load(Ordering::Acquire) {
                    (self.say)(".");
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

fn claude() -> io::Result<()> {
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
        if let Some(running) = running.take() {
            // A turn never panics; if it did, the test sees the missing result.
            let _ = running.join();
        }
        turns += 1;
        stop.store(false, Ordering::Release);
        let stop = Arc::clone(&stop);
        running = Some(thread::spawn(move || {
            let prompt = message["message"]["content"][0]["text"]
                .as_str()
                .unwrap_or_default();
            claude_turn(prompt, turns, &stop);
        }));
    }
    Ok(())
}

fn claude_turn(prompt: &str, number: u32, stop: &AtomicBool) {
    emit(&json!({"type": "system", "subtype": "init", "session_id": "fake"}).to_string());
    let say = |text: &str| {
        let delta = json!({"type": "text_delta", "text": text});
        let event = json!({"type": "content_block_delta", "index": 0, "delta": delta});
        emit(
            &json!({"type": "stream_event", "event": event, "parent_tool_use_id": null})
                .to_string(),
        );
    };
    let end = Turn {
        prompt,
        stop,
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
    for line in io::stdin().lock().lines() {
        let message: Value = serde_json::from_str(&line?)?;
        let params = &message["params"];
        let result = match message["method"].as_str() {
            Some("initialize") => json!({"userAgent": "fake"}),
            Some("thread/start") => {
                threads += 1;
                json!({"thread": {"id": format!("thread-{threads}")}})
            }
            Some("thread/resume") if params["threadId"] == "missing" => {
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
                thread::spawn(move || codex_turn(&message["params"], &turn, &stop));
                continue;
            }
            // Notifications, and answers to our own requests.
            _ => continue,
        };
        emit(&json!({"id": message["id"], "result": result}).to_string());
    }
    Ok(())
}

fn codex_turn(params: &Value, turn: &str, stop: &AtomicBool) {
    let thread = &params["threadId"];
    let notify = |method: &str, params: Value| {
        emit(&json!({"method": method, "params": params}).to_string());
    };
    let prompt = params["input"][0]["text"].as_str().unwrap_or_default();
    let end = Turn {
        prompt,
        stop,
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
