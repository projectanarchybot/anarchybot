//! Several accounts, usage limits and services of models, with the fake tools. Every account the
//! tools are pointed at is a folder inside that of the test.

use std::{fs, time::Duration};

use anarchy_core::{ProviderProblem, Secret, ServiceProblem};
use anarchy_store::{AccountId, Choices, ProviderId, SwitchWhy, Switched};
use anyhow::Context;
use axum::{
    Json, Router,
    http::{HeaderMap, StatusCode, header::AUTHORIZATION},
    response::{IntoResponse, Redirect},
    routing::{get, post},
};
use serde_json::json;
use tokio::{net::TcpListener, time::sleep};

use super::*;

const KEY: &str = "sk-test-account-7788";

pub(super) async fn add_account(team: &Team, engine: Engine, name: &str) -> Result<AccountId> {
    let id = AccountId::random();
    let key = Some(Secret::new(KEY.to_owned()));
    team.core.put_account(id.clone(), engine, name, key).await?;
    Ok(id)
}

/// Where the test keeps everything that is not the project.
pub(super) fn root(team: &Team) -> Result<PathBuf> {
    let folder = team.folder();
    Ok(folder.parent().context("no folder above")?.to_owned())
}

fn marks(team: &Team) -> Result<String> {
    Ok(fs::read_to_string(team.folder().join("marks"))?)
}

fn failed(state: &ActivityState) -> bool {
    matches!(state, ActivityState::Failed(_))
}

fn paused(state: &ActivityState) -> bool {
    matches!(state, ActivityState::Paused { .. })
}

async fn choose(team: &Team, auto_switch: bool, auto_wait: bool) -> Result<()> {
    let choices = Choices {
        auto_switch,
        auto_wait,
    };
    Ok(team.core.set_choices(choices).await?)
}

/// Starts a conversation that does something and then reaches a limit, which comes back in
/// `seconds`, and waits until the agent is told to be in a state.
async fn limited(
    team: &Team,
    agent: &AgentId,
    seconds: u32,
    wanted: impl Fn(&ActivityState) -> bool,
) -> Result<(ConversationId, ActivityState, Receiver<Event>)> {
    let mut events = team.core.watch();
    let text = format!("quota {seconds} echo x >> marks");
    let id = team.converse(&[agent], &text).await?;
    let state = until_state(&mut events, &id, agent, wanted).await?;
    Ok((id, state, events))
}

#[tokio::test]
async fn each_account_has_its_folder_and_its_own_session() -> Result<()> {
    for engine in ENGINES {
        let (team, nina) = team_of_one(engine, 4).await?;
        let id = converse_and_wait(&team, &nina, "echo primeiro").await?;
        let work = add_account(&team, engine, "Work").await?;
        team.core.use_account(work.clone()).await?;

        // Another account has no session of this conversation: it catches up from our history.
        let caught_up = ask(&team, &id, &nina, "echo segundo").await?;
        assert!(caught_up.contains("echo primeiro"), "{caught_up}");
        let switched = messages(&team, &id)
            .await?
            .pop()
            .and_then(|one| one.switched);
        let expected = Switched {
            account: "Work".to_owned(),
            why: SwitchWhy::Changed,
        };
        assert_eq!(switched, Some(expected), "{engine:?}");

        let home = converse_and_wait(&team, &nina, "home").await?;
        let folder = root(&team)?.join("accounts").join(work.to_string());
        assert_eq!(last_text(&team, &home).await?, folder.to_string_lossy());

        team.core.remove_account(work).await?;
        assert!(!folder.exists());
        let accounts = team.core.account_statuses(true).await?;
        assert!(accounts.iter().all(|one| one.account.chosen));
        let first = AccountId::first(engine);
        assert!(team.core.remove_account(first).await.is_err());
    }
    Ok(())
}

#[tokio::test]
async fn an_account_is_signed_in_by_the_person_in_its_folder() -> Result<()> {
    let team = Team::start(fake(), 4).await?;
    let id = AccountId::random();
    team.core
        .put_account(id.clone(), Engine::Claude, "Work", None)
        .await?;
    let folder = root(&team)?.join("accounts").join(id.to_string());

    let find = async || -> Result<_> {
        let accounts = team.core.account_statuses(true).await?;
        accounts
            .into_iter()
            .find(|one| one.account.id == id)
            .context("the account is gone")
    };
    let before = find().await?;
    assert!(!before.signed_in);
    let expected = if cfg!(windows) {
        format!("$env:CLAUDE_CONFIG_DIR='{}'; ", folder.display())
    } else {
        format!("CLAUDE_CONFIG_DIR={}", folder.display())
    };
    let command = before.command.context("no command")?;
    assert!(command.contains(&expected), "{command}");
    assert!(command.ends_with(" auth login"), "{command}");

    // As the command shown does.
    fs::write(folder.join("signed-in"), "")?;
    assert!(find().await?.signed_in);
    Ok(())
}

