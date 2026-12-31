//! A service read by its key, from end to end: what a bot may read of it, and nothing else.

use anarchy_core::{ByKey, CoreError, KeyedProblem, KeyedRead, Secret};
use anarchy_store::{
    AgentId, Autonomy, ConnectorError, ConnectorId, Engine, LearnedState, PersonId, Routine,
    RoutineId, When,
};
use anyhow::{Context, Result, ensure};
use engine_lab::{FakeKeyed, Team};
use serde_json::{Value, json};

use super::{
    ask,
    connectors::agent_using,
    converse_and_wait, fake,
    guests::invited,
    items::tool,
    last_text,
    routines::{kept, plan, save},
    waits::until_routine,
};

const KEY: &str = "chave-do-servico";

fn read(name: &str, path: &str) -> KeyedRead {
    KeyedRead {
        name: name.to_owned(),
        path: path.to_owned(),
        brings: "Money.".to_owned(),
    }
}

fn by_key(header: Option<&str>) -> ByKey {
    let reads = [
        ("balance", "/balance"),
        ("domain", "/domain/{id}"),
        ("away", "/away"),
        ("locked", "/locked"),
        ("busy", "/busy"),
        ("page", "/page"),
    ];
    ByKey {
        header: header.map(str::to_owned),
        reads: reads.map(|(name, path)| read(name, path)).to_vec(),
    }
}

async fn add(team: &Team, id: &ConnectorId, address: &str, by_key: ByKey) -> Result<(), CoreError> {
    let key = Some(Secret::new(KEY.to_owned()));
    team.core
        .put_keyed_connector(id.clone(), "Loja", address, key, true, by_key)
        .await
}

/// A team whose "Loja" is the imitated service, read by a bot of this level.
async fn with_shop(autonomy: Autonomy) -> Result<(FakeKeyed, Team, ConnectorId, AgentId)> {
    let service = FakeKeyed::start().await?;
    service.set_balance(10);
    let origin = service.serving.origin.clone();
    let team = Team::start_with(fake(), 4, |settings| settings.keyed_origin = Some(origin)).await?;
    let id = ConnectorId::random();
    add(&team, &id, &service.serving.origin, by_key(None)).await?;
    let nina = agent_using(&team, Engine::Claude, autonomy, &id).await?;
    Ok((service, team, id, nina))
}

/// What the bot answers after using one of the tools of the service. Nobody is asked anything:
/// the answer would not end.
async fn used(team: &Team, nina: &AgentId, name: &str, input: &Value) -> Result<String> {
    let id = converse_and_wait(team, nina, &tool(name, input)).await?;
    last_text(team, &id).await
}

