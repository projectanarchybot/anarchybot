//! OpenRouter, DeepSeek and MiniMax, linked with a key or with a yes on a page, against a stand-in
//! of them.

use anarchy_core::{CoreError, Secret, ServiceProblem, ready_ai};
use axum::{
    Json, Router,
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use engine_lab::Serving;
use serde_json::{Value, json};

use super::*;

const GOOD: &str = "sk-or-good-0001";

fn with_key(headers: &HeaderMap, said: Value) -> Result<Json<Value>, StatusCode> {
    let key = headers.get(header::AUTHORIZATION);
    let good = key.is_some_and(|key| key.as_bytes() == format!("Bearer {GOOD}").as_bytes());
    good.then_some(Json(said)).ok_or(StatusCode::UNAUTHORIZED)
}

fn model(id: &str, price: &str, tools: bool) -> Value {
    let parameters = if tools {
        vec!["tools"]
    } else {
        vec!["temperature"]
    };
    json!({
        "id": id,
        "name": format!("Maker: {id}"),
        "supported_parameters": parameters,
        "pricing": {"prompt": price, "completion": price},
    })
}

/// Both services, and the exchange of the code of a yes, which is taken for the right code only.
async fn stand_in() -> Result<Serving> {
    let listed = json!({"data": [
        model("openrouter/auto", "-1", true),
        model("maker/free", "0", true),
        model("maker/dear", "0.000002", true),
        model("maker/mute", "0", false),
    ]});
    let exchange = |Json(asked): Json<Value>| async move {
        let right = asked["code"] == "yes-code" && asked["code_verifier"].is_string();
        right
            .then(|| Json(json!({"key": GOOD})))
            .ok_or(StatusCode::FORBIDDEN)
    };
    let router = Router::new()
        .route(
            "/openrouter/api/v1/models",
            get(move || std::future::ready(Json(listed.clone()))),
        )
        .route(
            "/openrouter/api/v1/key",
            get(|headers: HeaderMap| async move {
                with_key(&headers, json!({"data": {"limit_remaining": null}}))
            }),
        )
        .route(
            "/openrouter/api/v1/credits",
            get(|headers: HeaderMap| async move {
                with_key(
                    &headers,
                    json!({"data": {"total_credits": 10.0, "total_usage": 2.5}}),
                )
            }),
        )
        .route("/openrouter/api/v1/auth/keys", post(exchange))
        .route(
            "/deepseek/user/balance",
            get(|headers: HeaderMap| async move {
                let said = json!({"is_available": true, "balance_infos": [
                    {"currency": "CNY", "total_balance": "0.00"},
                    {"currency": "USD", "total_balance": "4.20"},
                ]});
                with_key(&headers, said)
            }),
        )
        .route(
            "/deepseek/models",
            get(|headers: HeaderMap| async move {
                with_key(&headers, json!({"data": [{"id": "deepseek-flash"}]}))
            }),
        )
        // The key of the stand-in is of China: the international place refuses it.
        .route(
            "/minimax/models",
            get(|| std::future::ready(StatusCode::UNAUTHORIZED)),
        )
        .route(
            "/minimax-cn/models",
            get(|headers: HeaderMap| async move {
                with_key(&headers, json!({"data": [{"id": "MiniMax-M4"}]}))
            }),
        );
    Serving::start(router).await
}

async fn linked() -> Result<(Team, Serving)> {
    let site = stand_in().await?;
    let team = Team::start_with(fake(), 4, |settings| {
        settings.ai_site = Some(site.origin.clone());
    })
    .await?;
    Ok((team, site))
}

fn secret(text: &str) -> Option<Secret> {
    Some(Secret::new(text.to_owned()))
}

async fn models_of(team: &Team, id: &str) -> Result<Vec<String>> {
    let providers = team.core.providers().await?;
    let provider = providers.into_iter().find(|one| one.id.as_str() == id);
    Ok(provider.context("not linked")?.models)
}

#[tokio::test]
async fn a_wrong_key_links_nothing() -> Result<()> {
    let (team, _site) = linked().await?;
    let service = ready_ai("openrouter").context("ours")?;
    let tried = team.core.link_ai(service, secret("sk-wrong"), None).await?;
    assert_eq!(tried, Err(ServiceProblem::Refused));
    assert!(team.core.providers().await?.is_empty());
    team.core.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_good_key_brings_the_models_their_prices_and_what_is_left() -> Result<()> {
    let (team, _site) = linked().await?;
    let service = ready_ai("openrouter").context("ours")?;
    let tried = team.core.link_ai(service, secret(GOOD), None).await?;
    assert_eq!(tried, Ok(()));
    // Of ours, only the one the service has; one that cannot call tools is not listed.
    assert_eq!(models_of(&team, "openrouter").await?, ["openrouter/auto"]);
    let listed = team.core.ai_models(service).await?;
    let listed = listed.map_err(|problem| anyhow::anyhow!("{problem:?}"))?;
    assert_eq!(listed.len(), 3);
    assert!(
        listed
            .iter()
            .any(|one| one.id == "maker/free" && one.is_free())
    );
    let balance = team.core.ai_balance(service).await?;
    assert_eq!(balance.ok().flatten().map(|one| one.amount), Some(7.5));
    let models = team.core.models();
    let offers = models.service_offers("openrouter", &["maker/dear".to_owned()]);
    assert_eq!(
        offers.first().map(|one| one.id.as_str()),
        Some("@openrouter:maker/dear")
    );
    team.core.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn choosing_models_keeps_the_key_and_takes_only_what_is_there() -> Result<()> {
    let (team, _site) = linked().await?;
    let service = ready_ai("openrouter").context("ours")?;
    team.core
        .link_ai(service, secret(GOOD), None)
        .await?
        .map_err(|problem| anyhow::anyhow!("{problem:?}"))?;
    let chosen = vec!["maker/dear".to_owned(), "maker/gone".to_owned()];
    let tried = team.core.link_ai(service, None, Some(chosen)).await?;
    assert_eq!(tried, Ok(()));
    assert_eq!(models_of(&team, "openrouter").await?, ["maker/dear"]);
    assert!(team.core.ai_balance(service).await?.is_ok());
    team.core.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn the_balance_of_deepseek_is_the_one_with_money_in_it() -> Result<()> {
    let (team, _site) = linked().await?;
    let service = ready_ai("deepseek").context("ours")?;
    let tried = team.core.link_ai(service, secret(GOOD), None).await?;
    assert_eq!(tried, Ok(()));
    assert_eq!(models_of(&team, "deepseek").await?, ["deepseek-flash"]);
    let balance = team.core.ai_balance(service).await?;
    let balance = balance.ok().flatten().context("a balance")?;
    assert_eq!((balance.amount, balance.currency.as_str()), (4.2, "USD"));
    team.core.shutdown().await;
    Ok(())
}

// Which of the two places an account is in is found out, never asked.
#[tokio::test]
async fn a_key_of_minimax_is_taken_where_it_belongs() -> Result<()> {
    let (team, site) = linked().await?;
    let service = ready_ai("minimax").context("ours")?;
    let tried = team.core.link_ai(service, secret("sk-wrong"), None).await?;
    assert_eq!(tried, Err(ServiceProblem::Refused));
    let tried = team.core.link_ai(service, secret(GOOD), None).await?;
    assert_eq!(tried, Ok(()));
    let providers = team.core.providers().await?;
    let provider = providers.first().context("not linked")?;
    assert_eq!(provider.address, format!("{}/minimax-cn", site.origin));
    assert_eq!(provider.models, ["MiniMax-M4"]);
    // China pays in another money, and no balance is said to this key.
    let listed = team.core.listed_ai("minimax").context("a list")?;
    assert_eq!(listed.first().and_then(|one| one.input), None);
    assert_eq!(team.core.ai_balance(service).await?, Ok(None));
    team.core.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_yes_on_the_page_links_the_account_once() -> Result<()> {
    let (team, site) = linked().await?;
    let id = "openrouter".parse()?;
    let page = team.core.enter_ai(&id, "http://127.0.0.1:1")?;
    let page = page.context("a page that comes back")?;
    assert!(page.starts_with(&format!("{}/openrouter/auth?callback_url=", site.origin)));
    let state = page
        .split("%2Foauth%2Fopenrouter%2F")
        .nth(1)
        .and_then(|rest| rest.split('&').next())
        .context("the word of this sign-in")?
        .to_owned();
    let done = team.core.finish_ai_entry(&state, "yes-code").await?;
    assert_eq!(done, Ok(()));
    assert!(!models_of(&team, "openrouter").await?.is_empty());
    let again = team.core.finish_ai_entry(&state, "yes-code").await;
    assert!(matches!(again, Err(CoreError::Invalid(_))));
    // An address of the network in plain text gets no code: the key is pasted there.
    assert_eq!(team.core.enter_ai(&id, "http://192.168.0.9:1")?, None);
    team.core.shutdown().await;
    Ok(())
}
