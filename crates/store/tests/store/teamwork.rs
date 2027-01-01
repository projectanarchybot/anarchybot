//! More than one on a task, what each may spend, and who waits at the door.

use anarchy_store::{
    Browser, BrowserId, ConversationId, Handed, Invitation, InvitationId, Item, ItemFilter, ItemId,
    JoinAsked, Next, PersonId, Role, Stage, Start,
};
use rusqlite::{Connection, params};

use super::{
    items::{author, item},
    *,
};

const AT: i64 = 1_000;
/// A moment of a month that is not the first of all, which counts as already told.
const NOW: i64 = 1_800_000_000_000;

fn browser(at: i64) -> Browser {
    Browser {
        id: BrowserId::random(),
        name: "Firefox".to_owned(),
        seen_at: at,
        person_id: PersonId::random(),
        extension: false,
        anywhere: false,
    }
}

/// The fixture with nothing in line.
async fn quiet() -> Result<Fixture> {
    let fixture = Fixture::new().await?;
    let first = fixture.started().await?;
    fixture.finish(&first, done("pronto")).await?;
    Ok(fixture)
}

/// A link with this token byte, good for a long while.
async fn link(
    fixture: &Fixture,
    token: u8,
    places: u32,
    guest_of: Option<ConversationId>,
) -> Result<InvitationId> {
    let id = InvitationId::random();
    let invitation = Invitation {
        id: id.clone(),
        label: String::new(),
        role: Role::Member,
        conversation_id: guest_of,
        ends_at: i64::MAX,
        places,
        used: 0,
    };
    fixture
        .store
        .add_invitation(invitation, [token; 32], 0)
        .await?;
    Ok(id)
}

/// Somebody who came in by a link.
async fn person(
    fixture: &Fixture,
    token: u8,
    name: &str,
    guest_of: Option<ConversationId>,
) -> Result<PersonId> {
    link(fixture, token, 1, guest_of).await?;
    let entering = browser(5);
    let id = entering.person_id.clone();
    let hash = [token.saturating_add(100); 32];
    ensure!(
        fixture
            .store
            .accept_invitation([token; 32], name.to_owned(), hash, entering, 0)
            .await?
    );
    Ok(id)
}

/// A task of the owner that nobody else sees.
async fn task(fixture: &Fixture, agent: Option<AgentId>) -> Result<ItemId> {
    let id = ItemId::random();
    let owner = PersonId::owner();
    let card = Item {
        stage: Some(Stage::Todo),
        agent_id: agent,
        ..item(&id, Some(&owner), "Festa")
    };
    fixture
        .store
        .change_items(Some(owner), vec![id.clone()], author(), AT, move |_, _| {
            Ok(Some(card.clone()))
        })
        .await?;
    Ok(id)
}

/// A house with two more in it besides the owner.
async fn house() -> Result<(Fixture, PersonId, PersonId)> {
    let fixture = Fixture::new().await?;
    let bia = person(&fixture, 1, "Bia", None).await?;
    let caio = person(&fixture, 2, "Caio", None).await?;
    Ok((fixture, bia, caio))
}

/// A task with Bia on it beside the owner.
async fn shared_with_bia() -> Result<(Fixture, PersonId, ItemId)> {
    let fixture = Fixture::new().await?;
    let bia = person(&fixture, 1, "Bia", None).await?;
    let id = task(&fixture, None).await?;
    joins(&fixture, &id, bia.as_str(), false).await?;
    Ok((fixture, bia, id))
}

async fn joins(fixture: &Fixture, id: &ItemId, who: &str, bot: bool) -> Result<()> {
    let owner = PersonId::owner();
    Ok(fixture
        .store
        .join_task(owner, id.clone(), who.to_owned(), bot, AT)
        .await?)
}

async fn stage_of(fixture: &Fixture, id: &ItemId) -> Result<Option<Stage>> {
    let owner = Some(PersonId::owner());
    Ok(fixture.store.item(owner, id.clone()).await?.stage)
}

