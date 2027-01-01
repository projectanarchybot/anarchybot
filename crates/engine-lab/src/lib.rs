//! Helpers shared by the tests and by the `measure` program.

mod away;
pub mod bridge;
mod browser;
mod bucket;
mod calendar;
mod certlog;
mod delay;
mod entry;
pub mod fake_acp;
mod keyed;
mod logged;
mod mail;
mod mcp;
mod oauth;
mod page;
mod processes;
mod serving;
mod shop;
mod team;
mod watching;

use std::{
    io,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use anarchy_engine::{
    Conversation, EngineError, EngineEvent, Launch, TurnOutcome, claude::ClaudeOptions,
};
use anarchy_platform::files;
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

pub use away::{FakeAway, PUSH_KEYS, Pushed};
pub use browser::{Browser, Door};
pub use bucket::FakeBucket;
pub use calendar::FakeCalendar;
pub use certlog::FakeLog;
pub use delay::delayed;
pub use entry::{PretendedEntry, SERVICE_CLIENT, SERVICE_RETURN};
pub use keyed::{FakeKeyed, Looked};
pub use logged::Logged;
pub use mail::FakeMail;
pub use mcp::FakeMcp;
pub use oauth::{Deeds, FakeSignIn, Ways};
pub use page::FakePage;
pub use processes::{runs, until_stopped};
pub use serving::Serving;
pub use shop::{FakeShop, Then};
pub use team::{Team, events_until, keep_note, request};
pub use watching::{Came, Watching, forward_from, serve_folder};

/// Every file under `folder`, however deep.
///
/// # Errors
///
/// Fails when a folder cannot be read.
pub fn files_under(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            found.extend(files_under(&path)?);
        } else {
            found.push(path);
        }
    }
    Ok(found)
}

/// The SHA-256 of `bytes`, as the sites that publish a program write it.
#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// What a fake tool was asked, and apart from it what ends every turn: the day, which begins
/// with the time no test can know.
#[must_use]
pub fn without_the_day(prompt: &str) -> (&str, &str) {
    let day = prompt.rsplit_once("\n\n[Now for the person: ");
    day.unwrap_or((prompt, ""))
}

/// Makes a folder a Git repository on branch `main`, with what is in it committed.
///
/// # Errors
///
/// Fails when Git does.
pub fn repository(folder: &Path) -> Result<()> {
    git(folder, &["init", "-q", "-b", "main"])?;
    git(folder, &["add", "-A"])?;
    git(folder, &["commit", "-q", "--allow-empty", "-m", "start"])?;
    Ok(())
}

