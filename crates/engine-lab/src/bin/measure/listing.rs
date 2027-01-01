//! Proof only: what a tab takes until its list of conversations shows, and what it costs to keep.

use std::{fs, time::Instant};

use anarchy_server::Server;
use anarchy_store::{
    AgentId, Conversation as Stored, ConversationId, MessageId, NewMessage, ProjectId, Store,
};
use anyhow::{Context, Result};
use engine_lab::{Browser, wire_profile};
use serde_json::{Value, json};

use super::config;

const IDLE: usize = 200;

fn resident() -> Result<u64> {
    let status = fs::read_to_string("/proc/self/status")?;
    let line = status.lines().find(|line| line.starts_with("VmRSS:"));
    let kb = line.and_then(|line| line.split_whitespace().nth(1));
    Ok(kb.context("no size")?.parse()?)
}

async fn arrived(server: &Server, parts: bool) -> Result<(Browser, Value)> {
    let mut browser = Browser::starting(server, parts).await?;
    let workspace = browser.next("workspace").await?;
    Ok((browser, workspace))
}

pub(crate) async fn run(kept: usize, parts: bool) -> Result<()> {
    let folder = tempfile::tempdir()?;
    let server = Server::start(config(folder.path())?).await?;
    let mut browser = Browser::open(&server).await?;
    let workspace = browser.next("workspace").await?;
    let project: ProjectId =
        serde_json::from_value(workspace["workspace"]["project"]["id"].clone())?;
    let create = json!({
        "type": "createAgent", "request": 1, "agentId": "nina",
        "profile": wire_profile("Nina", "claude"),
    });
    browser.say(&create).await?;
    browser.next("reply").await?;
    drop(browser);
    server.shutdown().await;

    let store = Store::open(&folder.path().join("data/anarchy.db"))?;
    let nina: AgentId = serde_json::from_value(json!("nina"))?;
    for at in 0..kept {
        let conversation = Stored {
            id: ConversationId::random(),
            project_id: project.clone(),
            title: format!("Conta de luz e mercado da semana {at}"),
            agent_ids: vec![nina.clone()],
        };
        let message = NewMessage {
            id: MessageId::random(),
            at: 1_900_000_000_000 + i64::try_from(at)?,
            text: "Lembra de pagar a conta de luz na sexta e de comprar leite, pão e café.".into(),
            answered: None,
            by: None,
            quotes: Vec::new(),
            uses: Vec::new(),
        };
        store
            .create_conversation(conversation, message, Vec::new())
            .await?;
    }
    store.close();

    let server = Server::start(config(folder.path())?).await?;
    // The first one reads the database; what the others take is what is measured.
    let mut times = Vec::new();
    let mut open = Vec::new();
    let mut bytes = 0;
    for _ in 0..6 {
        let started = Instant::now();
        let (browser, first) = arrived(&server, parts).await?;
        times.push(started.elapsed().as_secs_f64() * 1000.0);
        bytes = first.to_string().len();
        open.push((browser, first));
    }
    times.sort_by(f64::total_cmp);
    let took = times[times.len() / 2];

    let (mut browser, first) = open.pop().context("no tab")?;
    let mut rest = first["workspace"]["rest"].as_u64().unwrap_or(0);
    let (mut later, mut told, mut largest) = (0, 0, 0);
    let started = Instant::now();
    while rest > 0 {
        told += 1;
        browser
            .say(&json!({"type": "listMore", "request": told + 1}))
            .await?;
        let part = browser.next("listed").await?;
        let size = part.to_string().len();
        later += size;
        largest = largest.max(size);
        rest = part["rest"].as_u64().context("no count")?;
    }
    let all = started.elapsed().as_secs_f64() * 1000.0;

    let before = resident()?;
    for _ in 0..IDLE {
        open.push(
            arrived(&server, parts)
                .await
                .map(|(browser, _)| (browser, Value::Null))?,
        );
    }
    let each = resident()?.saturating_sub(before) as f64 / IDLE as f64;

    println!(
        "| {kept} | {} | {took:.1} | {bytes} | {:.0} | {:.1} | {later} | {told} | {largest} | {all:.0} | {each:.0} |",
        if parts { "parts" } else { "whole" },
        took + bytes as f64 * 8.0 / 300.0,
        took + bytes as f64 * 8.0 / 100_000.0,
    );
    server.shutdown().await;
    Ok(())
}