fn handed(id: &str, at: i64) -> Handed {
    Handed {
        id: id.to_owned(),
        text: "Lista pronta".to_owned(),
        documents: Vec::new(),
        at,
    }
}

async fn answers(fixture: &Fixture, by: &PersonId, delivery: &str, yes: bool) -> Result<()> {
    let why = if yes { "" } else { "Falta a Carla" };
    fixture
        .store
        .judge(
            by.clone(),
            delivery.to_owned(),
            yes,
            why.to_owned(),
            message(why),
        )
        .await?;
    Ok(())
}

#[tokio::test]
async fn being_listed_shows_the_task_and_nothing_else() -> Result<()> {
    let (fixture, bia, caio) = house().await?;
    let guest = person(&fixture, 3, "Davi", Some(fixture.conversation.id.clone())).await?;
    let id = task(&fixture, None).await?;

    let listed = |person: PersonId| {
        let filter = ItemFilter {
            limit: 100,
            ..ItemFilter::default()
        };
        fixture.store.items(Some(person), filter)
    };
    assert!(listed(bia.clone()).await?.is_empty(), "not listed yet");

    // A guest is never on a task.
    let owner = PersonId::owner();
    let refused = fixture
        .store
        .join_task(owner, id.clone(), guest.as_str().to_owned(), false, AT)
        .await;
    assert!(refused.is_err(), "{refused:?}");

    joins(&fixture, &id, bia.as_str(), false).await?;
    let seen = listed(bia.clone()).await?;
    let seen = seen.first().context("who is listed sees the task")?;
    assert_eq!(seen.title, "Festa");
    assert_eq!(seen.conversation_id, None);
    assert!(listed(caio).await?.is_empty());
    let change = fixture
        .store
        .change_items(Some(bia.clone()), vec![id.clone()], author(), AT, |_, _| {
            Ok(None)
        })
        .await;
    assert!(change.is_err(), "seeing is not changing: {change:?}");
    let team = fixture.store.task_team(bia, id).await?;
    assert!(!team.manages);
    assert!(!team.checks);
    assert!(team.others.is_empty());
    Ok(())
}

#[tokio::test]
async fn two_listed_at_once_are_both_kept_and_one_left_alone_is_as_before() -> Result<()> {
    let (fixture, bia, caio) = house().await?;
    let id = task(&fixture, None).await?;

    let (first, second) = tokio::join!(
        joins(&fixture, &id, bia.as_str(), false),
        joins(&fixture, &id, caio.as_str(), false),
    );
    first?;
    second?;
    let owner = PersonId::owner();
    let team = fixture.store.task_team(owner.clone(), id.clone()).await?;
    assert_eq!(team.people.len(), 3, "the owner and the two");
    assert_eq!(team.people.iter().filter(|one| one.leads).count(), 1);

    for who in [&bia, &caio] {
        fixture
            .store
            .leave_task(owner.clone(), id.clone(), who.as_str().to_owned(), AT)
            .await?;
    }
    let team = fixture.store.task_team(owner, id.clone()).await?;
    assert!(team.people.is_empty());
    assert_eq!(stage_of(&fixture, &id).await?, Some(Stage::Todo));
    Ok(())
}

#[tokio::test]
async fn the_bot_put_to_answer_for_a_task_is_the_one_it_starts_with() -> Result<()> {
    let (fixture, bia, id) = shared_with_bia().await?;
    let owner = PersonId::owner();
    let nina = fixture.nina.to_string();
    joins(&fixture, &id, &nina, true).await?;
    let agent = || fixture.store.item(Some(owner.clone()), id.clone());
    for who in [nina, bia.as_str().to_owned()] {
        fixture
            .store
            .lead_task(owner.clone(), id.clone(), who, AT)
            .await?;
        // A person who answers for it leaves the bot that works on it where it was.
        assert_eq!(agent().await?.agent_id, Some(fixture.nina.clone()));
    }
    Ok(())
}

