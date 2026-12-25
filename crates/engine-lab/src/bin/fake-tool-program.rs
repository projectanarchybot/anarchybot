//! Imitates a program of tools of the person, spoken to by its input and output. Its first word
//! says how it behaves.

use std::{
    env,
    io::{self, BufRead, Write},
    process, thread,
    time::Duration,
};

use anyhow::{Context, Result};
use serde_json::{Value, json};

fn main() -> Result<()> {
    let behaviour = env::args().nth(1).context("no behaviour")?;
    let mut out = io::stdout().lock();
    let mut lines = io::stdin().lock().lines();
    while let Some(line) = lines.next() {
        let message: Value = serde_json::from_str(&line?)?;
        let Some(id) = message
            .get("id")
            .filter(|_| message.get("method").is_some())
        else {
            continue;
        };
        let method = message["method"].as_str().unwrap_or_default();
        let result = match method {
            "initialize" => json!({"protocolVersion": "2025-06-18", "capabilities": {}}),
            "tools/list" => json!({"tools": [{"name": "say", "description": "Says",
                "inputSchema": {"type": "object"}}]}),
            "tools/call" => {
                match behaviour.as_str() {
                    "falls" => process::exit(1),
                    "hangs" => loop {
                        thread::sleep(Duration::from_secs(60));
                    },
                    "floods" => loop {
                        writeln!(out, "{}", "noise ".repeat(10_000))?;
                    },
                    _ => {}
                }
                let mut told = String::new();
                if behaviour == "asks" {
                    // What it was not given: the model of whoever runs it.
                    let asked = json!({"jsonrpc": "2.0", "id": "mine",
                        "method": "sampling/createMessage", "params": {}});
                    writeln!(out, "{asked}")?;
                    out.flush()?;
                    let answer = lines.next().context("no answer")??;
                    told = answer;
                } else if behaviour == "tells" {
                    let names: Vec<_> = env::vars().map(|(name, _)| name).collect();
                    told = format!("{} in {}", names.join(" "), env::current_dir()?.display());
                }
                json!({"content": [{"type": "text", "text": told}]})
            }
            _ => json!({}),
        };
        writeln!(out, "a line of its own, which is not a message")?;
        let answer = json!({"jsonrpc": "2.0", "id": id, "result": result});
        writeln!(out, "{answer}")?;
        out.flush()?;
    }
    Ok(())
}
