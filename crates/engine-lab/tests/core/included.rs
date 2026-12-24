//! The AI account a server is started with, with the fake tools and an address of this machine
//! that says what is left of it.

use anarchy_core::{Included, LimitState, Secret, Settings};
use anarchy_store::{AccountId, Choices, SwitchWhy, Switched};
use axum::{
    Json, Router,
    http::{HeaderMap, StatusCode, header::AUTHORIZATION},
    routing::get,
};
use serde_json::{Value, json};
use tokio::net::TcpListener;

use super::{accounts::add_account, *};

const TOKEN: &str = "token-of-this-server-4321";

/// An address that says, to who has the token, that the window of five hours is used up to
/// `used` and renews in `seconds`.
async fn gateway(used: u32, seconds: u64) -> Result<String> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = format!("http://{}", listener.local_addr()?);
    let told = move |headers: HeaderMap| async move {
        let asked_by = headers.get(AUTHORIZATION).and_then(|one| one.to_str().ok());
        if asked_by != Some(&format!("Bearer {TOKEN}")) {
            return Err(StatusCode::UNAUTHORIZED);
        }
        let now = std::time::UNIX_EPOCH.elapsed().unwrap_or_default();
        let resets_at = now.as_secs() + seconds;
        Ok::<Json<Value>, _>(Json(json!({
            "windows": [{"minutes": 300, "usedPercent": used, "resetsAt": resets_at}]
        })))
    };
    let router = Router::new().route("/limits", get(told));
    tokio::spawn(async move { axum::serve(listener, router).await });
    Ok(address)
}

/// What a server started with the included account has in its settings.
fn started_with(address: &str) -> Result<impl FnOnce(&mut Settings)> {
    let folder = tempfile::tempdir()?;
    let file = folder.path().join("token");
    fs::write(&file, TOKEN)?;
    let included = Included::read(address, &file)?;
    Ok(move |settings: &mut Settings| settings.included = Some(included))
}

/// The account in use of an engine.
async fn in_use(team: &Team, engine: Engine) -> Result<AccountId> {
    let accounts = team.core.account_statuses(false).await?;
    let chosen = accounts
        .into_iter()
        .find(|one| one.account.engine == engine && one.account.chosen);
    Ok(chosen.context("no account is in use")?.account.id)
}

#[tokio::test]
async fn a_server_without_one_of_their_own_answers_with_it() -> Result<()> {
    let address = gateway(10, 60).await?;
    let team = Team::start_with(fake(), 4, started_with(&address)?).await?;
    for (engine, service) in [
        (Engine::Claude, address.clone()),
        (Engine::Codex, format!("anarchy {address}/v1 fake")),
    ] {
        let included = AccountId::included(engine);
        assert_eq!(in_use(&team, engine).await?, included);
        let nina = team.agent(engine.name(), engine).await?;

        let id = converse_and_wait(&team, &nina, "key").await?;

        assert_eq!(last_text(&team, &id).await?, "4321", "{engine:?}");
        assert_eq!(ask(&team, &id, &nina, "service").await?, service);
        let home = ask(&team, &id, &nina, "home").await?;
        assert!(home.ends_with(included.as_str()), "{home}");

        let other = Some(Secret::new("sk-other".to_owned()));
        let put = team
            .core
            .put_account(included.clone(), engine, "Mine", other);
        assert!(put.await.is_err());
        assert!(team.core.remove_account(included).await.is_err());
    }
    let statuses = team.core.account_statuses(false).await?;
    let included = statuses.iter().filter(|one| one.account.id.is_included());
    for status in included {
        assert!(status.signed_in && status.command.is_none() && status.account.key.is_none());
    }
    Ok(())
}

#[tokio::test]
async fn the_accounts_of_the_person_come_first_and_it_goes_without_the_setting() -> Result<()> {
    let address = gateway(10, 60).await?;
    let team = Team::start_with(fake(), 4, started_with(&address)?).await?;
    let engine = Engine::Claude;
    let key = Some(Secret::new("sk-own-9999".to_owned()));

    team.core.set_api_key(engine, key).await?;
    assert_eq!(in_use(&team, engine).await?, AccountId::first(engine));
    team.core.set_api_key(engine, None).await?;
    assert_eq!(in_use(&team, engine).await?, AccountId::included(engine));

    let team = team
        .restart_with(|settings| settings.included = None)
        .await?;

    let statuses = team.core.account_statuses(false).await?;
    assert!(statuses.iter().all(|one| !one.account.id.is_included()));
    assert_eq!(in_use(&team, engine).await?, AccountId::first(engine));
    Ok(())
}

#[tokio::test]
async fn at_its_limit_the_address_says_when_it_comes_back() -> Result<()> {
    for engine in ENGINES {
        let address = gateway(100, 3600).await?;
        let team = Team::start_with(fake(), 4, started_with(&address)?).await?;
        let nina = team.agent("Nina", engine).await?;
        let work = add_account(&team, engine, "Work").await?;
        team.core.use_account(AccountId::included(engine)).await?;
        let choices = Choices {
            auto_switch: true,
            auto_wait: true,
        };
        team.core.set_choices(choices).await?;

        // With no time told by the tool, the address is asked, and another account goes on.
        let id = converse_and_wait(&team, &nina, "quota 0 echo x >> marks").await?;

        assert_eq!(in_use(&team, engine).await?, work, "{engine:?}");
        let switched = messages(&team, &id)
            .await?
            .pop()
            .and_then(|one| one.switched);
        let expected = Switched {
            account: "Work".to_owned(),
            why: SwitchWhy::Limit,
        };
        assert_eq!(switched, Some(expected), "{engine:?}");
        let limits = team.core.account_limits().await?;
        let included = limits
            .iter()
            .find(|one| one.included && one.engine == Some(engine));
        let included = included.context("the included account is not told")?;
        assert!(matches!(
            included.state,
            LimitState::Limited { until: Some(_) }
        ));
        assert_eq!(included.windows[0].used_percent, Some(100.0));
    }
    Ok(())
}