#[tokio::test]
async fn only_who_asked_approves_and_the_task_ends_with_the_last_part() -> Result<()> {
    let (fixture, bia, id) = shared_with_bia().await?;
    let owner = PersonId::owner();

    fixture
        .store
        .deliver(bia.clone(), id.clone(), handed("um", 2_000))
        .await?;
    assert_eq!(stage_of(&fixture, &id).await?, Some(Stage::Waiting));
    let again = fixture
        .store
        .deliver(bia.clone(), id.clone(), handed("dois", 2_001))
        .await;
    assert!(again.is_err(), "one waits already: {again:?}");
    assert!(answers(&fixture, &bia, "um", true).await.is_err());

    answers(&fixture, &owner, "um", false).await?;
    assert!(
        answers(&fixture, &owner, "um", true).await.is_err(),
        "only the first answer counts"
    );
    let team = fixture.store.task_team(owner.clone(), id.clone()).await?;
    let returned = team
        .people
        .iter()
        .find(|one| one.who == bia.as_str())
        .map(|one| one.returned);
    assert_eq!(returned, Some(1));

    fixture
        .store
        .deliver(bia.clone(), id.clone(), handed("tres", 3_000))
        .await?;
    answers(&fixture, &owner, "tres", true).await?;
    assert_ne!(
        stage_of(&fixture, &id).await?,
        Some(Stage::Done),
        "the part of who asked is still open"
    );
    fixture
        .store
        .finish_part(
            owner.clone(),
            id.clone(),
            owner.as_str().to_owned(),
            true,
            4_000,
        )
        .await?;
    assert_eq!(stage_of(&fixture, &id).await?, Some(Stage::Done));
    Ok(())
}

#[tokio::test]
async fn a_bot_hands_in_and_never_closes_a_task_of_several() -> Result<()> {
    let (fixture, _, id) = nina_with_bia().await?;

    // A bot that would mark it done is refused.
    let owner = Some(PersonId::owner());
    let closed = fixture
        .store
        .change_items(owner, vec![id.clone()], author(), AT, |_, before| {
            Ok(before.map(|card| Item {
                done_at: Some(AT),
                stage: Some(Stage::Done),
                ..card
            }))
        })
        .await;
    assert!(closed.is_err(), "{closed:?}");

    worked(&fixture, &id).await?;

    assert_eq!(stage_of(&fixture, &id).await?, Some(Stage::Waiting));
    let team = fixture
        .store
        .task_team(PersonId::owner(), id.clone())
        .await?;
    let delivery = team.deliveries.first().context("the bot handed in")?;
    assert!(delivery.bot);
    assert_eq!(delivery.approved, None);
    Ok(())
}

/// The owner starts the task, and its bot ends the turn well.
async fn worked(fixture: &Fixture, id: &ItemId) -> Result<()> {
    let start = Start {
        id: id.clone(),
        project_id: fixture.conversation.project_id.clone(),
        conversation_id: ConversationId::random(),
        title: "Festa".to_owned(),
        message: message("Festa"),
    };
    let owner = Some(PersonId::owner());
    fixture.store.start_item(owner, start).await?;
    let turn = fixture.started().await?;
    fixture.finish(&turn, done("feito")).await?;
    Ok(())
}

/// A task of Nina with Bia on it.
async fn nina_with_bia() -> Result<(Fixture, PersonId, ItemId)> {
    let fixture = quiet().await?;
    let bia = person(&fixture, 1, "Bia", None).await?;
    let id = task(&fixture, Some(fixture.nina.clone())).await?;
    joins(&fixture, &id, bia.as_str(), false).await?;
    Ok((fixture, bia, id))
}

