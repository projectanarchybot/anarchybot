//! The rules of a group and of being away, on a real database file.

use anarchy_store::{StandIn, StoreError};

use super::{going_back::joined, *};

const HOUR: i64 = 60 * 60 * 1000;

/// The owner, another person of the house and a group of both bots.
struct House {
    fixture: Fixture,
    bia: PersonId,
    group: ConversationId,
}

async fn house() -> Result<House> {
    let fixture = Fixture::new().await?;
    let bia = joined(&fixture.store, "Bia").await?;
    let group = ConversationId::random();
    let conversation = Conversation {
        id: group.clone(),
        project_id: fixture.conversation.project_id.clone(),
        title: "Casa".to_owned(),
        agent_ids: vec![fixture.nina.clone(), fixture.ivo.clone()],
    };
    fixture
        .store
        .create_conversation(conversation, message("oi"), vec![fixture.nina.clone()])
        .await?;
    Ok(House {
        fixture,
        bia,
        group,
    })
}

impl House {
    async fn says(&self, person: &PersonId, text: &str) -> Result<Sent, StoreError> {
        let mut said = message(text);
        said.by = Some(person.clone());
        self.fixture
            .store
            .send(self.group.clone(), said, Vec::new())
            .await
    }

    /// The owner is away from 100 to `until`, and asks Bia to answer for them.
    async fn away_until(&self, until: i64) -> Result<()> {
        let away = StandIn {
            person: PersonId::owner(),
            delegate: Some(self.bia.clone()),
            accepted: false,
            since: 100,
            until,
            routines: true,
        };
        Ok(self.fixture.store.go_away(away).await?)
    }

    /// The same, until the fifth hour, which Bia accepted.
    async fn stood_in(&self) -> Result<()> {
        self.away_until(5 * HOUR).await?;
        self.fixture
            .store
            .answer_stand_in(self.bia.clone(), PersonId::owner(), true, 200)
            .await?;
        Ok(())
    }

    /// A request of the owner that waits, of the kind who stands in may or may not answer.
    async fn waits(&self, delegable: bool) -> Result<ApprovalId> {
        let turn = self.fixture.started().await?;
        let approval = Approval {
            change: None,
            id: ApprovalId::random(),
            kind: StepKind::Command,
            target: "make".to_owned(),
            command: Some("make".to_owned()),
            reason: None,
            expires_at: 9 * HOUR,
            answer: None,
            by: None,
            explained: Vec::new(),
            each_time: false,
            cost: None,
            proof: false,
            weight: Weight::Light,
            why: None,
            worked: None,
            origin: None,
            coded: false,
        };
        let id = approval.id.clone();
        let asked = self.fixture.store.ask(Ask {
            picture: None,
            delegable,
            message_id: turn.answer.id.clone(),
            conversation_id: turn.conversation_id.clone(),
            agent_id: turn.agent.id.clone(),
            turn: turn.id,
            exact: exact("make"),
            approval,
            at: 16,
        });
        asked.await?.context("not kept")?;
        Ok(id)
    }
}

/// Somebody kept out of writing sends all the same.
#[tokio::test]
async fn only_who_was_chosen_writes_in_the_group() -> Result<()> {
    let house = house().await?;
    let store = &house.fixture.store;
    let owner = PersonId::owner();
    store
        .set_writers(house.group.clone(), Some(vec![owner.clone()]))
        .await?;

    let refused = house.says(&house.bia, "eu também").await;
    assert!(
        matches!(refused, Err(StoreError::Refused(_))),
        "{refused:?}"
    );
    house.says(&owner, "só eu").await?;
    let nobody = store
        .set_writers(house.group.clone(), Some(Vec::new()))
        .await;
    assert!(matches!(nobody, Err(StoreError::Refused(_))), "{nobody:?}");

    store.set_writers(house.group.clone(), None).await?;
    house.says(&house.bia, "agora sim").await?;
    Ok(())
}

/// A bot stopped in a group is stopped everywhere, or a bot that is not there is stopped.
#[tokio::test]
async fn a_bot_is_stopped_in_one_group_alone() -> Result<()> {
    let house = house().await?;
    let store = &house.fixture.store;
    let ivo = house.fixture.ivo.clone();
    store
        .stop_here(house.group.clone(), ivo.clone(), true)
        .await?;

    assert_eq!(
        store.stopped_here(house.group.clone()).await?,
        std::slice::from_ref(&ivo)
    );
    let alone = house.fixture.conversation.id.clone();
    assert!(store.stopped_here(alone.clone()).await?.is_empty());
    assert!(store.stop_here(alone, ivo, true).await.is_err());
    Ok(())
}

