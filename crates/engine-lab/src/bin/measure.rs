//! Measures the latency of the engine.
//!
//! ```text
//! measure overhead [max p95 in microseconds]    what the engine itself adds, with the fake tool
//! measure claude <program> <model>              real turns: cold, live and prewarmed
//! measure codex <program>                       real turns: first and following
//! measure signed-out claude|codex <program>     checks the protocol of a real tool, signed out
//! ```

use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use anarchy_engine::{
    ClaudePool, Conversation, EngineEvent, FailureKind, Launch, TurnStatus,
    claude::ClaudeConversation,
    codex::{CodexOptions, CodexServer},
};
use anyhow::{Context, Result, bail, ensure};
use engine_lab::{FinishedTurn, percentile, plain_claude, run_turn, unix_nanos};

const PROMPT: &str = "Say hello.";

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["overhead"] => overhead(None).await,
        ["overhead", limit] => overhead(Some(Duration::from_micros(limit.parse()?))).await,
        ["claude", program, model] => claude(Path::new(program), model).await,
        ["codex", program] => codex(Path::new(program)).await,
        ["signed-out", "claude", program] => signed_out_claude(Path::new(program)).await,
        ["signed-out", "codex", program] => signed_out_codex(Path::new(program)).await,
        _ => bail!("see the top of measure.rs for the commands"),
    }
}

fn report(name: &str, time: Duration) {
    println!("{name:<44} {:>10.3} ms", time.as_secs_f64() * 1000.0);
}

fn report_turn(name: &str, turn: &FinishedTurn) -> Result<()> {
    ensure!(
        turn.outcome.status == TurnStatus::Completed,
        "{name}: {:?}",
        turn.outcome.status
    );
    let first = turn.first_text.context("the turn had no text")?;
    report(&format!("{name}, first text"), first);
    report(&format!("{name}, whole turn"), turn.total);
    Ok(())
}

async fn overhead(limit: Option<Duration>) -> Result<()> {
    const PIECES: usize = 2000;
    const FLOOD: u32 = 200_000;

    let fake = fake_cli()?;
    let cwd = std::env::temp_dir();
    let started = Instant::now();
    let mut claude = ClaudeConversation::start(plain_claude(&fake, &cwd, "fake"))?;
    run_turn(&mut claude, "echo oi").await?;
    report("claude: start and first turn", started.elapsed());

    let started = Instant::now();
    let server = CodexServer::start(&Launch::new(&fake, &cwd)).await?;
    let mut codex = server.open(&cwd, &CodexOptions::default()).await?;
    run_turn(&mut codex, "echo oi").await?;
    report("codex: start and first turn", started.elapsed());

    let mut slowest = Duration::ZERO;
    for (name, delays) in [
        ("claude", piece_delays(&mut claude, PIECES).await?),
        ("codex", piece_delays(&mut codex, PIECES).await?),
    ] {
        ensure!(delays.len() == PIECES, "{name} lost pieces of the answer");
        for percent in [50, 95, 99] {
            let delay = percentile(&delays, percent).context("no samples")?;
            report(&format!("{name}: added to each piece, p{percent}"), delay);
            if percent == 95 {
                slowest = slowest.max(delay);
            }
        }
    }

    let turn = run_turn(&mut claude, &format!("flood {FLOOD}")).await?;
    let per_second = f64::from(FLOOD) / turn.total.as_secs_f64();
    println!("claude: pieces per second, sent nonstop      {per_second:>10.0}");

    if let Some(limit) = limit {
        ensure!(slowest <= limit, "p95 of {slowest:?} is above {limit:?}");
    }
    Ok(())
}

/// Time between the fake tool writing each piece and the engine delivering it, sorted.
async fn piece_delays(
    conversation: &mut impl Conversation,
    pieces: usize,
) -> Result<Vec<Duration>> {
    conversation.send(&format!("ticks {pieces}")).await?;
    let mut delays = Vec::with_capacity(pieces);
    loop {
        match conversation.next_event().await? {
            EngineEvent::Text(sent) => {
                let sent: u128 = sent.trim().parse()?;
                let nanos = unix_nanos().saturating_sub(sent);
                delays.push(Duration::from_nanos(u64::try_from(nanos)?));
            }
            EngineEvent::Done(_) => break,
            _ => {}
        }
    }
    delays.sort_unstable();
    Ok(delays)
}

fn fake_cli() -> Result<PathBuf> {
    let program = std::env::current_exe()?.with_file_name("fake-cli");
    ensure!(program.exists(), "{} is missing", program.display());
    Ok(program)
}

async fn claude(program: &Path, model: &str) -> Result<()> {
    let cwd = std::env::temp_dir();
    let pool = ClaudePool::default();

    let options = plain_claude(program, &cwd, model);
    let started = Instant::now();
    let mut conversation = pool.checkout(options)?;
    let spawned = started.elapsed();
    let mut turn = run_turn(&mut conversation, PROMPT).await?;
    turn.first_text = turn.first_text.map(|first| first + spawned);
    turn.total += spawned;
    report_turn("claude cold", &turn)?;
    for number in 2..=3 {
        let turn = run_turn(&mut conversation, PROMPT).await?;
        report_turn(&format!("claude live, turn {number}"), &turn)?;
    }

    let options = plain_claude(program, &cwd, model);
    pool.prewarm(options.clone())?;
    // About the time someone takes to type a short message.
    tokio::time::sleep(Duration::from_secs(2)).await;
    let mut conversation = pool.checkout(options)?;
    report_turn(
        "claude prewarmed",
        &run_turn(&mut conversation, PROMPT).await?,
    )
}

async fn codex(program: &Path) -> Result<()> {
    let cwd = std::env::temp_dir();
    let started = Instant::now();
    let server = CodexServer::start(&Launch::new(program, &cwd)).await?;
    report("codex: start", started.elapsed());
    let started = Instant::now();
    let mut conversation = server.open(&cwd, &CodexOptions::default()).await?;
    report("codex: open a conversation", started.elapsed());
    for number in 1..=3 {
        let turn = run_turn(&mut conversation, PROMPT).await?;
        report_turn(&format!("codex turn {number}"), &turn)?;
    }
    server.shutdown().await;
    Ok(())
}

async fn signed_out_claude(program: &Path) -> Result<()> {
    let options = plain_claude(program, &std::env::temp_dir(), "haiku");
    let started = Instant::now();
    let mut conversation = ClaudeConversation::start(options)?;
    let turn = run_turn(&mut conversation, PROMPT).await?;
    report("claude: signed-out turn, start included", started.elapsed());
    expect_signed_out(&turn)
}

async fn signed_out_codex(program: &Path) -> Result<()> {
    let cwd = std::env::temp_dir();
    let started = Instant::now();
    let server = CodexServer::start(&Launch::new(program, &cwd)).await?;
    report("codex: start", started.elapsed());
    let started = Instant::now();
    let mut conversation = server.open(&cwd, &CodexOptions::default()).await?;
    report("codex: open a conversation", started.elapsed());
    let turn = run_turn(&mut conversation, PROMPT).await?;
    report("codex: signed-out turn", turn.total);
    expect_signed_out(&turn)
}

fn expect_signed_out(turn: &FinishedTurn) -> Result<()> {
    match &turn.outcome.status {
        TurnStatus::Failed(failure) if failure.kind == FailureKind::SignedOut => {
            println!("recognized: {}", failure.message);
            Ok(())
        }
        other => bail!("expected a signed-out failure, got {other:?}"),
    }
}
