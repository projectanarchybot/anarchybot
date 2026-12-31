//! The first steps of a person, the numbers of their month and the models they keep out.

use anarchy_store::{FirstSteps, OwnMonth};

use super::*;

const DAY: i64 = 24 * 60 * 60 * 1000;

fn steps(asked: Option<&AgentId>, photo: bool) -> FirstSteps {
    FirstSteps {
        asked: asked.cloned(),
        photo,
        routine: false,
        called: false,
    }
}

// Catches a step ticked by what did not happen: a question still unanswered, a picture that
// went with no message.
#[tokio::test]
async fn a_step_is_ticked_by_what_happened() -> Result<()> {
    let fixture = Fixture::new().await?;
    let (store, owner) = (&fixture.store, PersonId::owner());
    let turn = fixture.started().await?;
    let none = Some(steps(None, false));
    assert_eq!(store.first_steps(owner.clone(), 100).await?, none);

    fixture.finish(&turn, done("feito")).await?;
    let picture = Attachment {
        id: AttachmentId::random(),
        name: "recibo.png".to_owned(),
        bytes: 4,
        kind: AttachmentKind::Image,
        extension: "png".to_owned(),
        heard: None,
        said_in: None,
        message_id: None,
        pages: None,
        made: None,
        recorded: None,
    };
    let id = fixture.conversation.id.clone();
    store.add_attachment(id, picture, owner.clone(), 5).await?;
    fixture.send("guarde o recibo", &fixture.nina).await?;
    let asked = Some(steps(Some(&fixture.nina), true));
    assert_eq!(store.first_steps(owner, 100).await?, asked);
    Ok(())
}

#[tokio::test]
async fn the_card_goes_after_three_weeks_or_once_closed() -> Result<()> {
    let fixture = Fixture::new().await?;
    let (store, owner) = (&fixture.store, PersonId::owner());
    assert!(store.first_steps(owner.clone(), 20 * DAY).await?.is_some());
    assert!(store.first_steps(owner.clone(), 22 * DAY).await?.is_none());
    store.close_first_steps(owner.clone()).await?;
    store.close_first_steps(owner.clone()).await?;
    assert!(store.first_steps(owner, DAY).await?.is_none());
    Ok(())
}

// Catches what ended outside the month being counted in it.
#[tokio::test]
async fn a_month_counts_what_ended_within_it() -> Result<()> {
    let fixture = Fixture::new().await?;
    let (store, owner) = (&fixture.store, PersonId::owner());
    fixture
        .finish(&fixture.started().await?, done("feito"))
        .await?;
    let within = store.month(owner.clone(), 0, 100).await?;
    assert_eq!((within.bots, within.answers), (1, 1));
    assert_eq!(store.month(owner, 0, 20).await?, OwnMonth::default());
    Ok(())
}

#[tokio::test]
async fn a_hidden_model_is_told_with_the_order_until_it_is_shown_again() -> Result<()> {
    let fixture = Fixture::new().await?;
    let (store, owner) = (&fixture.store, PersonId::owner());
    let model = || "claude:haiku".to_owned();
    assert!(store.hide_model(owner.clone(), model(), true).await?);
    assert!(!store.hide_model(owner.clone(), model(), true).await?);
    let kept = store.arrangement(owner.clone()).await?.models;
    assert_eq!(kept, ["claude:haiku"]);
    assert!(store.hide_model(owner.clone(), model(), false).await?);
    assert!(store.arrangement(owner).await?.models.is_empty());
    Ok(())
}
