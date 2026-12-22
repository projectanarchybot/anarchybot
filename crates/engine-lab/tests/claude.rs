//! Claude Code conversations and the process pool, against the fake command line tool.

use std::{path::Path, time::Duration};

use anarchy_engine::{
    ClaudePool, Conversation, EngineError, EngineEvent, FailureKind, PoolLimits, TokenUsage,
    TurnStatus,
    claude::{ClaudeConversation, ClaudeOptions},
};
use anyhow::{Context, Result, bail};
use engine_lab::{hears, plain_claude, run_turn};

fn options() -> ClaudeOptions {
    plain_claude(
        Path::new(env!("CARGO_BIN_EXE_fake-cli")),
        &std::env::temp_dir(),
        "fake",
    )
}

/// Waits until a process is gone. A zombie counts as gone: it no longer runs.
async fn wait_for_exit(pid: &str) -> Result<()> {
    for _ in 0..200 {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
        let state = stat
            .rsplit(") ")
            .next()
            .and_then(|rest| rest.chars().next());
        if matches!(state, None | Some('Z' | 'X')) {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    bail!("process {pid} is still running");
}

#[tokio::test]
async fn one_process_serves_many_turns() -> Result<()> {
    let mut conversation = ClaudeConversation::start(options())?;

    let first = run_turn(&mut conversation, "echo uma frase inteira").await?;
    let first_pid = run_turn(&mut conversation, "pid").await?.text;
    let second_pid = run_turn(&mut conversation, "pid").await?;

    assert_eq!(first.text, "uma frase inteira");
    assert_eq!(first.outcome.status, TurnStatus::Completed);
    assert_eq!(
        first.outcome.usage,
        TokenUsage {
            input: 5,
            cached_input: 100,
            output: 7
        }
    );
    assert_eq!(first_pid, second_pid.text);
    assert_eq!(second_pid.outcome.cost_usd, Some(0.5));
    Ok(())
}

#[tokio::test]
async fn an_interrupt_keeps_the_process() -> Result<()> {
    let mut conversation = ClaudeConversation::start(options())?;
    let pid = run_turn(&mut conversation, "pid").await?.text;
    let handle = conversation.interrupt_handle();
    assert!(!handle.interrupt().await?, "no turn is running yet");

    conversation.send("slow").await?;
    let first = conversation.next_event().await?;
    assert!(matches!(first, EngineEvent::Text(_)));
    assert!(handle.interrupt().await?);
    let status = loop {
        if let EngineEvent::Done(outcome) = conversation.next_event().await? {
            break outcome.status;
        }
    };

    assert_eq!(status, TurnStatus::Interrupted);
    assert_eq!(run_turn(&mut conversation, "pid").await?.text, pid);
    Ok(())
}

#[tokio::test]
async fn takes_what_is_said_during_a_turn() -> Result<()> {
    let mut conversation = ClaudeConversation::start(options())?;
    hears(&mut conversation).await
}

#[tokio::test]
async fn refuses_a_second_turn_at_the_same_time() -> Result<()> {
    let mut conversation = ClaudeConversation::start(options())?;
    conversation.send("slow").await?;

    let second = conversation.send("echo oi").await;

    assert!(matches!(second, Err(EngineError::TurnInProgress)));
    Ok(())
}

#[tokio::test]
async fn a_crash_reports_the_code_and_the_error_output() -> Result<()> {
    let mut conversation = ClaudeConversation::start(options())?;

    let Err(EngineError::Exited(exit)) = run_turn(&mut conversation, "crash").await else {
        bail!("the crash went unnoticed");
    };

    assert_eq!(exit.code, Some(3));
    assert_eq!(exit.stderr, "fake failure\n");
    assert!(!conversation.is_ready());
    Ok(())
}

#[tokio::test]
async fn unknown_output_does_not_break_a_turn() -> Result<()> {
    let mut conversation = ClaudeConversation::start(options())?;

    let turn = run_turn(&mut conversation, "junk").await?;

    assert_eq!(turn.text, "fine");
    assert_eq!(turn.outcome.status, TurnStatus::Completed);
    Ok(())
}

#[tokio::test]
async fn a_signed_out_account_is_recognized() -> Result<()> {
    let mut conversation = ClaudeConversation::start(options())?;

    let turn = run_turn(&mut conversation, "signed-out").await?;

    let TurnStatus::Failed(failure) = turn.outcome.status else {
        bail!("the turn did not fail");
    };
    assert_eq!(failure.kind, FailureKind::SignedOut);
    assert_eq!(failure.message, "Please sign in");
    Ok(())
}

#[tokio::test]
async fn only_chosen_variables_reach_the_engine() -> Result<()> {
    // Cargo sets this one for the test itself.
    assert!(std::env::var_os("CARGO_MANIFEST_DIR").is_some());
    let mut options = options();
    options.launch.env.push(("CHOSEN".into(), "1".into()));
    let mut conversation = ClaudeConversation::start(options)?;

    let names = run_turn(&mut conversation, "env").await?.text;

    let names: Vec<_> = names.split(' ').collect();
    assert!(names.contains(&"PATH"));
    assert!(names.contains(&"CHOSEN"));
    assert!(!names.contains(&"CARGO_MANIFEST_DIR"));
    Ok(())
}

#[tokio::test]
async fn dropping_a_conversation_kills_what_it_started() -> Result<()> {
    let mut conversation = ClaudeConversation::start(options())?;
    let pid = run_turn(&mut conversation, "pid").await?.text;
    let child = run_turn(&mut conversation, "child").await?.text;
    assert!(Path::new("/proc").join(&child).exists());

    drop(conversation);

    wait_for_exit(&pid).await?;
    wait_for_exit(&child).await
}

#[tokio::test]
async fn a_missing_program_is_named_in_the_error() -> Result<()> {
    let mut options = options();
    options.launch.program = "/does/not/exist".into();

    let error = ClaudeConversation::start(options)
        .err()
        .context("it started")?;

    assert!(error.to_string().contains("/does/not/exist"));
    Ok(())
}

#[tokio::test]
async fn the_pool_reuses_a_prewarmed_process() -> Result<()> {
    let pool = ClaudePool::default();
    let mut options = options();
    pool.prewarm(options.clone())?;
    assert_eq!(pool.idle_count(), 1);

    let mut conversation = pool.checkout(options.clone())?;
    assert_eq!(pool.idle_count(), 0);
    let pid = run_turn(&mut conversation, "pid").await?.text;
    pool.checkin(conversation);

    // The session exists now, so the next turn asks to resume it.
    options.resume = true;
    let mut conversation = pool.checkout(options)?;
    assert_eq!(run_turn(&mut conversation, "pid").await?.text, pid);
    Ok(())
}

#[tokio::test]
async fn the_pool_replaces_a_process_that_no_longer_fits() -> Result<()> {
    let pool = ClaudePool::default();
    let mut options = options();
    let mut conversation = pool.checkout(options.clone())?;
    let pid = run_turn(&mut conversation, "pid").await?.text;
    pool.checkin(conversation);

    options.model = "another".to_owned();
    let mut conversation = pool.checkout(options)?;

    assert_ne!(run_turn(&mut conversation, "pid").await?.text, pid);
    wait_for_exit(&pid).await
}

#[tokio::test]
async fn the_pool_does_not_keep_a_busy_or_dead_process() -> Result<()> {
    let pool = ClaudePool::default();
    let mut busy = pool.checkout(options())?;
    busy.send("slow").await?;
    let mut dead = pool.checkout(options())?;
    assert!(run_turn(&mut dead, "crash").await.is_err());

    pool.checkin(busy);
    pool.checkin(dead);

    assert_eq!(pool.idle_count(), 0);
    Ok(())
}

#[tokio::test]
async fn the_pool_ends_the_oldest_process_when_full() -> Result<()> {
    let pool = ClaudePool::new(PoolLimits {
        idle_processes: 1,
        ..PoolLimits::default()
    });
    let mut oldest = pool.checkout(options())?;
    let pid = run_turn(&mut oldest, "pid").await?.text;
    pool.checkin(oldest);

    pool.prewarm(options())?;

    assert_eq!(pool.idle_count(), 1);
    wait_for_exit(&pid).await
}

#[tokio::test]
async fn the_pool_ends_processes_that_wait_too_long() -> Result<()> {
    let patient = ClaudePool::default();
    patient.prewarm(options())?;
    assert_eq!(patient.evict_idle(), 0);

    let strict = ClaudePool::new(PoolLimits {
        idle_time: Duration::ZERO,
        ..PoolLimits::default()
    });
    let mut conversation = strict.checkout(options())?;
    let pid = run_turn(&mut conversation, "pid").await?.text;
    strict.checkin(conversation);

    assert_eq!(strict.evict_idle(), 1);
    assert_eq!(strict.idle_count(), 0);
    wait_for_exit(&pid).await
}
