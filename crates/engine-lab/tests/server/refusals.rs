//! Why the server says no, in the words the screen knows.

use std::fs;

use super::*;

#[tokio::test]
async fn every_refusal_carries_its_reason() -> Result<()> {
    let running = Running::start().await?;
    let root = running.folders.root.path().to_owned();
    fs::write(root.join("claude.refuse"), "")?;
    fs::remove_file(root.join("codex"))?;
    let mut tab = running.tab().await?;
    tab.new_agent("Nina").await?;

    let missing = json!({"type": "profile", "agentId": "nobody"});
    let taken = create_agent(&new_id(), &profile("Nina", "claude"));
    let folder = json!({"type": "addProject", "path": "~/nowhere"});
    let relative = json!({"type": "folders", "path": "somewhere/"});
    let nameless = create_agent(&new_id(), &profile("@", "claude"));
    let absent = json!({"type": "connect", "engine": "codex"});
    let unfinished = json!({"type": "connect", "engine": "claude"});
    for (command, expected) in [
        (missing, "missing"),
        (taken, "taken"),
        (folder, "folder"),
        (relative, "folder"),
        (nameless, "invalid"),
        (absent, "notInstalled"),
        (unfinished, "notSignedIn"),
    ] {
        let (error, reason) = tab.refusal(command.clone()).await?;
        assert_eq!(reason, expected, "{command}: {error}");
    }
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn an_unknown_command_is_refused_and_the_tab_goes_on() -> Result<()> {
    let running = Running::start().await?;
    let mut tab = running.tab().await?;

    for command in [
        json!({"type": "removeConnector", "id": "x"}),
        json!({"type": "stop", "conversationId": 7}),
        json!({"nothing": true}),
    ] {
        let (error, reason) = tab.refusal(command.clone()).await?;
        assert_eq!(reason, "invalid", "{command}: {error}");
    }

    tab.new_agent("Nina").await?;
    running.server.shutdown().await;
    Ok(())
}
