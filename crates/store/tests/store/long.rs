//! Where a person stopped, the places to jump to, and the message offered to be taken apart.

use anarchy_store::{Notes, PersonId, Recap, Topic};

use super::*;

/// The first conversation, answered and rested, with where it stopped.
async fn rested() -> Result<Fixture> {
    let fixture = Fixture::new().await?;
    let turn = fixture.started().await?;
    fixture.finish(&turn, done("feito")).await?;
    let notes = Notes {
        own: "Notas".to_owned(),
        recap: Some("Falta o traslado.".to_owned()),
    };
    let id = fixture.conversation.id.clone();
    fixture
        .store
        .keep_summary(id, fixture.nina.clone(), 20, Some(notes), Usage::default())
        .await?;
    Ok(fixture)
}

async fn recap(fixture: &Fixture, person: PersonId, quiet_since: i64) -> Result<Option<Recap>> {
    let id = fixture.conversation.id.clone();
    let view = fixture
        .store
        .long_view(id, person, quiet_since, quiet_since)
        .await?;
    Ok(view.recap)
}

#[tokio::test]
async fn where_one_stopped_is_told_to_who_asked_after_days_and_until_they_write() -> Result<()> {
    let fixture = rested().await?;
    let told = recap(&fixture, PersonId::owner(), 1_000).await?;
    let told = told.context("nothing is told")?;
    assert_eq!(told.text, "Falta o traslado.");
    assert_eq!(told.at, 15);

    let soon = recap(&fixture, PersonId::owner(), 5).await?;
    assert_eq!(soon, None, "not left alone long enough");
    let other = recap(&fixture, PersonId::random(), 1_000).await?;
    assert_eq!(other, None, "it is of who asked");
    fixture.send("voltei", &fixture.nina).await?;
    assert_eq!(recap(&fixture, PersonId::owner(), 1_000).await?, None);
    Ok(())
}

#[tokio::test]
async fn the_places_to_jump_to_are_what_was_written_after_a_pause() -> Result<()> {
    let fixture = Fixture::new().await?;
    for (at, text) in [(20, "logo depois"), (500, "Passagens"), (505, "e o hotel")] {
        let message = NewMessage {
            at,
            ..message(text)
        };
        let id = fixture.conversation.id.clone();
        fixture.store.send(id, message, Vec::new()).await?;
    }
    let id = fixture.conversation.id.clone();
    let topics = fixture.store.topics(id, 100, 10).await?;
    let names: Vec<_> = topics.into_iter().map(|Topic { text, .. }| text).collect();
    assert_eq!(names, ["Passagens", "primeiro"]);
    Ok(())
}

#[tokio::test]
async fn a_message_is_offered_once_and_separated_once() -> Result<()> {
    let fixture = rested().await?;
    let from = fixture.conversation.id.clone();
    let person = PersonId::owner();
    let so_far = fixture.store.so_far(from.clone(), 3, 30).await?;
    assert_eq!(so_far, None, "too short to be of two subjects");
    assert!(fixture.store.so_far(from.clone(), 1, 30).await?.is_some());

    let held = message("outro assunto");
    assert!(fixture.store.hold(from.clone(), held.clone()).await?);
    assert!(fixture.next().await?.is_none(), "nobody is asked yet");
    let view = fixture
        .store
        .long_view(from.clone(), person.clone(), 0, 0)
        .await?;
    assert_eq!(view.offer, Some(held.id.clone()));
    let other = PersonId::random();
    let view = fixture.store.long_view(from.clone(), other, 0, 0).await?;
    assert_eq!(view.offer, None);

    let to = Conversation {
        id: ConversationId::random(),
        title: "outro assunto".to_owned(),
        ..fixture.conversation.clone()
    };
    let separate = || {
        let who = (vec![fixture.nina.clone()], None);
        fixture.store.answer_held(
            from.clone(),
            held.id.clone(),
            person.clone(),
            Some(to.clone()),
            who,
        )
    };
    assert!(separate().await?);
    assert!(!separate().await?);
    assert_eq!(fixture.texts().await?, ["primeiro", "feito"]);
    let turn = fixture.started().await?;
    let recalled = turn.recalled.context("it takes where the other stood")?;
    assert!(recalled.carried);
    assert_eq!(recalled.notes, "Falta o traslado.");
    assert!(fixture.next().await?.is_none(), "answered once");

    let view = fixture.store.long_view(to.id.clone(), person, 0, 0).await?;
    assert_eq!(view.from, Some((from.clone(), "Pix".to_owned())));
    // Never offered again there.
    assert_eq!(fixture.store.so_far(from, 1, 30).await?, None);
    Ok(())
}
