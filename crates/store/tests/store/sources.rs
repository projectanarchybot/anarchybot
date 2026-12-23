//! Mail and events are of one person, and what is gone says so.

use anarchy_store::{AnswerSource, PersonId, SourceKind};

use super::*;

#[tokio::test]
async fn mail_and_events_come_out_only_for_their_person_and_say_when_gone() -> Result<()> {
    let fixture = Fixture::new().await?;
    let turn = fixture.started().await?;
    let piece = |kind, id: &str| AnswerSource {
        kind,
        id: id.to_owned(),
        title: "Reajuste do aluguel".to_owned(),
        day: Some("2026-07-02".to_owned()),
        item_kind: String::new(),
        list: String::new(),
        owner: Some(PersonId::owner()),
    };
    let pieces = vec![
        piece(SourceKind::Mail, "conta.i.1.7"),
        piece(SourceKind::Event, "12-20260702T100000Z"),
    ];
    let store = &fixture.store;

    let marked = store.keep_sources(turn.id, pieces.clone()).await?;
    let (conversation, message) = marked.context("nothing kept")?;
    // Read again, nothing is new.
    assert_eq!(store.keep_sources(turn.id, pieces).await?, None);

    let found = store
        .sources(conversation.clone(), message.clone(), PersonId::owner())
        .await?;
    assert_eq!(found.len(), 2);
    assert!(found.iter().all(|one| one.gone), "{found:?}");
    let other = store.sources(conversation, message, "lia".parse()?).await?;
    assert!(other.is_empty(), "{other:?}");
    Ok(())
}