/// A task of Nina with Bia on it, where Nina answers for it and has handed in.
async fn handed_in_by_nina() -> Result<(Fixture, PersonId, ItemId)> {
    let (fixture, bia, id) = nina_with_bia().await?;
    let owner = PersonId::owner();
    let nina = fixture.nina.to_string();
    fixture
        .store
        .lead_task(owner.clone(), id.clone(), nina, AT)
        .await?;
    worked(&fixture, &id).await?;
    Ok((fixture, bia, id))
}

#[tokio::test]
async fn a_bot_removed_leaves_the_task_and_who_asked_answers_for_it() -> Result<()> {
    let (fixture, bia, id) = handed_in_by_nina().await?;
    let owner = PersonId::owner();
    let removed = fixture.nina.clone();
    fixture
        .store
        .remove_agent(removed.clone(), owner.clone(), 3_000)
        .await?;

    let team = fixture.store.task_team(owner.clone(), id.clone()).await?;
    let on_it: Vec<&str> = team.people.iter().map(|one| one.who.as_str()).collect();
    assert_eq!(on_it, [owner.as_str(), bia.as_str()]);
    assert!(team.people.first().is_some_and(|one| one.leads));
    assert!(
        !team.others.iter().any(|one| one.who == removed.as_str()),
        "and it is not offered again"
    );
    // What it handed in stays, with its name.
    let delivery = team.deliveries.first().context("the delivery stays")?;
    assert_eq!(delivery.name, "Nina");
    // Asking it for changes gives nobody work.
    let judged = fixture
        .store
        .judge(
            owner,
            delivery.id.clone(),
            false,
            "Falta".to_owned(),
            message("Falta"),
        )
        .await?;
    assert_eq!(judged.asked_again, None);
    Ok(())
}

#[tokio::test]
async fn a_task_left_with_one_when_a_bot_retires_still_shows_what_it_handed_in() -> Result<()> {
    let (fixture, bia, id) = handed_in_by_nina().await?;
    let owner = PersonId::owner();
    fixture
        .store
        .leave_task(owner.clone(), id.clone(), bia.as_str().to_owned(), AT)
        .await?;
    fixture
        .store
        .retire(fixture.nina.clone(), None, 3_000)
        .await?;

    let team = fixture.store.task_team(owner.clone(), id.clone()).await?;
    assert!(team.people.is_empty(), "one alone is no team");
    assert_eq!(
        team.deliveries.first().map(|one| one.name.as_str()),
        Some("Nina")
    );
    assert!(
        !team
            .others
            .iter()
            .any(|one| one.who == fixture.nina.as_str()),
        "a retired bot is not offered"
    );
    Ok(())
}

#[tokio::test]
async fn a_person_at_their_limit_is_held_once_and_the_owner_never_is() -> Result<()> {
    let fixture = quiet().await?;
    let bia = person(&fixture, 1, "Bia", None).await?;
    let store = &fixture.store;
    assert!(
        store
            .set_person_limit(PersonId::owner(), Some(1.0))
            .await
            .is_err()
    );
    store.set_person_limit(bia.clone(), Some(1.0)).await?;

    let asked_by_bia = |text: &str| NewMessage {
        by: Some(bia.clone()),
        ..message(text)
    };
    let send = |message: NewMessage| {
        let id = fixture.conversation.id.clone();
        store.send(id, message, vec![fixture.nina.clone()])
    };
    send(asked_by_bia("um")).await?;
    let turn = fixture.started().await?;
    let usage = Usage {
        cost_usd: Some(2.0),
        ..Usage::default()
    };
    let spent = TurnEnd {
        at: NOW,
        usage,
        ..done("caro")
    };
    fixture.finish(&turn, spent).await?;

    let next = || store.next_turn(MessageId::random(), NOW, u32::MAX, None);
    send(asked_by_bia("dois")).await?;
    let held = next().await?;
    assert!(
        matches!(&held, Some(Next::OverPersonLimit { reached: Some(who), .. }) if *who == bia),
        "{held:?}"
    );
    send(asked_by_bia("três")).await?;
    let held = next().await?;
    assert!(
        matches!(held, Some(Next::OverPersonLimit { reached: None, .. })),
        "{held:?}"
    );

    send(message("do dono")).await?;
    assert!(matches!(next().await?, Some(Next::Started(_))));
    Ok(())
}

