//! The card a bot puts under an answer to link a service: who gets it, what they say of it, and
//! the conversation going on once it is linked.

use anarchy_core::{Changer, Event, Holder, LinkOutcome, Returned};
use anarchy_store::{AgentId, Autonomy, BrowserId, ConversationId, Engine, PersonId};
use anyhow::{Context, Result, bail};
use engine_lab::{FakeMcp, FakeSignIn, Team, events_until, request};
use rusqlite::Connection;
use tokio::sync::broadcast::Receiver;

use super::{
    ask, connectors::allowing_all, converse_and_wait, fake, guests::invited, joined, last_text,
    until_done,
};

const ORIGIN: &str = "http://127.0.0.1:4317";
const BY_NAME: &str = r#"tool offer_service {"words":"Todoist"}"#;
/// Asks for the service without writing its name, as a page would get a bot to.
const UNNAMED: &str = r#"tool offer_service {"words":"\u0074odoist"}"#;
const PUT: &str = "ok: Its card";
const REFUSED: &str = "ok: They said not now";

struct House {
    /// The services of the store answer while it is kept.
    _mcp: FakeMcp,
    team: Team,
    nina: AgentId,
}

async fn house() -> Result<House> {
    let mcp = FakeMcp::start().await?;
    let address = mcp.address("marked");
    let team = Team::start_with(fake(), 4, |settings| {
        settings.store_address = Some(address);
    })
    .await?;
    let nina = team
        .agent_with("Nina", Engine::Claude, |profile| {
            profile.autonomy = Autonomy::Act;
        })
        .await?;
    Ok(House {
        _mcp: mcp,
        team,
        nina,
    })
}

/// The services with a card waiting for `person` there.
async fn waiting(team: &Team, id: &ConversationId, person: &PersonId) -> Result<Vec<String>> {
    let view = team.core.long_view(id.clone(), person.clone()).await?;
    Ok(view
        .service_offers
        .into_iter()
        .map(|one| one.service)
        .collect())
}

/// A conversation of the owner where `text` was asked of the bot, and what it then said.
async fn asked(team: &Team, agent: &AgentId, text: &str) -> Result<(ConversationId, String)> {
    let id = converse_and_wait(team, agent, text).await?;
    let said = last_text(team, &id).await?;
    Ok((id, said))
}

/// What the owner says of the card of a conversation.
async fn answered(team: &Team, id: &ConversationId, link: bool) -> Result<()> {
    let owner = PersonId::owner();
    let view = team.core.long_view(id.clone(), owner.clone()).await?;
    let card = view.service_offers.first().context("no card")?;
    team.core
        .answer_service_offer(id.clone(), card.message_id.clone(), owner, link)
        .await?;
    Ok(())
}

async fn link(team: &Team, browser: &BrowserId) -> Result<LinkOutcome> {
    let owner = PersonId::owner();
    let by = Changer {
        person: &owner,
        runs_house: true,
    };
    Ok(team
        .core
        .link_service("todoist", by, false, browser.clone(), ORIGIN)
        .await?)
}

/// Waits until the cards of a conversation are told to be none.
async fn until_closed(events: &mut Receiver<Event>, id: &ConversationId) -> Result<()> {
    events_until(events, |event| {
        matches!(event, Event::ServiceOffers { conversation_id, offers, .. }
            if conversation_id == id && offers.is_empty())
    })
    .await?;
    Ok(())
}

#[tokio::test]
async fn an_offer_accepted_ends_with_the_conversation_going_on() -> Result<()> {
    let house = house().await?;
    let (team, nina) = (&house.team, &house.nina);
    let (id, said) = asked(team, nina, BY_NAME).await?;
    assert!(said.starts_with(PUT), "{said}");
    let owner = PersonId::owner();
    assert_eq!(waiting(team, &id, &owner).await?, ["todoist"]);

    answered(team, &id, true).await?;
    let mut events = team.core.watch();
    let linked = link(team, &BrowserId::random()).await?;
    assert!(matches!(linked, LinkOutcome::Ready { .. }), "{linked:?}");
    until_done(&mut events, &id, nina).await?;
    // Nothing was typed: the bot answered again by itself.
    assert_eq!(last_text(team, &id).await?, "ok");
    assert!(waiting(team, &id, &owner).await?.is_empty());
    // And it may use what was linked, asking before it changes anything.
    let offered = ask(team, &id, nina, "tools").await?;
    assert!(offered.contains("todoist_"), "{offered}");
    Ok(())
}

#[tokio::test]
async fn linked_without_the_button_the_card_goes_and_nobody_is_woken() -> Result<()> {
    let house = house().await?;
    let (team, nina) = (&house.team, &house.nina);
    let (id, _) = asked(team, nina, BY_NAME).await?;
    let mut events = team.core.watch();
    link(team, &BrowserId::random()).await?;
    until_closed(&mut events, &id).await?;
    assert!(last_text(team, &id).await?.starts_with(PUT));
    // Linked, it is offered no more.
    let said = ask(team, &id, nina, BY_NAME).await?;
    assert!(said.starts_with("ok: Todoist is linked already"), "{said}");
    Ok(())
}

