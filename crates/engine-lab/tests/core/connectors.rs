//! The tools of connectors and the web request with secrets, from end to end.

use std::time::Duration;

use anarchy_core::{CoreError, Secret};
use anarchy_store::{
    AgentId, Answer, Approval, Autonomy, ConnectorError, ConnectorId, ConversationId, Engine,
    PersonId, SecretId, StepKind, StoreError,
};
use anyhow::{Context, Result, bail};
use engine_lab::{FakeMcp, Team};
use serde_json::json;
use tokio::time::{sleep, timeout};

use super::{ENGINES, ask, converse_and_wait, fake, last_text, messages, next_request};

const KEY: &str = "chave-do-conector";
const VALUE: &str = "v4lue-muito-secreto";
/// What every agent is offered, before what is given to it.
const MEMORY: &str = "tools: search_memory read_memory propose_memory read_skill propose_skill things_find things_put things_done things_remove things_undo tables_find tables_put tables_remove come_back wait_for page_make page_change plan_show answer_card file_make program_help offer_service";
/// And with the two tools of the connector.
const WITH_CRM: &str = "tools: search_memory read_memory propose_memory read_skill propose_skill things_find things_put things_done things_remove things_undo tables_find tables_put tables_remove come_back wait_for page_make page_change plan_show answer_card file_make program_help offer_service crm_say crm_fail";

pub(super) async fn connect(
    team: &Team,
    mcp: &FakeMcp,
    way: &str,
    name: &str,
) -> Result<ConnectorId> {
    let id = ConnectorId::random();
    let key = Some(Secret::new(KEY.to_owned()));
    team.core
        .put_connector(id.clone(), name, &mcp.address(way), key, true)
        .await?;
    Ok(id)
}

pub(super) async fn agent_using(
    team: &Team,
    engine: Engine,
    autonomy: Autonomy,
    connector: &ConnectorId,
) -> Result<AgentId> {
    let connector = connector.clone();
    team.agent_with("Nina", engine, |profile| {
        profile.autonomy = autonomy;
        profile.tools.connectors = vec![connector];
    })
    .await
}

/// A team with the app "Crm" and a bot that may act with it. The app answers while it is kept.
pub(super) async fn acting_with_crm() -> Result<(FakeMcp, Team, ConnectorId, AgentId)> {
    let mcp = FakeMcp::start().await?;
    let team = Team::start(fake(), 4).await?;
    let connector = connect(&team, &mcp, "json", "Crm").await?;
    let nina = agent_using(&team, Engine::Claude, Autonomy::Act, &connector).await?;
    Ok((mcp, team, connector, nina))
}

/// Says `text` to the agent and allows whatever is asked. Returns what was asked and the answer.
pub(super) async fn allowing_all(
    team: &Team,
    agent: &AgentId,
    text: &str,
) -> Result<(Vec<Approval>, String, ConversationId)> {
    let mut events = team.core.watch();
    let id = team.converse(&[agent], text).await?;
    let mut asked = Vec::new();
    while let Some(request) = next_request(&mut events).await? {
        team.core.answer(request.id.clone(), Answer::Once).await?;
        asked.push(request);
    }
    let said = last_text(team, &id).await?;
    Ok((asked, said, id))
}

#[tokio::test]
async fn an_agent_is_offered_the_tools_of_its_connectors_and_each_use_is_judged() -> Result<()> {
    let mcp = FakeMcp::start().await?;
    for engine in ENGINES {
        for (way, autonomy, asks, said) in [
            ("json", Autonomy::Ask, 1, "ok: said oi"),
            ("sse", Autonomy::Act, 0, "ok: said oi"),
            ("json", Autonomy::Read, 0, "error: "),
        ] {
            let team = Team::start(fake(), 4).await?;
            let connector = connect(&team, &mcp, way, "Crm").await?;
            let nina = agent_using(&team, engine, autonomy, &connector).await?;
            let what = format!("{engine:?} {way} {autonomy:?}");

            let (_, listed, _) = allowing_all(&team, &nina, "tools").await?;
            // One that only reads changes nothing, so it has no plan to show and no row to keep.
            let offered = match autonomy {
                Autonomy::Read => WITH_CRM
                    .replace(" tables_put tables_remove", "")
                    .replace(" plan_show", ""),
                _ => WITH_CRM.to_owned(),
            };
            assert_eq!(listed, offered, "{what}");

            let text = r#"tool crm_say {"text":"oi"}"#;
            let (asked, answered, id) = allowing_all(&team, &nina, text).await?;

            assert_eq!(asked.len(), asks, "{what}");
            assert!(answered.starts_with(said), "{what}: {answered}");
            let message = messages(&team, &id).await?.pop().context("no answer")?;
            let step = message.steps.first().context("no step")?;
            assert_eq!(
                (step.kind, step.target.as_str()),
                (StepKind::Tool, "Crm · say"),
                "{what}"
            );
        }
    }
    let seen = mcp.seen();
    let bearer = format!("Bearer {KEY}");
    assert!(
        seen.iter()
            .all(|(_, authorization)| *authorization == bearer)
    );
    Ok(())
}