/// Who stands in sees or answers before accepting, sees what is the person's alone to answer, or
/// reads the name of a conversation that is not theirs.
#[tokio::test]
async fn who_stands_in_gets_only_those_requests_and_only_after_accepting() -> Result<()> {
    let house = house().await?;
    let store = &house.fixture.store;
    let owner = PersonId::owner();
    house.away_until(5 * HOUR).await?;
    let may = house.waits(true).await?;

    let before = store.away_of(house.bia.clone(), 200).await?;
    assert_eq!(before.asking.len(), 1);
    assert!(before.standing.is_empty());
    let early = store.stand_for(house.bia.clone(), may.clone(), 200).await;
    assert!(early.is_err(), "{early:?}");

    store
        .answer_stand_in(house.bia.clone(), owner.clone(), true, 200)
        .await?;
    let standing = store.away_of(house.bia.clone(), 200).await?.standing;
    let waiting = &standing.first().context("nobody to stand for")?.waiting;
    assert_eq!(waiting.len(), 1);
    assert!(waiting.iter().all(|asked| asked.title.is_empty()));
    assert_eq!(
        store.stand_for(house.bia.clone(), may.clone(), 200).await?,
        owner
    );
    let other = store.stand_for(house.bia.clone(), ApprovalId::random(), 200);
    assert!(other.await.is_err());
    Ok(())
}

/// Paying, passwords, deleting and publishing are answered by who stands in.
#[tokio::test]
async fn what_is_not_delegable_waits_for_the_person() -> Result<()> {
    let house = house().await?;
    let store = &house.fixture.store;
    house.stood_in().await?;
    let kept = house.waits(false).await?;

    let standing = store.away_of(house.bia.clone(), 200).await?.standing;
    assert!(standing.iter().all(|one| one.waiting.is_empty()));
    assert!(
        store
            .stand_for(house.bia.clone(), kept.clone(), 200)
            .await
            .is_err()
    );
    assert_eq!(store.stands_in_for(kept, 200).await?, None);
    Ok(())
}

/// Standing in goes on after the time, or after who stands in was taken out of the house.
#[tokio::test]
async fn standing_in_ends_by_itself_and_with_the_access() -> Result<()> {
    let house = house().await?;
    let store = &house.fixture.store;
    house.stood_in().await?;
    let may = house.waits(true).await?;

    let late = store.away_of(house.bia.clone(), 6 * HOUR).await?;
    assert!(late.standing.is_empty());
    assert!(
        store
            .stand_for(house.bia.clone(), may.clone(), 6 * HOUR)
            .await
            .is_err()
    );

    store.remove_person(house.bia.clone(), 300).await?;
    assert_eq!(store.stands_in_for(may.clone(), 400).await?, None);
    assert!(store.stand_for(house.bia.clone(), may, 400).await.is_err());
    Ok(())
}

/// The sum-up is offered after a short absence or for little, or never goes away.
#[tokio::test]
async fn what_was_missed_is_offered_after_a_long_absence_and_for_a_while() -> Result<()> {
    let house = house().await?;
    let store = &house.fixture.store;
    let owner = PersonId::owner();
    let comes = |at: i64| store.read_by(house.bia.clone(), house.group.clone(), at);
    comes(1000).await?;
    for number in 0..19 {
        house.says(&owner, &format!("recado {number}")).await?;
    }
    assert_eq!(comes(1000 + 5 * HOUR).await?, None);

    for number in 0..20 {
        house.says(&owner, &format!("mais {number}")).await?;
    }
    let back = 1000 + 10 * HOUR;
    let missed = comes(back).await?.context("not offered")?;
    assert_eq!(missed.count, 20);
    assert_eq!(missed.since, 1000 + 5 * HOUR);
    let opened = store.long_view(house.group.clone(), house.bia.clone(), 0, back);
    assert_eq!(opened.await?.missed, Some(missed));
    let soon = store.missed(house.group.clone(), house.bia.clone(), back + HOUR / 6);
    assert!(soon.await?.is_some());
    let gone = store.missed(house.group.clone(), house.bia.clone(), back + HOUR);
    assert!(gone.await?.is_none());
    Ok(())
}

/// Somebody is said to have read what they never saw, or who does not tell is shown.
#[tokio::test]
async fn who_read_is_told_only_by_who_tells() -> Result<()> {
    let house = house().await?;
    let store = &house.fixture.store;
    let owner = PersonId::owner();
    let said = message("saímos às 7");
    let id = said.id.clone();
    store.send(house.group.clone(), said, Vec::new()).await?;
    let readers = || store.readers(house.group.clone(), id.clone(), owner.clone(), Vec::new());
    assert!(readers().await?.is_empty());

    store
        .read_by(house.bia.clone(), house.group.clone(), 1000)
        .await?;
    assert_eq!(readers().await?, std::slice::from_ref(&house.bia));
    let not_theirs = store.readers(
        house.group.clone(),
        id.clone(),
        house.bia.clone(),
        Vec::new(),
    );
    assert!(not_theirs.await.is_err());
    Ok(())
}
