//! The services of the store: whose account a turn uses, what each bot may do with it, money, and
//! the whole way of entering one.

use std::time::Duration;

use anarchy_core::{Changer, Holder, LinkOutcome, Returned, StoreList, StoreListing};
use anarchy_store::{
    AgentId, Autonomy, BrowserId, ConnectorError, ConnectorId, Engine, PersonId, ServiceLevel, When,
};
use anyhow::{Context, Result, bail, ensure};
use engine_lab::{FakeMcp, FakeSignIn, Team};
use tokio::time::sleep;

use super::{
    asked_of_person, begun_by,
    connectors::allowing_all,
    converse_and_wait, fake, joined, last_text,
    routines::{plan, save},
    until_done,
};

const ORIGIN: &str = "http://127.0.0.1:4317";

pub(super) struct Shop {
    /// The services of the store answer while it is kept.
    _mcp: FakeMcp,
    pub(super) team: Team,
    pub(super) nina: AgentId,
}

pub(super) async fn shop() -> Result<Shop> {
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
    Ok(Shop {
        _mcp: mcp,
        team,
        nina,
    })
}

pub(super) fn changer(person: &PersonId) -> Changer<'_> {
    Changer {
        person,
        runs_house: *person == PersonId::owner(),
    }
}

async fn link(team: &Team, person: &PersonId, house: bool) -> Result<LinkOutcome> {
    let browser = BrowserId::random();
    let by = changer(person);
    Ok(team
        .core
        .link_service("notion", by, house, browser, ORIGIN)
        .await?)
}

/// Links Notion, which answers at once, and says what Nina may do with it.
async fn linked(
    shop: &Shop,
    person: &PersonId,
    house: bool,
    level: ServiceLevel,
) -> Result<ConnectorId> {
    let LinkOutcome::Ready { id } = link(&shop.team, person, house).await? else {
        bail!("not ready");
    };
    let levels = vec![(shop.nina.clone(), Some(level))];
    shop.team
        .core
        .set_service_levels(id.clone(), changer(person), levels)
        .await?;
    Ok(id)
}

/// The tools Nina is offered when `person` asks.
async fn offered_to(shop: &Shop, person: &PersonId) -> Result<String> {
    let (mut events, id) = begun_by(&shop.team, &shop.nina, person, "tools").await?;
    until_done(&mut events, &id, &shop.nina).await?;
    last_text(&shop.team, &id).await
}

#[tokio::test]
async fn each_person_has_their_own_account_and_a_third_has_none() -> Result<()> {
    let shop = shop().await?;
    let owner = PersonId::owner();
    let bia = joined(&shop.team, "Bia").await?;
    let theo = joined(&shop.team, "Théo").await?;
    let of_owner = linked(&shop, &owner, false, ServiceLevel::Does).await?;
    let of_bia = linked(&shop, &bia, false, ServiceLevel::Reads).await?;
    assert_ne!(of_owner, of_bia);

    let told = offered_to(&shop, &owner).await?;
    assert!(told.contains("notion_write_note"), "{told}");
    // Kept to reading, one is not even told of what changes.
    let told = offered_to(&shop, &bia).await?;
    assert!(told.contains("notion_list_notes"), "{told}");
    assert!(!told.contains("notion_write_note"), "{told}");
    let told = offered_to(&shop, &theo).await?;
    assert!(!told.contains("notion_"), "{told}");

    // Nobody changes, nor unlinks, what is another's.
    let levels = vec![(shop.nina.clone(), Some(ServiceLevel::Does))];
    let changed = shop
        .team
        .core
        .set_service_levels(of_owner.clone(), changer(&bia), levels)
        .await;
    assert!(changed.is_err());
    let core = &shop.team.core;
    assert!(!core.app_tools(&of_owner, &owner).await?.is_empty());
    assert!(core.app_tools(&of_owner, &bia).await.is_err());
    let unlinked = shop.team.core.unlink_service(of_owner, changer(&bia)).await;
    assert!(unlinked.is_err());
    assert!(link(&shop.team, &bia, true).await.is_err());
    Ok(())
}

#[tokio::test]
async fn the_account_of_the_house_is_everybody_s_until_they_have_their_own() -> Result<()> {
    let shop = shop().await?;
    let bia = joined(&shop.team, "Bia").await?;
    linked(&shop, &PersonId::owner(), true, ServiceLevel::Does).await?;
    let told = offered_to(&shop, &bia).await?;
    assert!(told.contains("notion_write_note"), "{told}");

    linked(&shop, &bia, false, ServiceLevel::Reads).await?;
    let told = offered_to(&shop, &bia).await?;
    assert!(!told.contains("notion_write_note"), "{told}");
    Ok(())
}