/// Runs Git in a folder, as some person who has a name, and returns what it wrote.
///
/// # Errors
///
/// Fails when Git does.
pub fn git(folder: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("git")
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
        .args(args)
        .current_dir(folder)
        .output()?;
    ensure!(output.status.success(), "git {args:?} failed: {output:?}");
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Has the fake tool in `folder` under the name of one it stands for, and gives its path without
/// the ending programs have on some systems.
///
/// # Errors
///
/// Fails when it cannot be linked.
pub fn install_fake(fake: &Path, folder: &Path, name: &str) -> io::Result<PathBuf> {
    let program = folder.join(name);
    let file = program.with_extension(std::env::consts::EXE_EXTENSION);
    files::symlink(fake, &file)?;
    Ok(program)
}

/// A file that, in the folder an agent works in, makes the fake tool forget every session.
pub const LOST_SESSIONS: &str = "lost-sessions";

/// A request that the fake tool answers by talking until stopped, also after a restart.
pub const FOR_EVER: &str = "goes on for ever";

/// A file that, in that folder, makes the fake tool write there the id of each process of it.
pub const RECORD_STARTS: &str = "record-starts";

/// A file that, in that folder, makes the fake tool, once told it may do something, also try
/// something else and then the same again.
pub const TRIES_MORE: &str = "tries-more";

/// The profile of an agent as a tab sends it.
pub fn wire_profile(name: &str, engine: &str) -> Value {
    json!({
        "name": name, "role": "Tests", "instructions": "", "engine": engine,
        "model": "fake", "shape": "shield", "color": "blue", "autonomy": "ask",
        "tools": {"files": true, "commands": true, "web": false, "browser": false, "connectors": [], "skills": []},
        "team": {"delegates": false, "calls": [], "depth": 3},
    })
}

/// What a whole turn produced.
#[derive(Debug)]
pub struct FinishedTurn {
    pub text: String,
    pub outcome: TurnOutcome,
    /// Time from sending the prompt to the first piece of text.
    pub first_text: Option<Duration>,
    pub total: Duration,
}

/// Sends a prompt and waits for the turn to end.
///
/// # Errors
///
/// Fails when the engine process or its protocol fails.
pub async fn run_turn(
    conversation: &mut impl Conversation,
    prompt: &str,
) -> Result<FinishedTurn, EngineError> {
    let started = Instant::now();
    conversation.send(prompt).await?;
    let mut text = String::new();
    let mut first_text = None;
    loop {
        match conversation.next_event().await? {
            EngineEvent::Text(piece) => {
                first_text.get_or_insert_with(|| started.elapsed());
                text.push_str(&piece);
            }
            EngineEvent::Done(outcome) => {
                return Ok(FinishedTurn {
                    text,
                    outcome,
                    first_text,
                    total: started.elapsed(),
                });
            }
            _ => {}
        }
    }
}

/// Says something in the middle of a turn of the fake tool that waits to hear it, and checks that
/// it is told once taken in, and answered.
///
/// # Errors
///
/// Fails when the engine fails, or when what was said is not taken in.
pub async fn hears(conversation: &mut impl Conversation) -> Result<()> {
    conversation.send("hear").await?;
    let (mut text, mut taken) = (String::new(), Vec::new());
    loop {
        match conversation.next_event().await? {
            EngineEvent::Text(piece) => {
                if text.is_empty() {
                    conversation.steer("said-1", "mais isto").await?;
                }
                text.push_str(&piece);
            }
            EngineEvent::Steered { id } => taken.push(id),
            EngineEvent::Done(_) => break,
            _ => {}
        }
    }
    ensure!(
        text == "waiting mais isto" && taken == ["said-1"],
        "{text:?} {taken:?}"
    );
    Ok(())
}

/// Options for a new session without tools, working in `cwd`.
#[must_use]
pub fn plain_claude(program: &Path, cwd: &Path, model: &str) -> ClaudeOptions {
    ClaudeOptions {
        launch: Launch::new(program, cwd),
        model: model.to_owned(),
        system_prompt: "Answer in one short sentence.".to_owned(),
        memory: String::new(),
        whose: String::new(),
        ephemeral: false,
        tools: Vec::new(),
        offered: Arc::default(),
        read_also: Vec::new(),
        session_id: Uuid::new_v4(),
        resume: false,
        fork: false,
        effort: None,
        search_tools: false,
    }
}

/// Nanoseconds since the Unix epoch, comparable between processes of one machine.
#[must_use]
pub fn unix_nanos() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos())
}

/// The sample at `percent` of a sorted list, by the nearest-rank method.
#[must_use]
pub fn percentile(sorted: &[Duration], percent: usize) -> Option<Duration> {
    let rank = (sorted.len() * percent).div_ceil(100);
    sorted.get(rank.saturating_sub(1)).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_use_the_nearest_rank() {
        let samples: Vec<_> = (1..=20).map(Duration::from_millis).collect();

        assert_eq!(percentile(&samples, 50), Some(Duration::from_millis(10)));
        assert_eq!(percentile(&samples, 95), Some(Duration::from_millis(19)));
        assert_eq!(percentile(&samples, 100), Some(Duration::from_millis(20)));
        assert_eq!(percentile(&[], 50), None);
    }
}