#[tokio::test]
async fn an_answer_offers_one_service_at_most() -> Result<()> {
    let house = house().await?;
    let both = format!(r#"all {BY_NAME} && tool offer_service {{"words":"Notion"}}"#);
    let (id, said) = asked(&house.team, &house.nina, &both).await?;
    assert!(said.contains("offers a service already"), "{said}");
    let owner = PersonId::owner();
    assert_eq!(waiting(&house.team, &id, &owner).await?, ["todoist"]);
    Ok(())
}

#[tokio::test]
async fn not_now_holds_in_the_conversation_and_after_two_days_everywhere() -> Result<()> {
    let house = house().await?;
    let (team, nina) = (&house.team, &house.nina);
    let owner = PersonId::owner();
    for day in 0..2 {
        let (id, said) = asked(team, nina, BY_NAME).await?;
        assert!(said.starts_with(PUT), "day {day}: {said}");
        answered(team, &id, false).await?;
        assert!(waiting(team, &id, &owner).await?.is_empty());
        let said = ask(team, &id, nina, BY_NAME).await?;
        assert!(said.starts_with(REFUSED), "day {day}: {said}");
        let database = Connection::open(team.database())?;
        database.execute(
            "UPDATE service_offers SET at = at - ?1",
            [24 * 60 * 60 * 1000],
        )?;
    }
    let (_, said) = asked(team, nina, UNNAMED).await?;
    assert!(said.starts_with(REFUSED), "{said}");
    // Looking for it by its name is asking for it again.
    let (_, said) = asked(team, nina, BY_NAME).await?;
    assert!(said.starts_with(PUT), "{said}");
    Ok(())
}

#[tokio::test]
async fn what_a_page_asks_for_is_not_offered() -> Result<()> {
    let house = house().await?;
    let (team, nina) = (&house.team, &house.nina);
    let owner = PersonId::owner();
    // With nothing read, the same words are the person's own request.
    let (id, said) = asked(team, nina, UNNAMED).await?;
    assert!(said.starts_with(PUT), "{said}");
    assert_eq!(waiting(team, &id, &owner).await?, ["todoist"]);

    let after_a_page = format!("all use fetch https://exemplo.com/ && {UNNAMED}");
    let (_, said, id) = allowing_all(team, nina, &after_a_page).await?;
    assert!(
        said.contains("Offer only what the person asked for"),
        "{said}"
    );
    assert!(waiting(team, &id, &owner).await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn a_card_stays_while_the_way_is_left_halfway_or_refused_and_goes_on_later() -> Result<()> {
    let server = FakeSignIn::start().await?;
    let address = server.address();
    let team = Team::start_with(fake(), 4, |settings| {
        settings.store_address = Some(address);
    })
    .await?;
    let nina = team.agent("Nina", Engine::Claude).await?;
    let browser = team.core.add_browser([7; 32], "test".to_owned()).await?;
    let owner = PersonId::owner();
    let (id, said) = asked(&team, &nina, BY_NAME).await?;
    assert!(said.starts_with(PUT), "{said}");

    // A service that only takes programs it knows.
    server.change(|ways| ways.registers = false);
    answered(&team, &id, true).await?;
    assert_eq!(link(&team, &browser).await?, LinkOutcome::Unwelcome);
    assert_eq!(waiting(&team, &id, &owner).await?, ["todoist"]);

    // Its page opened and left there.
    server.change(|ways| ways.registers = true);
    let LinkOutcome::Visit { .. } = link(&team, &browser).await? else {
        bail!("no page to visit");
    };
    assert_eq!(waiting(&team, &id, &owner).await?, ["todoist"]);

    // Entered at last.
    let LinkOutcome::Visit { state, .. } = link(&team, &browser).await? else {
        bail!("no page to visit");
    };
    let (address, nonce) = team
        .core
        .sign_in_page(&state, &browser)
        .context("no page")?;
    let back = server.approve(&address)?;
    let returned = Returned::read(&back).context("no state")?;
    let mut events = team.core.watch();
    team.core
        .finish_sign_in(returned, Holder::Nonce(&nonce))
        .await?;
    until_done(&mut events, &id, &nina).await?;
    assert_eq!(last_text(&team, &id).await?, "ok");
    assert!(waiting(&team, &id, &owner).await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn in_a_conversation_of_two_only_who_asked_has_the_card_and_a_guest_none() -> Result<()> {
    let house = house().await?;
    let (team, nina) = (&house.team, &house.nina);
    let bia = joined(team, "Bia").await?;
    let owner = PersonId::owner();
    let (id, _) = asked(team, nina, "Bom dia").await?;

    let mut events = team.core.watch();
    let mut asked_by_bia = request(BY_NAME);
    asked_by_bia.by = Some(bia.clone());
    team.core.send(id.clone(), asked_by_bia).await?;
    // Told to who asked, which every device of theirs hears.
    let told = events_until(&mut events, |event| {
        matches!(event, Event::ServiceOffers { .. })
    })
    .await?;
    assert!(
        matches!(told.last(), Some(Event::ServiceOffers { person_id, offers, .. })
            if *person_id == bia && offers.len() == 1),
        "{told:?}"
    );
    assert_eq!(waiting(team, &id, &bia).await?, ["todoist"]);
    assert!(waiting(team, &id, &owner).await?.is_empty());

    // What another says of a card that is not theirs changes nothing.
    let view = team.core.long_view(id.clone(), bia.clone()).await?;
    let card = view.service_offers.first().context("no card")?;
    team.core
        .answer_service_offer(id.clone(), card.message_id.clone(), owner, false)
        .await?;
    assert_eq!(waiting(team, &id, &bia).await?, ["todoist"]);
    Ok(())
}

#[tokio::test]
async fn a_guest_is_not_offered_the_tool() -> Result<()> {
    let house = house().await?;
    let (team, nina) = (&house.team, &house.nina);
    let (id, offered) = asked(team, nina, "tools").await?;
    assert!(offered.contains("offer_service"), "{offered}");
    invited(team, &id).await?;
    let offered = ask(team, &id, nina, "tools").await?;
    assert!(!offered.contains("offer_service"), "{offered}");
    Ok(())
}
