//! The memory over the socket: pages, a change that came late and what waits for the person.

use super::*;

fn put(id: &str, text: &str, version: u32) -> Value {
    json!({"type": "putMemoryPage", "page": {
        "id": id, "folder": "", "title": "Pix", "text": text, "version": version,
    }})
}

impl Tab {
    /// What the reply to a command carries under a name.
    async fn reply_to(&mut self, command: Value, field: &str) -> Result<Value> {
        let frames = self.done(command).await?;
        Ok(frames.last().context("no reply")?[field].clone())
    }
}

#[tokio::test]
async fn a_page_is_kept_found_and_never_overwritten_unseen() -> Result<()> {
    let Team {
        running,
        mut tab,
        nina,
    } = Team::start().await?;
    let id = new_id();
    let page = tab
        .reply_to(put(&id, "cobrar uma vez", 0), "memoryPage")
        .await?;
    assert_eq!(page["version"], 1);
    tab.done(put(&id, "cobrar só uma vez", 1)).await?;
    let (_, reason) = tab.refusal(put(&id, "outra coisa", 1)).await?;
    assert_eq!(reason, "changed");
    tab.workspace_where(|it| it["memoryRev"] == 2).await?;

    let command = json!({"type": "searchMemory", "text": "so um"});
    let found = tab.reply_to(command, "memoryFound").await?;
    assert_eq!(found[0]["id"], id.as_str());
    let command = json!({"type": "memoryVersions", "id": id});
    let versions = tab.reply_to(command, "versions").await?;
    assert_eq!(versions[0]["text"], "cobrar uma vez");
    let command = json!({"type": "restoreMemoryVersion", "id": id, "version": 1});
    let page = tab.reply_to(command, "memoryPage").await?;
    assert_eq!(page["text"], "cobrar uma vez");

    // What an agent proposes is counted in the workspace until answered.
    let proposed = r#"tool propose_memory {"text":"o valor muda"}"#;
    let conversation = new_id();
    tab.done(create(&conversation, &nina, proposed)).await?;
    tab.workspace_where(|it| it["proposals"] == 1).await?;
    let memory = tab.reply_to(json!({"type": "memory"}), "memory").await?;
    assert_eq!(memory["pages"][0]["title"], "Pix");
    let proposal = memory["proposals"][0]["id"].clone();
    tab.done(json!({"type": "answerProposal", "id": proposal, "keep": true}))
        .await?;
    tab.workspace_where(|it| it["proposals"].is_null()).await?;
    let command = json!({"type": "memoryNotes", "agentId": nina});
    let notes = tab.reply_to(command, "notes").await?;
    assert_eq!(notes[0]["text"], "o valor muda");
    let note = notes[0]["id"].clone();
    tab.done(json!({"type": "removeMemoryNote", "id": note}))
        .await?;
    tab.done(json!({"type": "removeMemoryPage", "id": id}))
        .await?;
    let memory = tab.reply_to(json!({"type": "memory"}), "memory").await?;
    assert_eq!(memory, json!({"pages": [], "notes": [], "proposals": []}));
    running.server.shutdown().await;
    Ok(())
}
