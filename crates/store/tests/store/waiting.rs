//! What a person already has waiting is not asked of them again.

use anarchy_store::{Browser, BrowserId, Invitation, InvitationId, Role};

use super::*;

impl Fixture {
    /// The turn of Nina for a new conversation, opened by `by`, the owner when absent.
    async fn elsewhere(&self, by: Option<PersonId>) -> Result<StartedTurn> {
        let conversation = Conversation {
            id: ConversationId::random(),
            title: "Outra".to_owned(),
            ..self.conversation.clone()
        };
        let opening = NewMessage {
            by,
            ..message("de novo")
        };
        self.store
            .create_conversation(conversation, opening, vec![self.nina.clone()])
            .await?;
        self.started().await
    }

    /// Someone of the house besides the owner.
    pub(super) async fn joined(&self) -> Result<PersonId> {
        let invitation = Invitation {
            id: InvitationId::random(),
            label: "bia".to_owned(),
            role: Role::Member,
            conversation_id: None,
            ends_at: 100,
            places: 1,
            used: 0,
        };
        self.store.add_invitation(invitation, [1; 32], 0).await?;
        let person = PersonId::random();
        let browser = Browser {
            id: BrowserId::random(),
            name: "Firefox".to_owned(),
            seen_at: 9,
            person_id: person.clone(),
            extension: false,
            anywhere: false,
        };
        let entered = self
            .store
            .accept_invitation([1; 32], "Bia".to_owned(), [2; 32], browser, 0)
            .await?;
        assert!(entered);
        Ok(person)
    }
}

#[tokio::test]
async fn what_waits_is_not_asked_again_in_another_conversation() -> Result<()> {
    let fixture = Fixture::new().await?;
    let first = fixture.asked(SIX_HOURS).await?;
    let turn = fixture.elsewhere(None).await?;
    assert_eq!(turn.waiting, ["Bash make"]);
    assert!(fixture.asking(&turn, "make", SIX_HOURS).await?.is_none());
    // One character apart is another request.
    assert!(fixture.asking(&turn, "maker", SIX_HOURS).await?.is_some());
    // The yes given to the first is for it alone.
    fixture
        .store
        .answer(first, Answer::Once, None, true, 17)
        .await?;
    let conversation = turn.conversation_id.clone();
    let allowed = fixture
        .store
        .allowed(
            conversation,
            fixture.nina.clone(),
            exact("make"),
            false,
            true,
            None,
        )
        .await?;
    assert!(allowed.is_none());
    Ok(())
}

#[tokio::test]
async fn once_refused_or_past_its_time_it_may_be_asked_again() -> Result<()> {
    let fixture = Fixture::new().await?;
    let first = fixture.asked(SIX_HOURS).await?;
    let turn = fixture.elsewhere(None).await?;
    fixture
        .store
        .answer(first, Answer::Refuse, None, true, 17)
        .await?;
    assert!(fixture.asking(&turn, "make", SIX_HOURS).await?.is_some());

    let fixture = Fixture::new().await?;
    // Its time ends at the very moment the second one is asked.
    fixture.asked(16).await?;
    let turn = fixture.elsewhere(None).await?;
    assert!(fixture.asking(&turn, "make", SIX_HOURS).await?.is_some());
    Ok(())
}

#[tokio::test]
async fn of_two_at_once_only_one_is_born() -> Result<()> {
    let fixture = Fixture::new().await?;
    let here = fixture.started().await?;
    let there = fixture.elsewhere(None).await?;
    let (one, other) = tokio::join!(
        fixture.asking(&here, "make", SIX_HOURS),
        fixture.asking(&there, "make", SIX_HOURS)
    );
    assert_ne!(one?.is_some(), other?.is_some());
    Ok(())
}

#[tokio::test]
async fn another_person_asks_on_their_own_and_hears_nothing_of_it() -> Result<()> {
    let fixture = Fixture::new().await?;
    fixture.asked(SIX_HOURS).await?;
    let person = fixture.joined().await?;
    let turn = fixture.elsewhere(Some(person)).await?;
    assert!(turn.waiting.is_empty());
    assert!(fixture.asking(&turn, "make", SIX_HOURS).await?.is_some());
    Ok(())
}
