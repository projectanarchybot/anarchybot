//! A long list of conversations, which a screen that says it can takes in parts.

use std::collections::HashSet;

use anarchy_store::{ConversationId, MessageId, NewMessage, ProjectId, Store};

use super::*;

const KEPT: usize = 150;

fn written_at(at: usize) -> Result<NewMessage> {
    Ok(NewMessage {
        id: MessageId::random(),
        at: 1_000 + i64::try_from(at)?,
        text: format!("assunto {at}"),
        answered: None,
        by: None,
        quotes: Vec::new(),
        uses: Vec::new(),
    })
}

/// A server that was stopped, given `KEPT` conversations older than any other, and started again.
async fn full_server() -> Result<Running> {
    let running = Running::start().await?;
    let mut tab = running.tab().await?;
    let project: ProjectId = serde_json::from_value(tab.workspace["project"]["id"].clone())?;
    tab.new_agent("Nina").await?;
    drop(tab);
    let Running {
        server, folders, ..
    } = running;
    server.shutdown().await;
    let store = Store::open(&folders.root.path().join("data/anarchy.db"))?;
    for at in 0..KEPT {
        let conversation = anarchy_store::Conversation {
            id: ConversationId::random(),
            project_id: project.clone(),
            title: format!("assunto {at}"),
            agent_ids: Vec::new(),
        };
        store
            .create_conversation(conversation, written_at(at)?, Vec::new())
            .await?;
    }
    store.close();
    let config = folders.config(PING_EVERY);
    Running::configured(folders, config).await
}

fn ids(frame: &Value) -> impl Iterator<Item = &str> {
    let all = frame["conversations"].as_array().into_iter().flatten();
    all.filter_map(|one| one["id"].as_str())
}

/// A list cut short, or one conversation told twice or never, would look like something was lost.
/// An app from before does not say it takes parts, and must get all of it as ever.
#[tokio::test]
async fn a_long_list_comes_in_parts_to_who_takes_them_and_whole_to_who_does_not() -> Result<()> {
    let running = full_server().await?;
    let before = running.tab().await?;
    let total = ids(&before.workspace).count();
    assert!(total >= KEPT, "{total}");
    assert!(before.workspace["rest"].is_null());

    let mut tab = running
        .tab_with(json!({"type": "start", "open": [], "parts": true}))
        .await?;
    let first = tab.workspace.clone();
    let mut rest = first["rest"].as_u64().context("nothing left for later")?;
    assert_eq!(ids(&first).count() + usize::try_from(rest)?, total);
    // Meant for a slow line: what the first screen shows, in under a second at 300 kbit/s.
    assert!(
        first.to_string().len() < 37_500,
        "{}",
        first.to_string().len()
    );
    let mut told: HashSet<String> = ids(&first).map(str::to_owned).collect();

    // What the person does in between goes ahead, and a change to one not yet told is not lost.
    let mut last = None;
    while rest > 0 {
        tab.ask(json!({"type": "listMore"})).await?;
        let part = loop {
            let frame = tab.next().await?;
            if frame["type"] == "listed" {
                break frame;
            }
        };
        rest = part["rest"].as_u64().context("no count")?;
        for id in ids(&part) {
            assert!(told.insert(id.to_owned()), "told twice: {id}");
        }
        last = ids(&part).last().map(str::to_owned);
        if told.len() < total {
            let oldest = ids(&before.workspace).last().context("none")?;
            let renamed = json!({"type": "renameConversation", "conversationId": oldest, "title": "renomeado"});
            tab.ask(renamed).await?;
        }
    }
    assert_eq!(told.len(), total);
    assert!(last.is_some());

    // Once all was told, what changed meanwhile comes, whole.
    let now = tab.workspace_where(|it| it["rest"].is_null()).await?;
    let renamed = now["conversations"].as_array().context("no list")?;
    assert!(renamed.iter().any(|one| one["title"] == "renomeado"));
    running.server.shutdown().await;
    Ok(())
}