#[tokio::test]
async fn reading_goes_by_itself_and_paying_is_asked_at_every_level() -> Result<()> {
    let shop = shop().await?;
    let owner = PersonId::owner();
    let id = linked(&shop, &owner, false, ServiceLevel::Asks).await?;
    for (level, tool, asks) in [
        (ServiceLevel::Asks, "list_notes", 0),
        (ServiceLevel::Asks, "write_note", 1),
        (ServiceLevel::Does, "write_note", 0),
        (ServiceLevel::Does, "pay_bill", 1),
    ] {
        let levels = vec![(shop.nina.clone(), Some(level))];
        shop.team
            .core
            .set_service_levels(id.clone(), changer(&owner), levels)
            .await?;
        let text = format!(r#"tool notion_{tool} {{"text":"oi"}}"#);
        let (asked, said, _) = allowing_all(&shop.team, &shop.nina, &text).await?;
        assert_eq!(asked.len(), asks, "{level:?} {tool}");
        assert!(said.starts_with("ok: said oi"), "{tool}: {said}");
    }

    // A routine asks all the same.
    let plan = plan(
        &shop.nina,
        r#"tool notion_pay_bill {"text":"1"}"#,
        When::Call,
    );
    save(&shop.team, &plan).await?;
    let mut events = shop.team.core.watch();
    shop.team.core.run_routine(plan.id, owner).await?;
    let request = asked_of_person(&mut events).await?;
    let asked = format!("{request:?}");
    assert!(asked.contains("pay_bill"), "{asked}");
    Ok(())
}

#[tokio::test]
async fn a_picture_of_a_site_is_kept_only_when_it_is_one_small_and_of_the_web() -> Result<()> {
    let mcp = FakeMcp::start().await?;
    let origin = mcp.origin().to_owned();
    let png = b"\x89PNG\r\n\x1a\nimagem".to_vec();
    for (picture, tested, kept) in [
        (png.clone(), true, true),
        (b"<svg xmlns=\"x\"/>".to_vec(), true, false),
        ([png.clone(), vec![0; 100 * 1024]].concat(), true, false),
        // The address is of this machine, which is never looked at for a picture.
        (png.clone(), false, false),
    ] {
        mcp.set_icon(picture);
        let origin = tested.then(|| origin.clone());
        let team = Team::start_with(fake(), 4, |settings| settings.keyed_origin = origin).await?;
        let id = ConnectorId::random();
        team.core
            .put_connector(id, "Crm", &mcp.address("json"), None, true)
            .await?;
        // It is looked for after the answer.
        let mut has = false;
        for _ in 0..40 {
            has = team.core.connectors().await?.iter().any(|one| one.icon);
            if has {
                break;
            }
            sleep(Duration::from_millis(50)).await;
        }
        ensure!(has == kept, "tested {tested}: kept {has}");
    }
    let looked = mcp
        .seen()
        .iter()
        .filter(|(path, _)| path == "favicon.ico")
        .count();
    assert_eq!(looked, 3);
    Ok(())
}

/// The way to the page of the service and back, allowed by the person.
async fn enter(team: &Team, server: &FakeSignIn, browser: &BrowserId) -> Result<ConnectorId> {
    let by = PersonId::owner();
    let linked = team
        .core
        .link_service("notion", changer(&by), false, browser.clone(), ORIGIN)
        .await?;
    let LinkOutcome::Visit { id, state, .. } = linked else {
        bail!("{linked:?}");
    };
    allow(team, server, browser, &state).await?;
    Ok(id)
}

/// The page of a service opened and allowed, and the way back.
pub(super) async fn allow(
    team: &Team,
    server: &FakeSignIn,
    browser: &BrowserId,
    state: &str,
) -> Result<()> {
    let (address, nonce) = team.core.sign_in_page(state, browser).context("no page")?;
    let back = server.approve(&address)?;
    let returned = Returned::read(&back).context("no state")?;
    team.core
        .finish_sign_in(returned, Holder::Nonce(&nonce))
        .await?;
    Ok(())
}

/// A store whose services are entered by their page, with a bot and the browser of the owner.
pub(super) async fn by_page() -> Result<(FakeSignIn, Team, AgentId, BrowserId)> {
    let server = FakeSignIn::start().await?;
    let address = server.address();
    let team = Team::start_with(fake(), 4, |settings| {
        settings.store_address = Some(address);
    })
    .await?;
    let nina = team.agent("Nina", Engine::Claude).await?;
    let browser = team.core.add_browser([7; 32], "test".to_owned()).await?;
    Ok((server, team, nina, browser))
}

#[tokio::test]
async fn a_service_is_given_up_entered_ended_entered_again_and_unlinked() -> Result<()> {
    let (server, team, nina, browser) = by_page().await?;
    let owner = PersonId::owner();

    // Given up: the page was never allowed, and nothing is left once unlinked.
    let linked = team
        .core
        .link_service("notion", changer(&owner), false, browser.clone(), ORIGIN)
        .await?;
    let LinkOutcome::Visit { id, state, .. } = linked else {
        bail!("{linked:?}");
    };
    let (_, nonce) = team
        .core
        .sign_in_page(&state, &browser)
        .context("no page")?;
    let back = format!("{ORIGIN}/oauth/return?error=access_denied&state={state}");
    let refused = Returned::read(&back).context("no state")?;
    let finished = team
        .core
        .finish_sign_in(refused, Holder::Nonce(&nonce))
        .await;
    assert!(finished.is_err());
    let kept = team.core.connectors().await?;
    let kept = kept.first().context("no connector")?;
    assert_eq!(kept.error, Some(ConnectorError::SignIn));
    assert_eq!(kept.service.as_deref(), Some("notion"));
    team.core.unlink_service(id, changer(&owner)).await?;
    assert!(team.core.connectors().await?.is_empty());

    let id = enter(&team, &server, &browser).await?;
    let levels = vec![(nina.clone(), Some(ServiceLevel::Does))];
    team.core
        .set_service_levels(id.clone(), changer(&owner), levels)
        .await?;

    // Ended: the next use finds out, and linking again is entering the same account.
    server.change(|ways| ways.refuses_renewal = true);
    server.end_access();
    let text = r#"tool notion_say {"text":"oi"}"#;
    converse_and_wait(&team, &nina, text).await?;
    let kept = team.core.connectors().await?;
    assert_eq!(
        kept.first().and_then(|one| one.error),
        Some(ConnectorError::SignInAgain)
    );
    server.change(|ways| ways.refuses_renewal = false);
    assert_eq!(enter(&team, &server, &browser).await?, id);

    team.core.unlink_service(id, changer(&owner)).await?;
    assert!(team.core.connectors().await?.is_empty());
    assert!(server.deeds(|deeds| !deeds.revoked.is_empty()));

    // One that only takes programs it knows leaves nothing behind.
    server.change(|ways| ways.registers = false);
    let linked = team
        .core
        .link_service("notion", changer(&owner), false, browser, ORIGIN)
        .await?;
    assert_eq!(linked, LinkOutcome::Unwelcome);
    assert!(team.core.connectors().await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn an_address_the_list_moved_is_only_taken_when_the_person_enters_again() -> Result<()> {
    let (shop, owner) = (shop().await?, PersonId::owner());
    let id = linked(&shop, &owner, false, ServiceLevel::Asks).await?;
    let kept = |connectors: Vec<anarchy_store::Connector>| {
        let found = connectors.into_iter().find(|one| one.id == id);
        found.context("gone")
    };
    let before = kept(shop.team.core.connectors().await?)?;
    assert_eq!(shop.team.core.store_listing(&before), None);

    let list = serde_json::json!({
        "list": "store", "format": 1, "version": env!("CARGO_PKG_VERSION"), "serial": 1,
        "services": [{"key": "notion", "name": "Notion", "subject": "tasks",
            "address": "https://moved.invalid/mcp", "enters": "browser",
            "site": "https://notion.com"}],
    });
    let list = StoreList::read(list.to_string().as_bytes()).context("refused")?;
    shop.team.core.take_store_list(&list);

    // The account stays where it was until the person asks.
    let still = kept(shop.team.core.connectors().await?)?;
    assert_eq!(still.address, before.address);
    assert_eq!(
        shop.team.core.store_listing(&still),
        Some(StoreListing::Moved)
    );
    // Entering again asks the new one, which nothing answers here: the account is not lost to it.
    assert!(link(&shop.team, &owner, false).await.is_err());
    let after = kept(shop.team.core.connectors().await?)?;
    assert_eq!(after.address, before.address);
    Ok(())
}
