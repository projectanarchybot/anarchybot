//! Codex conversations, against the fake command line tool.

use std::time::Duration;

use anarchy_engine::{
    Conversation, EngineError, EngineEvent, FailureKind, Launch, TokenUsage, TurnStatus,
    codex::{CodexConversation, CodexOptions, CodexServer},
};
use anyhow::{Result, bail};
use engine_lab::{hears, run_turn};

async fn server() -> Result<CodexServer, EngineError> {
    let launch = Launch::new(env!("CARGO_BIN_EXE_fake-cli"), std::env::temp_dir());
    CodexServer::start(&launch).await
}

async fn open(server: &CodexServer) -> Result<CodexConversation, EngineError> {
    server
        .open(&std::env::temp_dir(), &CodexOptions::default())
        .await
}

#[tokio::test]
async fn takes_what_is_said_during_a_turn() -> Result<()> {
    let server = server().await?;
    let mut conversation = open(&server).await?;
    hears(&mut conversation).await
}

#[tokio::test]
async fn one_process_serves_conversations_side_by_side() -> Result<()> {
    let server = server().await?;
    let mut slow = open(&server).await?;
    let mut quick = open(&server).await?;
    slow.send("slow").await?;

    let turn = run_turn(&mut quick, "echo resposta curta").await?;
    let stopped = slow.interrupt_handle().interrupt().await?;
    let mut slow_text = String::new();
    let slow_status = loop {
        match slow.next_event().await? {
            EngineEvent::Text(text) => slow_text.push_str(&text),
            EngineEvent::Done(outcome) => break outcome.status,
            _ => {}
        }
    };

    assert_eq!(turn.text, "resposta curta");
    assert_eq!(turn.outcome.status, TurnStatus::Completed);
    assert_eq!(
        turn.outcome.usage,
        TokenUsage {
            input: 5,
            cached_input: 100,
            output: 7
        }
    );
    assert!(stopped);
    assert_eq!(slow_status, TurnStatus::Interrupted);
    assert!(slow_text.chars().all(|c| c == '.'), "{slow_text}");
    assert_eq!(server.quota().borrow()[0].used_percent, Some(12.0));
    Ok(())
}

#[tokio::test]
async fn a_signed_out_account_fails_without_waiting_for_retries() -> Result<()> {
    let server = server().await?;
    let mut conversation = open(&server).await?;

    let turn = tokio::time::timeout(
        Duration::from_secs(5),
        run_turn(&mut conversation, "signed-out"),
    )
    .await??;
    let TurnStatus::Failed(failure) = turn.outcome.status else {
        bail!("the turn did not fail");
    };
    assert_eq!(failure.kind, FailureKind::SignedOut);
    assert!(failure.message.contains("credential"), "{failure:?}");

    // What the abandoned turn still says must not reach the next one.
    let next = run_turn(&mut conversation, "echo de volta").await?;
    assert_eq!(next.text, "de volta");
    assert_eq!(next.outcome.status, TurnStatus::Completed);
    Ok(())
}

#[tokio::test]
async fn a_crash_reaches_every_conversation() -> Result<()> {
    let server = server().await?;
    let mut waiting = open(&server).await?;
    let mut crashing = open(&server).await?;
    waiting.send("slow").await?;

    let crashed = run_turn(&mut crashing, "crash").await;
    let waited = loop {
        match waiting.next_event().await {
            Ok(_) => {}
            Err(error) => break error,
        }
    };

    for error in [crashed.err(), Some(waited)] {
        let Some(EngineError::Exited(exit)) = error else {
            bail!("the crash went unnoticed: {error:?}");
        };
        assert_eq!(exit.code, Some(3));
        assert_eq!(exit.stderr, "fake failure\n");
    }
    assert!(!server.is_running());
    assert!(matches!(open(&server).await, Err(EngineError::Exited(_))));
    Ok(())
}

#[tokio::test]
async fn unknown_output_does_not_break_a_turn() -> Result<()> {
    let server = server().await?;

    let turn = run_turn(&mut open(&server).await?, "junk").await?;

    assert_eq!(turn.text, "fine");
    Ok(())
}

#[tokio::test]
async fn resumes_a_thread_and_reports_a_missing_one() -> Result<()> {
    let server = server().await?;
    let resume = |id: &str| CodexOptions {
        resume: Some(id.to_owned()),
        ..CodexOptions::default()
    };
    let cwd = std::env::temp_dir();

    let resumed = server.open(&cwd, &resume("thread-9")).await?;
    let missing = server.open(&cwd, &resume("missing")).await;

    assert_eq!(resumed.thread_id(), "thread-9");
    assert!(matches!(
        missing,
        Err(EngineError::Refused { code: -32600, .. })
    ));
    Ok(())
}

#[tokio::test]
async fn a_conversation_nobody_reads_does_not_block_the_others() -> Result<()> {
    let server = server().await?;
    let mut unread = open(&server).await?;
    let mut other = open(&server).await?;
    unread.send("flood 10000").await?;

    // The fake writes both turns to one pipe, so this ends only if the flood keeps draining.
    let turn =
        tokio::time::timeout(Duration::from_secs(20), run_turn(&mut other, "ticks 200")).await??;
    let dropped = loop {
        match unread.next_event().await {
            Ok(EngineEvent::Done(_)) => bail!("the flood fit in the queue"),
            Ok(_) => {}
            Err(error) => break error,
        }
    };

    assert_eq!(turn.outcome.status, TurnStatus::Completed);
    assert!(matches!(dropped, EngineError::ConsumerTooSlow));
    Ok(())
}

#[tokio::test]
async fn shutdown_ends_the_conversations() -> Result<()> {
    let server = server().await?;
    let mut conversation = open(&server).await?;
    conversation.send("slow").await?;

    server.shutdown().await;

    let error = loop {
        match conversation.next_event().await {
            Ok(_) => {}
            Err(error) => break error,
        }
    };
    assert!(matches!(error, EngineError::Exited(_)));
    Ok(())
}