#[tokio::test]
async fn a_connector_that_cannot_be_used_is_told() -> Result<()> {
    let mcp = FakeMcp::start().await?;
    let team = Team::start(fake(), 4).await?;
    for (address, refused) in [
        (mcp.address("moved"), "offline"),
        ("http://127.0.0.1:1/mcp".to_owned(), "offline"),
        ("ftp://example.com".to_owned(), "invalid"),
        ("https://u:p@example.com".to_owned(), "invalid"),
    ] {
        let id = ConnectorId::random();
        let put = team
            .core
            .put_connector(id, "Crm", &address, None, true)
            .await;
        let why = match put {
            Err(CoreError::Offline) => "offline",
            Err(CoreError::Invalid(_)) => "invalid",
            other => bail!("{address}: {other:?}"),
        };
        assert_eq!(why, refused, "{address}");
    }
    assert!(team.core.connectors().await?.is_empty());

    // A refused key is kept and shown.
    connect(&team, &mcp, "locked", "Trancado").await?;
    let kept = team.core.connectors().await?;
    assert_eq!(
        kept.first().map(|one| (one.error, one.tools)),
        Some((Some(ConnectorError::Refused), None))
    );
    let taken = team
        .core
        .put_connector(
            ConnectorId::random(),
            "trancado",
            "https://x.com",
            None,
            false,
        )
        .await;
    assert!(matches!(taken, Err(CoreError::Store(StoreError::Taken))));
    Ok(())
}

#[tokio::test]
async fn a_key_never_goes_to_another_address_and_removing_takes_it_from_the_agents() -> Result<()> {
    let mcp = FakeMcp::start().await?;
    let team = Team::start(fake(), 4).await?;
    let id = connect(&team, &mcp, "json", "Crm").await?;
    let nina = agent_using(&team, Engine::Codex, Autonomy::Act, &id).await?;
    let (_, _, conversation) = allowing_all(&team, &nina, "tools").await?;

    team.core
        .put_connector(id.clone(), "Crm", &mcp.address("sse"), None, true)
        .await?;
    let before = mcp.seen();
    assert!(
        before
            .iter()
            .any(|(way, key)| way == "sse" && key.is_empty())
    );
    assert!(
        before
            .iter()
            .all(|(way, key)| way != "sse" || key.is_empty())
    );

    team.core.remove_connector(id).await?;

    let profile = team.core.agents().await?.remove(0).profile;
    assert!(profile.tools.connectors.is_empty());
    // The thread began with the tool, so another one takes its place and is told the whole
    // story, which the fake tool repeats.
    for told in ["<message", "tools: "] {
        let said = ask(&team, &conversation, &nina, "tools").await?;
        assert!(said.starts_with(told), "{said}");
    }
    Ok(())
}

#[tokio::test]
async fn a_connector_that_fails_for_a_moment_keeps_its_tools_for_a_while() -> Result<()> {
    const KEPT: Duration = Duration::from_secs(3);
    let mcp = FakeMcp::start().await?;
    let team = Team::start_with(fake(), 4, |settings| {
        settings.connector_stale_after = Duration::ZERO;
        settings.connector_kept_for = KEPT;
    })
    .await?;
    let id = connect(&team, &mcp, "json", "Crm").await?;
    let nina = agent_using(&team, Engine::Codex, Autonomy::Act, &id).await?;
    let (_, listed, conversation) = allowing_all(&team, &nina, "tools").await?;
    assert_eq!(listed, WITH_CRM);

    mcp.set_down(true);
    // This turn finds the list old and asks again behind its back.
    ask(&team, &conversation, &nina, "tools").await?;
    timeout(KEPT, async {
        while team.core.connectors().await?[0].error.is_none() {
            sleep(Duration::from_millis(10)).await;
        }
        anyhow::Ok(())
    })
    .await??;

    // The same thread, which would otherwise have been told the whole story.
    let said = ask(&team, &conversation, &nina, "tools").await?;
    assert_eq!(said, WITH_CRM);
    let said = ask(&team, &conversation, &nina, "tool crm_say {}").await?;
    assert_eq!(said, "error: Crm: the connector did not answer.");

    sleep(KEPT).await;
    let said = ask(&team, &conversation, &nina, "tools").await?;
    assert!(said.starts_with("<message"), "{said}");
    assert_eq!(ask(&team, &conversation, &nina, "tools").await?, MEMORY);
    Ok(())
}

