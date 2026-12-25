//! What every turn carries: the memory a session is told of, and the tools of linked services.

use std::path::Path;

use anarchy_core::{Changer, Event, LinkOutcome};
use anarchy_store::{
    AgentId, Autonomy, BrowserId, ConnectorId, ConversationId, Engine, PersonId, ServiceLevel,
};
use anyhow::{Context, Result, bail, ensure};
use engine_lab::{FakeMcp, Team, events_until};

const MEMORIES: usize = 200;
/// As many services of the store, by key and name, as one bot is measured with.
const SERVICES: [(&str, &str); 5] = [
    ("notion", "Notion"),
    ("todoist", "Todoist"),
    ("linear", "Linear"),
    ("canva", "Canva"),
    ("stripe", "Stripe"),
];

pub(crate) async fn run(fake: &Path) -> Result<()> {
    let team = Team::start(fake, 4).await?;
    let nina = acting(&team).await?;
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
    services(fake).await
}

/// The first request of a bot with five services of the store, which weighs no more than one of a
/// bot with as many apps added by hand, the way they were before the store.
async fn services(fake: &Path) -> Result<()> {
    let mcp = FakeMcp::start().await?;
    let none = {
        let team = Team::start(fake, 4).await?;
        let nina = acting(&team).await?;
        first_request(&team, &nina).await?
    };
    let by_hand = added_by_hand(fake, &mcp.address("marked")).await?;
    let linked = linked_in_the_store(fake, mcp.address("marked")).await?;
    println!("brief: characters of a first request, no app{none:>11}");
    println!("brief: with 5 apps added by hand{by_hand:>24}");
    println!("brief: with 5 services of the store{linked:>21}");
    ensure!(linked <= by_hand, "the store made a turn heavier");
    Ok(())
}

async fn added_by_hand(fake: &Path, address: &str) -> Result<usize> {
    let team = Team::start(fake, 4).await?;
    let mut apps = Vec::new();
    for (_, name) in SERVICES {
        let id = ConnectorId::random();
        team.core
            .put_connector(id.clone(), name, address, None, true)
            .await?;
        apps.push(id);
    }
    let nina = team
        .agent_with("Nina", Engine::Claude, |profile| {
            profile.autonomy = Autonomy::Act;
            profile.tools.connectors = apps;
        })
        .await?;
    first_request(&team, &nina).await
}

async fn linked_in_the_store(fake: &Path, address: String) -> Result<usize> {
    let team = Team::start_with(fake, 4, |settings| {
        settings.store_address = Some(address);
    })
    .await?;
    let nina = acting(&team).await?;
    let owner = PersonId::owner();
    let by = Changer {
        person: &owner,
        runs_house: true,
    };
    for (key, _) in SERVICES {
        let linked = team
            .core
            .link_service(key, by, false, BrowserId::random(), "http://127.0.0.1:4317")
            .await?;
        let LinkOutcome::Ready { id } = linked else {
            bail!("{key} was not linked at once");
        };
        let levels = vec![(nina.clone(), Some(ServiceLevel::Does))];
        team.core.set_service_levels(id, by, levels).await?;
    }
    first_request(&team, &nina).await
}

/// Characters of the instructions, tools, memory and day of a new conversation.
async fn first_request(team: &Team, agent: &AgentId) -> Result<usize> {
    Ok(answer(team, agent, "sizes")
        .await?
        .split_whitespace()
        .map(str::parse::<usize>)
        .sum::<Result<usize, _>>()?)
}

async fn acting(team: &Team) -> Result<AgentId> {
    team.agent_with("Nina", Engine::Claude, |profile| {
        profile.autonomy = Autonomy::Act;
    })
    .await
}

/// Characters of what a new conversation is told it is.
async fn told(team: &Team, agent: &AgentId) -> Result<usize> {
    Ok(answer(team, agent, "told").await?.chars().count())
}

/// What the agent answers to `text` in a new conversation.
async fn answer(team: &Team, agent: &AgentId, text: &str) -> Result<String> {
    let id = converse(team, agent, text).await?;
    let answer = team.core.open(id, 10).await?.latest.messages.pop();
    Ok(answer.context("no answer")?.text)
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
