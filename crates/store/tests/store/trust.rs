//! A yes for the rest of one request, and what the person chose of each bot.

use anarchy_store::{Area, Level, Rule, Trust};

use super::*;

/// The time `next_turn` is asked at in these tests, so that a turn put back then may start.
const NOW: i64 = 15;

/// Asks to run `make` and answers "only in this request", with the turn that goes on still to
/// begin.
async fn answered() -> Result<Fixture> {
    let fixture = Fixture::new().await?;
    let request = fixture.asked(1000).await?;
    fixture
        .store
        .answer(request, Answer::Turn, None, false, 20)
        .await?;
    Ok(fixture)
}

/// The same, with that turn begun.
async fn gone_on() -> Result<(Fixture, StartedTurn)> {
    let fixture = answered().await?;
    let turn = fixture.writing("vou").await?;
    assert!(turn.answered.iter().all(|one| one.answer == Answer::Turn));
    Ok((fixture, turn))
}

impl Fixture {
    /// Whether `make` may run again in a turn, asked as what stays inside or as what leaves.
    async fn holds(&self, turn: TurnId, leaving: bool) -> Result<bool> {
        let id = self.conversation.id.clone();
        let nina = self.nina.clone();
        let found = self
            .store
            .allowed(id, nina, exact("make"), leaving, true, Some(turn))
            .await?;
        Ok(found.is_some())
    }
}

#[tokio::test]
async fn a_yes_for_one_request_holds_until_its_turn_ends() -> Result<()> {
    for ending in [TurnResult::Done, TurnResult::Stopped] {
        let (fixture, turn) = gone_on().await?;
        assert!(fixture.holds(turn.id, false).await?);
        assert!(fixture.holds(turn.id, false).await?);
        // What leaves is asked each time.
        assert!(!fixture.holds(turn.id, true).await?);
        assert!(!fixture.allowed("make").await?);

        fixture.finish(&turn, end("pronto", ending.clone())).await?;

        assert!(!fixture.holds(turn.id, false).await?, "{ending:?}");
        fixture.send("e agora", &fixture.nina).await?;
        let next = fixture.started().await?;
        assert!(!fixture.holds(next.id, false).await?, "{ending:?}");
    }
    Ok(())
}

#[tokio::test]
async fn a_restart_ends_it_only_for_the_turn_that_was_running() -> Result<()> {
    let (fixture, turn) = gone_on().await?;
    let fixture = fixture.restart_at(NOW).await?;
    let again = fixture.started().await?;
    assert!(!fixture.holds(turn.id, false).await?);
    assert!(!fixture.holds(again.id, false).await?);

    // Answered and not begun: the request is still to be answered.
    let fixture = answered().await?.restart_at(30).await?;
    let turn = fixture.next().await?;
    let turn = turn.context("nothing goes on")?;
    assert!(fixture.holds(turn.id, false).await?);
    Ok(())
}

#[tokio::test]
async fn what_was_chosen_of_a_bot_is_kept_and_rules_are_of_one_person() -> Result<()> {
    let fixture = Fixture::new().await?;
    let store = &fixture.store;
    assert_eq!(store.trust(fixture.nina.clone()).await?, Trust::default());

    let mut trust = Trust::default();
    trust.areas.insert(Area::Mail, Level::Looks);
    trust.sites = Some(vec!["banco.example".to_owned()]);
    store.set_trust(fixture.nina.clone(), trust.clone()).await?;

    assert_eq!(store.trust(fixture.nina.clone()).await?, trust);
    assert_eq!(store.trust(fixture.ivo.clone()).await?, Trust::default());
    let missing = store.set_trust(AgentId::random(), trust).await;
    assert!(matches!(missing, Err(StoreError::NotFound(_))));

    let (owner, other) = (PersonId::owner(), PersonId::random());
    let text = "Pergunte antes de falar com a Dona Lúcia.".to_owned();
    store
        .add_rule(owner.clone(), "r1".to_owned(), text.clone(), 1)
        .await?;
    let rules = store.rules(owner.clone()).await?;
    let kept = Rule {
        id: "r1".to_owned(),
        text,
    };
    assert_eq!(rules, [kept]);
    assert!(store.rules(other.clone()).await?.is_empty());
    let theirs = store.remove_rule(other, "r1".to_owned()).await;
    assert!(matches!(theirs, Err(StoreError::NotFound(_))));
    store.remove_rule(owner.clone(), "r1".to_owned()).await?;
    assert!(store.rules(owner).await?.is_empty());
    Ok(())
}
