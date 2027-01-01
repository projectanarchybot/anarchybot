//! What holds when the server goes down in the middle of things.

use anarchy_store::{CutBy, Store};

use super::*;

/// The time `next_turn` is asked at in these tests, so that a turn put back then may start.
const NOW: i64 = 15;

async fn cut_and_resumed(fixture: Fixture, said: &str) -> Result<Fixture> {
    fixture.writing(said).await?;
    fixture.restart_at(NOW).await
}

#[tokio::test]
async fn a_cut_turn_goes_on_by_itself_twice_knowing_what_it_said() -> Result<()> {
    let fixture = cut_and_resumed(Fixture::new().await?, "um").await?;

    let turn = fixture.started().await?;
    let cut = turn.interrupted.context("it was not told")?;
    assert_eq!(cut.why, CutBy::ServerStopped);
    // It starts anew, from all that the conversation holds.
    assert_eq!(turn.session, None);
    assert_eq!(
        turn.news,
        [line(None, "primeiro"), line(Some("Nina"), "um")]
    );
    fixture
        .store
        .save_draft(turn.answer.id.clone(), "dois".to_owned());
    let fixture = fixture.restart_at(NOW).await?;

    let fixture = cut_and_resumed(fixture, "três").await?;

    assert_eq!(fixture.next().await?, None);
    let failure = fixture.turns().await?.remove(0).failure;
    assert_eq!(
        failure.map(|failure| failure.kind),
        Some(FailureKind::ServerStopped)
    );
    assert_eq!(fixture.texts().await?, ["primeiro", "um", "dois", "três"]);
    Ok(())
}

#[tokio::test]
async fn turns_cut_together_do_not_come_back_together() -> Result<()> {
    let fixture = Fixture::new().await?;
    let other = Conversation {
        id: ConversationId::random(),
        agent_ids: vec![fixture.ivo.clone()],
        ..fixture.conversation.clone()
    };
    fixture
        .store
        .create_conversation(other, message("outra"), vec![fixture.ivo.clone()])
        .await?;
    fixture.writing("um").await?;
    fixture.writing("dois").await?;
    let fixture = fixture.restart_at(NOW).await?;

    assert!(fixture.next().await?.is_some());
    assert_eq!(fixture.next().await?, None);
    let later = fixture.store.next_resume(NOW).await?;
    let later = later.context("nothing waits")?;
    assert!(later > NOW);
    let held = fixture
        .store
        .next_turn(MessageId::random(), later, u32::MAX, None)
        .await?;
    assert!(matches!(held, Some(Next::Started(_))));
    Ok(())
}

/// Allows `make` for the answer given, and lets the next turn start it.
async fn started_make(answer: Answer) -> Result<Fixture> {
    let fixture = Fixture::new().await?;
    let request = fixture.asked(1000).await?;
    fixture
        .store
        .answer(request, answer, None, false, 20)
        .await?;
    fixture.writing("vou").await?;
    assert!(fixture.allowed("make").await?);
    Ok(fixture)
}

#[tokio::test]
async fn what_was_started_and_cut_is_told_and_needs_a_new_yes() -> Result<()> {
    for answer in [Answer::Once, Answer::Always] {
        let fixture = started_make(answer).await?.restart_at(NOW).await?;

        let turn = fixture.started().await?;
        assert_eq!(turn.unfinished, ["Bash make"], "{answer:?}");
        assert!(!fixture.allowed("make").await?, "{answer:?}");

        // Cut before it heard: it is told again.
        fixture
            .store
            .save_draft(turn.answer.id.clone(), "hum".to_owned());
        let fixture = fixture.restart_at(NOW).await?;
        let again = fixture.started().await?;
        assert_eq!(again.unfinished, ["Bash make"], "{answer:?}");
        fixture.finish(&again, done("conferi")).await?;
        fixture.send("e agora", &fixture.nina).await?;
        assert!(fixture.started().await?.unfinished.is_empty());
    }
    Ok(())
}

#[tokio::test]
async fn what_ran_to_its_end_is_nothing_to_tell() -> Result<()> {
    let fixture = Fixture::new().await?;
    let request = fixture.asked(1000).await?;
    fixture
        .store
        .answer(request, Answer::Always, None, false, 20)
        .await?;
    fixture.writing("vou").await?;
    let id = fixture.conversation.id.clone();
    let yes = fixture
        .store
        .allowed(id, fixture.nina.clone(), exact("make"), false, true, None)
        .await?
        .context("not allowed")?;
    fixture.store.action_ended(yes, true).await?;
    let fixture = fixture.restart_at(NOW).await?;

    assert!(fixture.started().await?.unfinished.is_empty());
    assert!(fixture.allowed("make").await?);
    Ok(())
}

#[tokio::test]
async fn the_checks_keep_only_counts() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let store = Store::open(&folder.path().join("test.db"))?;

    store.count_checks(vec!["gave_up"], 0);
    store.count_checks(vec!["gave_up", "other_language"], 1000);
    // Waits for what was asked before it to be written.
    store.set_limit(None).await?;

    let day = "1970-01-01".to_owned();
    assert_eq!(
        store.check_counts().await?,
        [
            (day.clone(), "gave_up".to_owned(), 2),
            (day, "other_language".to_owned(), 1),
        ]
    );
    Ok(())
}