#[tokio::test]
async fn who_waits_at_the_door_is_nobody_until_a_yes() -> Result<()> {
    let fixture = Fixture::new().await?;
    let store = &fixture.store;
    let invitation = link(&fixture, 7, 1, None).await?;
    store
        .mark_invitation(invitation, PersonId::owner(), true)
        .await?;

    let straight = store
        .accept_invitation([7; 32], "Carla".to_owned(), [8; 32], browser(NOW), 0)
        .await?;
    assert!(!straight, "a link that asks lets nobody straight in");

    let ask = |id: &'static str, token: u8| {
        store.ask_to_join(
            [7; 32],
            id.to_owned(),
            "Carla".to_owned(),
            [token; 32],
            "Firefox".to_owned(),
            NOW,
        )
    };
    let first = ask("a", 8).await?;
    assert!(
        matches!(first, JoinAsked::Waiting { tell: Some(_) }),
        "{first:?}"
    );
    assert_eq!(ask("b", 9).await?, JoinAsked::Taken);
    assert!(store.is_waiting_to_join([8; 32], NOW).await?);
    assert_eq!(store.browser([8; 32], 0, false).await?, None);
    assert_eq!(store.person_names().await?.len(), 0);
    assert!(
        !store
            .is_waiting_to_join([8; 32], NOW + 25 * 60 * 60 * 1000)
            .await?,
        "a request ends"
    );

    let came = store.answer_join("a".to_owned(), true, NOW, 0).await?;
    assert_eq!(came.map(|one| one.name), Some("Carla".to_owned()));
    assert!(store.browser([8; 32], 0, false).await?.is_some());
    assert!(
        store
            .answer_join("a".to_owned(), true, NOW, 0)
            .await
            .is_err()
    );
    Ok(())
}

#[tokio::test]
async fn a_link_taken_back_takes_who_waited_on_it() -> Result<()> {
    let fixture = Fixture::new().await?;
    let store = &fixture.store;
    let invitation = link(&fixture, 7, 3, None).await?;
    store
        .mark_invitation(invitation.clone(), PersonId::owner(), true)
        .await?;
    for (id, token, told) in [("a", 8_u8, true), ("b", 9, false)] {
        let asked = store
            .ask_to_join(
                [7; 32],
                id.to_owned(),
                "Carla".to_owned(),
                [token; 32],
                "Firefox".to_owned(),
                NOW,
            )
            .await?;
        let was_told = matches!(asked, JoinAsked::Waiting { tell: Some(_) });
        assert_eq!(was_told, told, "one notice for requests close together");
    }
    store.remove_invitation(invitation).await?;
    assert!(store.join_requests(NOW).await?.is_empty());
    assert!(!store.is_waiting_to_join([8; 32], NOW).await?);
    Ok(())
}

#[tokio::test]
async fn what_is_kept_of_a_person_leaves_with_them() -> Result<()> {
    let (fixture, bia, id) = shared_with_bia().await?;
    fixture
        .store
        .deliver(bia.clone(), id.clone(), handed("um", 2_000))
        .await?;
    fixture
        .store
        .set_person_limit(bia.clone(), Some(5.0))
        .await?;

    fixture.store.remove_person(bia.clone(), 3_000).await?;

    let connection = Connection::open(fixture.folder.path().join("test.db"))?;
    for sql in [
        "SELECT count(*) FROM item_people WHERE who = ?1",
        "SELECT count(*) FROM deliveries WHERE who = ?1 AND approved IS NULL",
        "SELECT count(*) FROM person_limits WHERE person = ?1",
    ] {
        let left: u32 = connection.query_row(sql, params![bia.as_str()], |row| row.get(0))?;
        assert_eq!(left, 0, "{sql}");
    }
    Ok(())
}