#[tokio::test]
async fn a_key_goes_only_to_the_process_that_uses_it() -> Result<()> {
    for engine in ENGINES {
        let (team, nina) = team_of_one(engine, 4).await?;
        let work = add_account(&team, engine, "Work").await?;
        team.core.use_account(work).await?;

        let id = converse_and_wait(&team, &nina, "key").await?;
        assert_eq!(last_text(&team, &id).await?, "7788", "{engine:?}");
        let id = converse_and_wait(&team, &nina, "args").await?;
        assert!(!last_text(&team, &id).await?.contains(KEY), "{engine:?}");

        let mut folders = vec![root(&team)?];
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder)? {
                let path = entry?.path();
                if path.is_dir() {
                    folders.push(path);
                } else if let Ok(content) = fs::read(&path) {
                    let found = content.windows(KEY.len()).any(|one| one == KEY.as_bytes());
                    assert!(!found, "the key is in {}", path.display());
                }
            }
        }
    }
    Ok(())
}

#[tokio::test]
async fn a_turn_waits_for_the_limit_when_asked_and_does_nothing_twice() -> Result<()> {
    for engine in ENGINES {
        let (team, nina) = team_of_one(engine, 4).await?;
        let (id, state, mut events) = limited(&team, &nina, 2, failed).await?;
        let ActivityState::Failed(failure) = state else {
            bail!("{state:?}");
        };
        assert_eq!(failure.kind, FailureKind::QuotaExceeded);
        assert!(failure.resets_at.is_some(), "{engine:?}");

        team.core.wait_reset(id.clone(), nina.clone()).await?;
        until_state(&mut events, &id, &nina, paused).await?;
        until_done(&mut events, &id, &nina).await?;

        let answer = last_text(&team, &id).await?;
        assert!(answer.starts_with("resumed: "), "{engine:?}: {answer}");
        if engine == Engine::Claude {
            assert!(answer.contains("--resume "), "{answer}");
        }
        assert_eq!(marks(&team)?, "x\n", "{engine:?}");
    }
    Ok(())
}

#[tokio::test]
async fn a_wait_survives_a_restart() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    choose(&team, false, true).await?;
    let (id, ..) = limited(&team, &nina, 4, paused).await?;

    let team = team.restart().await?;

    let mut events = team.core.watch();
    let opened = open(&team, &id).await?;
    assert!(opened.activities.iter().any(|one| paused(&one.state)));
    until_done(&mut events, &id, &nina).await?;
    assert_eq!(marks(&team)?, "x\n");
    Ok(())
}

#[tokio::test]
async fn a_wait_can_be_cancelled() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    choose(&team, false, true).await?;
    let (id, _, mut events) = limited(&team, &nina, 2, paused).await?;

    team.core.stop(id.clone(), nina.clone()).await?;
    until_stopped(&mut events, &id, &nina).await?;
    sleep(Duration::from_secs(3)).await;

    assert_eq!(messages(&team, &id).await?.len(), 2);
    assert_eq!(marks(&team)?, "x\n");
    Ok(())
}

#[tokio::test]
async fn another_account_goes_on_only_when_the_person_chose_so() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let other = add_account(&team, Engine::Claude, "Other").await?;
    limited(&team, &nina, 60, failed).await?;
    let chosen = async || -> Result<AccountId> {
        let accounts = team.core.account_statuses(false).await?;
        accounts
            .into_iter()
            .map(|one| one.account)
            .find(|one| one.chosen && one.engine == Engine::Claude)
            .map(|one| one.id)
            .context("none in use")
    };
    assert_eq!(chosen().await?, AccountId::first(Engine::Claude));

    choose(&team, true, false).await?;
    fs::remove_file(team.folder().join("marks"))?;
    let done = |state: &ActivityState| matches!(state, ActivityState::Done { .. });
    let (id, ..) = limited(&team, &nina, 60, done).await?;

    assert_eq!(chosen().await?, other);
    let last = messages(&team, &id).await?.pop().context("no answer")?;
    assert!(last.text.starts_with("resumed: --session-id "), "{last:?}");
    let expected = Switched {
        account: "Other".to_owned(),
        why: SwitchWhy::Limit,
    };
    assert_eq!(last.switched, Some(expected));
    assert_eq!(marks(&team)?, "x\n");
    Ok(())
}