#[tokio::test]
async fn every_level_reads_without_asking_and_never_sees_the_key() -> Result<()> {
    for autonomy in [Autonomy::Read, Autonomy::Careful, Autonomy::Ask] {
        let (service, team, _, nina) = with_shop(autonomy).await?;
        let listed = used_tools(&team, &nina).await?;
        assert!(
            listed.contains("loja_balance loja_domain loja_away"),
            "{listed}"
        );
        // Adding it asked once, to know that the service answers.
        let before = service.seen().len();

        let said = used(&team, &nina, "loja_balance", &json!({"method": "POST"})).await?;

        assert!(said.starts_with("ok: <outside-data-"), "{said}");
        assert!(said.contains(r#""balance":10"#), "{said}");
        assert!(said.contains("Bearer [secret]"), "{said}");
        assert!(!said.contains(KEY), "{said}");
        let seen = service.seen();
        assert_eq!(seen.len(), before + 1);
        for one in seen {
            assert_eq!(
                (one.method, one.key),
                ("GET".to_owned(), format!("Bearer {KEY}"))
            );
        }
    }
    Ok(())
}

async fn used_tools(team: &Team, nina: &AgentId) -> Result<String> {
    let id = converse_and_wait(team, nina, "tools").await?;
    last_text(team, &id).await
}

#[tokio::test]
async fn the_key_never_leaves_for_another_host_or_path() -> Result<()> {
    let (service, team, id, nina) = with_shop(Autonomy::Ask).await?;
    let other = FakeKeyed::start().await?;
    service.send_away_to(&format!("{}/balance", other.serving.origin));

    let said = used(&team, &nina, "loja_away", &json!({})).await?;
    assert!(said.contains("sends to another place"), "{said}");

    let before = service.seen();
    for value in ["..", "a/b", "//example.com", "a@example.com", "%2e%2e"] {
        let said = used(&team, &nina, "loja_domain", &json!({"id": value})).await?;
        assert!(said.contains("Nothing was read"), "{value}: {said}");
    }
    assert_eq!(service.seen(), before);
    assert!(other.seen().is_empty());

    let said = used(&team, &nina, "loja_domain", &json!({"id": "loja.example"})).await?;
    assert!(said.contains("/domain/loja.example"), "{said}");

    // Another address does not take the key that was typed for this one.
    let moved = team
        .core
        .put_connector(id, "Loja", &other.serving.origin, None, true)
        .await;
    assert!(matches!(moved, Err(CoreError::Invalid(_))), "{moved:?}");
    assert!(other.seen().is_empty());
    Ok(())
}

#[tokio::test]
async fn an_inside_address_is_refused_also_by_a_name_that_points_there() -> Result<()> {
    let team = Team::start(fake(), 4).await?;
    for address in [
        "http://127.0.0.1:1",
        "https://127.0.0.1:1",
        "https://10.0.0.1",
        "https://[::1]:1",
        "https://localhost:1",
        "https://printer.local",
        "http://example.com",
        "https://example.com/a?b=c",
    ] {
        let added = add(&team, &ConnectorId::random(), address, by_key(None)).await;
        assert!(
            matches!(added, Err(CoreError::Invalid(_))),
            "{address}: {added:?}"
        );
    }
    let added = add(
        &team,
        &ConnectorId::random(),
        "https://localhost.:1",
        by_key(None),
    )
    .await;
    assert!(matches!(added, Err(CoreError::Offline)), "{added:?}");
    assert!(team.core.connectors().await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn what_goes_wrong_is_told_once_in_plain_words() -> Result<()> {
    let (service, team, id, nina) = with_shop(Autonomy::Ask).await?;
    for (name, told) in [
        ("loja_locked", "it refused the key"),
        ("loja_busy", "too many requests"),
        ("loja_page", "in another form"),
    ] {
        let before = service.seen().len();

        let said = used(&team, &nina, name, &json!({})).await?;

        assert!(said.starts_with("error: Loja: Nothing was read:"), "{said}");
        assert!(said.contains(told), "{said}");
        assert_eq!(service.seen().len(), before + 1, "{name}");
    }
    let error = team
        .core
        .connectors()
        .await?
        .first()
        .and_then(|one| one.error);
    assert_eq!(error, Some(ConnectorError::Refused));

    // A switch turned off and on again keeps what kind of service it is, and its key.
    for on in [false, true] {
        team.core
            .put_connector(id.clone(), "Loja", &service.serving.origin, None, on)
            .await?;
    }
    let said = used(&team, &nina, "loja_balance", &json!({})).await?;
    assert!(said.contains("Bearer [secret]"), "{said}");
    Ok(())
}

#[tokio::test]
async fn a_test_says_what_each_read_gave_and_keeps_nothing() -> Result<()> {
    let (service, team, id, _) = with_shop(Autonomy::Ask).await?;
    let only = |names: &[(&str, &str)]| ByKey {
        header: Some("access_token".to_owned()),
        reads: names.iter().map(|(name, path)| read(name, path)).collect(),
    };
    let tried = team
        .core
        .test_connector(
            Some(id),
            &service.serving.origin,
            None,
            only(&[
                ("balance", "/balance"),
                ("page", "/page"),
                ("domain", "/domain/{id}"),
                ("locked", "/locked"),
                ("busy", "/busy"),
            ]),
        )
        .await?;

    // The one with a gap is left alone, and a key refused ends the test.
    let tried: Vec<_> = tried
        .iter()
        .map(|(name, problem)| (name.as_str(), *problem))
        .collect();
    assert_eq!(
        tried,
        [
            ("balance", None),
            ("page", Some(KeyedProblem::Shape)),
            ("locked", Some(KeyedProblem::Refused)),
        ]
    );
    assert!(service.seen().iter().any(|one| one.key == KEY));
    assert_eq!(team.core.connectors().await?.len(), 1);
    Ok(())
}

#[tokio::test]
async fn what_a_key_may_not_see_does_not_end_the_test() -> Result<()> {
    let (service, team, id, _) = with_shop(Autonomy::Ask).await?;
    let by_key = ByKey {
        header: None,
        reads: vec![read("closed", "/forbidden"), read("balance", "/balance")],
    };

    let tried = team
        .core
        .test_connector(Some(id), &service.serving.origin, None, by_key)
        .await?;

    let problems: Vec<_> = tried.iter().map(|(_, problem)| *problem).collect();
    assert_eq!(problems, [Some(KeyedProblem::Forbidden), None]);
    Ok(())
}

#[tokio::test]
async fn where_a_guest_reads_nothing_of_it_is_reached() -> Result<()> {
    let (service, team, _, nina) = with_shop(Autonomy::Act).await?;
    let group = converse_and_wait(&team, &nina, "Bom dia").await?;
    invited(&team, &group).await?;
    let before = service.seen().len();

    let offered = ask(&team, &group, &nina, "tools").await?;
    let said = ask(&team, &group, &nina, &tool("loja_balance", &json!({}))).await?;

    assert_eq!(offered.trim(), "tools:");
    assert!(said.starts_with("error:"), "{said}");
    assert_eq!(service.seen().len(), before);
    Ok(())
}

/// A run that reads, proposes to be left as steps and has nothing to tell.
fn task() -> String {
    let steps = json!({
        "reads": [{"name": "conta", "tool": "loja_balance", "arguments": {}}],
        "fields": [{"name": "saldo", "from": "conta", "path": "balance"}],
        "changed": {"tell": "Agora {saldo}."},
        "same": "nothing",
    });
    format!(
        "all {} && {} && {}",
        tool("loja_balance", &json!({})),
        tool("routine_recipe", &steps),
        tool("nothing_new", &json!({}))
    )
}

async fn run_until(
    team: &Team,
    id: &RoutineId,
    wanted: impl Fn(&Routine) -> bool,
) -> Result<Routine> {
    let mut events = team.core.watch();
    until_routine(team, &mut events, |routine| !routine.is_busy()).await?;
    team.core.run_routine(id.clone(), PersonId::owner()).await?;
    until_routine(team, &mut events, wanted).await
}

#[tokio::test]
async fn a_routine_reads_it_without_asking_and_then_without_its_bot() -> Result<()> {
    let (service, team, _, nina) = with_shop(Autonomy::Ask).await?;
    let mut plan = plan(&nina, &task(), When::Call);
    plan.rules.only_news = true;
    save(&team, &plan).await?;

    run_until(&team, &plan.id, |routine| routine.learned.is_some()).await?;
    for equal in 1..=3 {
        run_until(&team, &plan.id, |routine| {
            let checks = routine.learned.as_ref().map(|one| one.checks.len());
            checks == Some(equal)
        })
        .await?;
    }
    let learned = kept(&team).await?.learned.context("no recipe")?;
    ensure!(learned.state == LearnedState::Active, "{learned:?}");

    service.set_balance(20);
    let routine = run_until(&team, &plan.id, |routine| {
        routine.learned.as_ref().is_some_and(|one| one.free == 1)
    })
    .await?;

    let conversation = routine.conversation_id.context("no conversation")?;
    assert_eq!(last_text(&team, &conversation).await?, "Agora 20.");

    // A bot that was removed reads nothing, by its routine or otherwise.
    let before = service.seen().len();
    team.core.remove_agent(nina, PersonId::owner()).await?;
    assert!(
        team.core
            .run_routine(plan.id, PersonId::owner())
            .await
            .is_err()
    );
    assert_eq!(service.seen().len(), before);
    Ok(())
}
