//! Who was left waiting is one person's alone, is told once, and is not written to after asking.

use anarchy_store::{NewWaiting, WaitingId, WaitingWay, WhoIsWaiting};

use super::*;

const LATER: i64 = 1_000;

fn marina(fixture: &Fixture, turn: &StartedTurn, person: PersonId, what: &str) -> NewWaiting {
    NewWaiting {
        person,
        agent_id: fixture.nina.clone(),
        conversation_id: fixture.conversation.id.clone(),
        turn: turn.id,
        message_id: turn.answer.id.clone(),
        who: "Marina".to_owned(),
        way: WaitingWay::Mail,
        address: "marina@exemplo.com".to_owned(),
        what: what.to_owned(),
        linked: "estoque#1".to_owned(),
        until_at: LATER,
    }
}

impl Fixture {
    async fn note_one(&self, turn: &StartedTurn, what: &str) -> Result<WaitingId> {
        let new = marina(self, turn, PersonId::owner(), what);
        let id = self.store.note_waiting(new, 1).await?;
        id.context("not noted")
    }

    /// One noted, with the message to them held by a request.
    async fn held(&self) -> Result<(StartedTurn, WaitingId, ApprovalId)> {
        let turn = self.started().await?;
        let id = self.note_one(&turn, "a bota 37").await?;
        let card = ApprovalId::random();
        let words = vec![(id.clone(), "Chegou!".to_owned())];
        self.store.hold_waiting(words, card.clone()).await?;
        Ok((turn, id, card))
    }

    async fn waiting_of(&self, person: PersonId, at: i64) -> Result<Vec<WhoIsWaiting>> {
        Ok(self
            .store
            .left_waiting(person, self.nina.clone(), at)
            .await?)
    }
}

#[tokio::test]
async fn who_waits_is_of_one_person_noted_once_and_not_past_its_day() -> Result<()> {
    let fixture = Fixture::new().await?;
    let bia = fixture.joined().await?;
    let turn = fixture.started().await?;

    let first = fixture.note_one(&turn, "a bota 37").await?;
    let again = fixture.note_one(&turn, "A bota 37").await?;

    assert_eq!(first, again);
    assert_eq!(fixture.waiting_of(PersonId::owner(), 2).await?.len(), 1);
    assert!(fixture.waiting_of(bia.clone(), 2).await?.is_empty());
    assert!(
        fixture
            .waiting_of(PersonId::owner(), LATER)
            .await?
            .is_empty()
    );
    assert!(fixture.store.drop_left_waiting(bia, first).await.is_err());
    Ok(())
}

#[tokio::test]
async fn what_a_request_holds_is_told_once_even_after_a_restart() -> Result<()> {
    let fixture = Fixture::new().await?;
    let (_, _, card) = fixture.held().await?;
    let path = fixture.folder.path().join("test.db");
    fixture.store.close();
    let store = Store::open(&path)?;

    let told = store.claim_waiting(card.clone(), 2).await?;

    assert_eq!(told.first().map(|one| one.words.as_str()), Some("Chegou!"));
    assert!(store.claim_waiting(card, 2).await?.is_empty());
    assert!(
        store
            .waiting_on("estoque#1".to_owned(), 2)
            .await?
            .is_empty()
    );
    Ok(())
}

#[tokio::test]
async fn who_asked_to_stop_is_not_noted_nor_told_again() -> Result<()> {
    let fixture = Fixture::new().await?;
    let (turn, id, card) = fixture.held().await?;

    fixture.store.stop_writing(PersonId::owner(), id).await?;

    assert!(fixture.store.claim_waiting(card, 2).await?.is_empty());
    let other = marina(&fixture, &turn, PersonId::owner(), "o horário de quinta");
    assert_eq!(fixture.store.note_waiting(other, 2).await?, None);
    Ok(())
}