#[tokio::test]
async fn a_key_is_refused_for_a_public_address_without_encryption() -> Result<()> {
    let team = Team::start(fake(), 4).await?;
    let key = Some(Secret::new(KEY.to_owned()));

    let put = team
        .core
        .put_connector(
            ConnectorId::random(),
            "Crm",
            "http://example.com/mcp",
            key,
            false,
        )
        .await;

    assert!(matches!(put, Err(CoreError::Invalid(_))), "{put:?}");
    assert!(team.core.connectors().await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn an_answer_too_big_is_an_error_of_the_tool() -> Result<()> {
    let mcp = FakeMcp::start().await?;
    let team = Team::start(fake(), 4).await?;
    let id = connect(&team, &mcp, "big", "Big").await?;
    let nina = agent_using(&team, Engine::Claude, Autonomy::Act, &id).await?;

    let (_, said, _) = allowing_all(&team, &nina, "tool big_say {}").await?;

    assert!(said.starts_with("error: Big: "), "{said}");
    Ok(())
}

#[tokio::test]
async fn a_secret_is_used_without_being_seen_and_always_asks() -> Result<()> {
    let mcp = FakeMcp::start().await?;
    let request = json!({
        "method": "POST",
        "url": mcp.address("echo"),
        "headers": {"authorization": "Bearer {{secret:Meu token}}"},
        "body": "{{secret:Meu token}}",
    });
    let text = format!("tool web_request_with_secret {request}");
    for engine in ENGINES {
        for autonomy in [Autonomy::Act, Autonomy::Read] {
            let team = Team::start(fake(), 4).await?;
            let nina = team
                .agent_with("Nina", engine, |profile| profile.autonomy = autonomy)
                .await?;
            let value = Some(Secret::new(VALUE.to_owned()));
            team.core
                .put_secret(SecretId::random(), "Meu token", value, vec![nina.clone()])
                .await?;
            let what = format!("{engine:?} {autonomy:?}");

            let (asked, said, id) = allowing_all(&team, &nina, &text).await?;

            assert!(!said.contains(VALUE), "{what}: {said}");
            let message = messages(&team, &id).await?.pop().context("no answer")?;
            assert!(!format!("{message:?} {asked:?}").contains(VALUE), "{what}");
            if autonomy == Autonomy::Read {
                assert!(asked.is_empty() && said.starts_with("error: "), "{what}");
                continue;
            }
            assert!(said.starts_with("ok: HTTP 200"), "{what}: {said}");
            let shown = asked.first().and_then(|one| one.command.as_deref());
            assert!(
                shown.is_some_and(|shown| shown.contains("{{secret:Meu token}}")),
                "{what}: {shown:?}"
            );
        }
    }
    let bearer = format!("Bearer {VALUE}");
    assert!(
        mcp.seen()
            .iter()
            .any(|(_, authorization)| *authorization == bearer)
    );
    Ok(())
}

#[tokio::test]
async fn an_agent_with_nothing_is_offered_only_the_memory() -> Result<()> {
    for engine in ENGINES {
        let team = Team::start(fake(), 4).await?;
        let nina = team.agent("Nina", engine).await?;

        let id = converse_and_wait(&team, &nina, "tools").await?;

        assert_eq!(last_text(&team, &id).await?, MEMORY, "{engine:?}");
    }
    Ok(())
}

#[tokio::test]
async fn each_use_is_counted_and_the_month_stops_at_the_limit() -> Result<()> {
    let (_mcp, team, connector, nina) = acting_with_crm().await?;
    team.core.limit_connector(connector, Some(1)).await?;

    let text = r#"tool crm_say {"text":"oi"}"#;
    let (_, first, _) = allowing_all(&team, &nina, text).await?;
    let (_, second, _) = allowing_all(&team, &nina, text).await?;

    assert!(first.starts_with("ok:"), "{first}");
    assert!(second.contains("as many times this month"), "{second}");
    let uses = team.core.connector_uses(PersonId::owner()).await?;
    let used = uses.first().context("no use")?;
    assert_eq!((used.calls, used.limit), (1, Some(1)));
    Ok(())
}
