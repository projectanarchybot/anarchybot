//! The models each tool says it has, and how hard a bot is asked to think with them.

use anarchy_store::AccountId;
use serde_json::{Value, json};

use super::{
    limits::{account_folder, signed_in},
    *,
};

/// A model as Claude Code tells it, which takes `levels`.
fn claude_model(id: &str, name: &str, levels: &[&str]) -> Value {
    json!({"value": id, "displayName": name, "supportsEffort": !levels.is_empty(),
        "supportedEffortLevels": levels})
}

/// What an account of Claude tells: its models, the own level of each, and which may run helpers.
fn claude_says() -> Value {
    let all = ["low", "medium", "high", "xhigh", "max"];
    let mut older = claude_model("claude-opus-4-6", "Opus 4.6", &["low", "medium", "high"]);
    older["overflow"] = json!(true);
    json!({
        "models": [
            {"value": "default", "displayName": "Default"},
            claude_model("opus", "Opus 5.6", &all),
            claude_model("sonnet", "Sonnet 5.6", &["low", "medium", "high"]),
            claude_model("haiku", "Haiku 5.5", &[]),
            claude_model("next", "Next 1", &["low", "turbo"]),
            older,
        ],
        "applied": {
            "opus": {"effort": "medium", "ultracodeAvailable": true},
            "sonnet": {"effort": "medium", "ultracodeAvailable": true},
            "next": {"effort": "low"},
            "claude-opus-4-6": {"effort": "high"},
        },
    })
}

/// Another account, with less of everything.
fn claude_says_less() -> Value {
    json!({
        "models": [claude_model("opus", "Opus 5.6", &["low", "high"])],
        "applied": {"opus": {"effort": "high"}},
    })
}

/// An account that tells these models, in use and asked.
pub(super) async fn using(
    team: &Team,
    engine: Engine,
    name: &str,
    says: &Value,
) -> Result<AccountId> {
    let id = signed_in(team, engine, name, "{}").await?;
    let folder = account_folder(team, &id)?;
    fs::write(folder.join("models.json"), says.to_string())?;
    team.core.use_account(id.clone()).await?;
    team.core.learn_models().await;
    Ok(id)
}

async fn put(
    team: &Team,
    agent: &AgentId,
    engine: Engine,
    model: &str,
    effort: Option<&str>,
) -> Result<()> {
    let effort = effort.map(str::to_owned);
    Ok(team
        .core
        .set_model(agent.clone(), engine, model.to_owned(), effort, None)
        .await?)
}

async fn effort_of(team: &Team, agent: &AgentId) -> Result<Option<String>> {
    let agents = team.core.agents().await?;
    let found = agents.into_iter().find(|one| one.id == *agent);
    Ok(found.context("no bot")?.profile.effort)
}

/// What the tool says when a new conversation asks it this.
async fn heard(team: &Team, agent: &AgentId, what: &str) -> Result<String> {
    let id = converse_and_wait(team, agent, what).await?;
    last_text(team, &id).await
}

fn ids(offers: &[anarchy_core::ModelOffer], older: bool) -> Vec<&str> {
    let of = offers.iter().filter(|one| one.older == older);
    of.map(|one| one.id.as_str()).collect()
}

#[tokio::test]
async fn each_account_tells_its_own_models() -> Result<()> {
    let team = Team::start(fake(), 4).await?;
    assert_eq!(team.core.models().claude, ["opus", "sonnet", "haiku"]);

    using(&team, Engine::Claude, "One", &claude_says()).await?;

    let told = team.core.models();
    assert_eq!(told.claude, ["opus", "sonnet", "haiku", "next"]);
    assert_eq!(ids(&told.offers.claude, true), ["claude-opus-4-6"]);
    let levels = |model: &str| {
        let found = told.offers.claude.iter().find(|one| one.id == model);
        found.map(|one| one.efforts.join(" "))
    };
    // Helpers are only offered where the account may and the model takes the level they need.
    assert_eq!(
        levels("opus").as_deref(),
        Some("low medium high xhigh max ultracode")
    );
    assert_eq!(levels("sonnet").as_deref(), Some("low medium high"));
    assert_eq!(levels("haiku").as_deref(), Some(""));
    let said = told.level_of(Engine::Claude, "opus", None);
    assert_eq!(said.as_deref(), Some("medium"));
    assert_eq!(told.level_of(Engine::Claude, "haiku", Some("max")), None);

    using(&team, Engine::Claude, "Two", &claude_says_less()).await?;

    assert_eq!(team.core.models().claude, ["opus"]);
    Ok(())
}

