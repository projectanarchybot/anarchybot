//! How many characters of memory a session is told of, which every turn carries.

use std::path::Path;

use anarchy_core::Event;
use anarchy_store::{AgentId, Autonomy, ConversationId, Engine};
use anyhow::{Context, Result};
use engine_lab::{Team, events_until};

const MEMORIES: usize = 200;

pub(crate) async fn run(fake: &Path) -> Result<()> {
    let team = Team::start(fake, 4).await?;
    let nina = team
        .agent_with("Nina", Engine::Claude, |profile| {
            profile.autonomy = Autonomy::Act;
        })
        .await?;
    let without = told(&team, &nina).await?;
    let id = converse(&team, &nina, "echo oi").await?;
    for number in 0..MEMORIES {
        let input = serde_json::json!({
            "text": format!("A Marina prefere o relatorio numero {number} pela manha"),
        });
        ask(&team, &id, &format!("tool propose_memory {input}")).await?;
    }
    let with = told(&team, &nina).await?;
    println!(
        "brief: characters for {MEMORIES} memories{:>17}",
        with.saturating_sub(without)
    );
    Ok(())
}

/// Characters of what a new conversation is told it is.
async fn told(team: &Team, agent: &AgentId) -> Result<usize> {
    let id = converse(team, agent, "told").await?;
    let answer = team.core.open(id, 10).await?.latest.messages.pop();
    Ok(answer.context("no answer")?.text.chars().count())
}

async fn converse(team: &Team, agent: &AgentId, text: &str) -> Result<ConversationId> {
    let mut events = team.core.watch();
    let id = team.converse(&[agent], text).await?;
    closed(&mut events, &id).await?;
    Ok(id)
}

async fn ask(team: &Team, id: &ConversationId, text: &str) -> Result<()> {
    let mut events = team.core.watch();
    team.send(id, text).await?;
    closed(&mut events, id).await
}

async fn closed(
    events: &mut tokio::sync::broadcast::Receiver<Event>,
    id: &ConversationId,
) -> Result<()> {
    events_until(
        events,
        |event| matches!(event, Event::Closed { conversation_id, .. } if conversation_id == id),
    )
    .await?;
    Ok(())
}