#[tokio::test]
async fn a_model_of_a_service_runs_through_codex_and_its_cost_is_not_known() -> Result<()> {
    let team = Team::start(fake(), 4).await?;
    let service = ProviderId::random();
    let address = "http://127.0.0.1:9/v1";
    let key = Some(Secret::new("sk-test-service-5566".to_owned()));
    let models = vec!["local-1".to_owned()];
    team.core
        .put_provider(service.clone(), "Local", address, key, models)
        .await?;
    let model = format!("@{service}:local-1");
    let nina = team
        .agent_with("Nina", Engine::Codex, |profile| profile.model = model)
        .await?;

    let id = converse_and_wait(&team, &nina, "service").await?;
    let told = last_text(&team, &id).await?;
    assert_eq!(told, format!("anarchy {address} local-1"));
    let id = converse_and_wait(&team, &nina, "key").await?;
    assert_eq!(last_text(&team, &id).await?, "5566");
    let id = converse_and_wait(&team, &nina, "home").await?;
    let folder = root(&team)?.join("accounts").join(service.to_string());
    assert_eq!(last_text(&team, &id).await?, folder.to_string_lossy());

    let spending = team.core.spending().await?;
    assert!(spending.agents.iter().all(|one| !one.estimated));
    assert!(spending.used_usd.abs() < f64::EPSILON);

    team.core.remove_provider(service).await?;
    let mut events = team.core.watch();
    let id = team.converse(&[&nina], "echo oi").await?;
    let state = until_state(&mut events, &id, &nina, failed).await?;
    let ActivityState::Failed(failure) = state else {
        bail!("{state:?}");
    };
    assert!(failure.message.contains("removed"), "{}", failure.message);
    Ok(())
}

#[tokio::test]
async fn a_service_of_the_older_protocol_reaches_codex_by_the_translator() -> Result<()> {
    let team = Team::start(fake(), 4).await?;
    let service = ProviderId::random();
    let address = format!("{}/old", fake_service().await?);
    let key = Some(Secret::new("sk-good".to_owned()));
    let models = vec!["local-1".to_owned()];
    team.core
        .put_provider(service.clone(), "Old", &address, key, models)
        .await?;
    let model = format!("@{service}:local-1");
    let nina = team
        .agent_with("Nina", Engine::Codex, |profile| profile.model = model)
        .await?;

    let id = converse_and_wait(&team, &nina, "service").await?;

    let told = last_text(&team, &id).await?;
    assert!(
        told.starts_with("anarchy http://127.0.0.1:")
            && told.ends_with(&format!("/{service} local-1")),
        "{told}"
    );
    Ok(())
}

/// A service that lists its models to who has the key: `good` speaks the Responses API, `old` only
/// Chat Completions, `neither` neither of them, and `moved` sends elsewhere.
async fn fake_service() -> Result<String> {
    let models = get(async |headers: HeaderMap| {
        let given = headers.get(AUTHORIZATION).and_then(|key| key.to_str().ok());
        if given == Some("Bearer sk-good") {
            Json(json!({"data": [{"id": "local-1"}]})).into_response()
        } else {
            StatusCode::UNAUTHORIZED.into_response()
        }
    });
    let app = Router::new()
        .route("/good/models", models.clone())
        .route("/good/responses", post(async || StatusCode::BAD_REQUEST))
        .route("/old/models", models.clone())
        .route(
            "/old/chat/completions",
            post(async || StatusCode::BAD_REQUEST),
        )
        .route("/neither/models", models)
        .route(
            "/moved/models",
            get(async || Redirect::temporary("http://example.com/v1/models")),
        );
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = format!("http://{}", listener.local_addr()?);
    tokio::spawn(async move { axum::serve(listener, app).await });
    Ok(address)
}

#[tokio::test]
async fn testing_a_service_says_what_is_wrong_with_it() -> Result<()> {
    let team = Team::start(fake(), 4).await?;
    let base = fake_service().await?;
    let test = async |address: String, key: &str| {
        let key = Some(Secret::new(key.to_owned()));
        team.core.test_provider(None, &address, key).await
    };
    let service = |problem| Err(ProviderProblem::Service(problem));

    for path in ["good", "old"] {
        let said = test(format!("{base}/{path}"), "sk-good").await?;
        assert_eq!(said, Ok(vec!["local-1".to_owned()]), "{path}");
    }
    for (path, key, problem) in [
        ("good", "sk-bad", ServiceProblem::Refused),
        ("neither", "sk-good", ServiceProblem::NoResponses),
        ("moved", "sk-good", ServiceProblem::Redirects),
    ] {
        let said = test(format!("{base}/{path}"), key).await?;
        assert_eq!(said, service(problem), "{path}");
    }
    let nobody = test("http://127.0.0.1:1/v1".to_owned(), "sk-good").await?;
    assert_eq!(nobody, service(ServiceProblem::Unreachable));

    for address in [
        "http://169.254.169.254/latest",
        "https://169.254.169.254/latest",
        "http://example.com/v1",
        "file:///etc/passwd",
    ] {
        let said = test(address.to_owned(), "sk-good").await?;
        assert_eq!(said, Err(ProviderProblem::Address), "{address}");
        let models = vec!["local-1".to_owned()];
        let kept = team
            .core
            .put_provider(ProviderId::random(), "Bad", address, None, models)
            .await;
        assert!(matches!(kept, Err(CoreError::Invalid(_))), "{address}");
    }
    Ok(())
}