#[tokio::test]
async fn a_level_is_kept_and_goes_under_with_a_model_that_lacks_it() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    using(&team, Engine::Claude, "One", &claude_says()).await?;

    put(&team, &nina, Engine::Claude, "opus", Some("max")).await?;
    assert_eq!(effort_of(&team, &nina).await?.as_deref(), Some("max"));
    assert_eq!(heard(&team, &nina, "effort").await?, "effort: max");

    let team = team.restart().await?;
    // Before the tool says anything, the level goes as it was kept.
    assert_eq!(effort_of(&team, &nina).await?.as_deref(), Some("max"));
    assert_eq!(heard(&team, &nina, "effort").await?, "effort: max");
    team.core.learn_models().await;

    put(&team, &nina, Engine::Claude, "sonnet", Some("max")).await?;
    assert_eq!(effort_of(&team, &nina).await?.as_deref(), Some("high"));
    assert_eq!(heard(&team, &nina, "effort").await?, "effort: high");

    // A level this program does not know goes by its own name, and above all when it goes.
    put(&team, &nina, Engine::Claude, "next", Some("turbo")).await?;
    assert_eq!(heard(&team, &nina, "effort").await?, "effort: turbo");
    put(&team, &nina, Engine::Claude, "opus", Some("turbo")).await?;
    assert_eq!(effort_of(&team, &nina).await?.as_deref(), Some("max"));

    put(&team, &nina, Engine::Claude, "haiku", Some("max")).await?;
    assert_eq!(effort_of(&team, &nina).await?, None);
    assert_eq!(heard(&team, &nina, "effort").await?, "effort: ");
    Ok(())
}

#[tokio::test]
async fn a_level_the_account_no_longer_has_is_asked_as_the_one_under_it() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    using(&team, Engine::Claude, "One", &claude_says()).await?;
    put(&team, &nina, Engine::Claude, "opus", Some("max")).await?;

    using(&team, Engine::Claude, "Two", &claude_says_less()).await?;

    assert_eq!(heard(&team, &nina, "effort").await?, "effort: high");
    // What the person chose stays, for the day the level is back.
    assert_eq!(effort_of(&team, &nina).await?.as_deref(), Some("max"));
    Ok(())
}

#[tokio::test]
async fn helpers_come_only_to_a_bot_that_may_act() -> Result<()> {
    let team = Team::start(fake(), 4).await?;
    using(&team, Engine::Claude, "One", &claude_says()).await?;
    let nina = team.agent("Nina", Engine::Claude).await?;
    let ivo = team
        .agent_with("Ivo", Engine::Claude, |profile| {
            profile.autonomy = Autonomy::Read;
        })
        .await?;

    for agent in [&nina, &ivo] {
        put(&team, agent, Engine::Claude, "opus", Some("ultracode")).await?;
    }
    let acts = heard(&team, &nina, "args").await?;
    let reads = heard(&team, &ivo, "args").await?;

    assert!(acts.contains("--effort ultracode"), "{acts}");
    assert!(acts.contains("Workflow"), "{acts}");
    assert!(!reads.contains("Workflow"), "{reads}");
    Ok(())
}

#[tokio::test]
async fn codex_tells_its_models_and_takes_their_levels() -> Result<()> {
    let team = Team::start(fake(), 4).await?;
    let model = |id: &str, name: &str| {
        json!({"model": id, "displayName": name, "defaultReasoningEffort": "low",
            "supportedReasoningEfforts": [{"reasoningEffort": "low"},
                {"reasoningEffort": "ultra"}]})
    };
    let says = json!({"data": [model("gpt-9-sol", "GPT-9-Sol"), model("gpt-8-sol", "GPT-8-Sol")],
        "nextCursor": null});
    using(&team, Engine::Codex, "One", &says).await?;
    let nina = team.agent("Nina", Engine::Codex).await?;

    let told = team.core.models();
    assert_eq!(told.codex, ["gpt-9-sol"]);
    assert_eq!(ids(&told.offers.codex, true), ["gpt-8-sol"]);
    let shown = told.offers.codex.first().map(|one| one.name.as_str());
    assert_eq!(shown, Some("GPT-9 Sol"));

    put(&team, &nina, Engine::Codex, "gpt-9-sol", Some("ultra")).await?;
    assert_eq!(heard(&team, &nina, "effort").await?, "effort: ultra");
    Ok(())
}
