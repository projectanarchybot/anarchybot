//! Renaming and deleting conversations, as the tabs see it.

use super::*;

fn command(kind: &str, id: &str) -> Value {
    json!({"type": kind, "conversationId": id})
}

fn of<'a>(kind: &'a str, id: &'a str) -> impl Fn(&Value) -> bool + 'a {
    move |frame| frame["type"] == kind && frame["conversationId"] == id
}

#[tokio::test]
async fn every_tab_sees_a_conversation_renamed_and_then_leave() -> Result<()> {
    let mut team = Team::start().await?;
    let (id, _) = team.answered("echo um").await?;
    let mut other = team.running.tab().await?;
    other.done(command("open", &id)).await?;

    let rename = json!({"type": "renameConversation", "conversationId": id, "title": " Pix "});
    team.tab.done(rename).await?;
    let told = other.until(of("title", &id)).await?;
    assert_eq!(told.last().context("not told")?["title"], "Pix");
    other
        .workspace_where(|it| it["conversations"][0]["title"] == "Pix")
        .await?;
    let empty = json!({"type": "renameConversation", "conversationId": id, "title": "  "});
    assert_eq!(team.tab.refusal(empty).await?.1, "invalid");

    team.tab.done(command("removeConversation", &id)).await?;
    other.until(of("removed", &id)).await?;
    // Twice, and with a message on its way, is harmless.
    team.tab.done(command("removeConversation", &id)).await?;
    assert_eq!(other.refusal(send(&id, "tarde")).await?.1, "missing");
    let again = team.running.tab().await?;
    assert_eq!(again.workspace["conversations"], json!([]));
    assert_eq!(again.workspace["projects"][0]["conversations"], 0);

    // A tab that was away hears of it when it comes back, whatever it last saw.
    let mut away = team.running.connect().await?;
    let start = away.start_again(&[&id]);
    away.say(start).await?;
    away.until(of("removed", &id)).await?;
    team.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn the_places_of_a_conversation_are_asked_for_and_nothing_waits_to_be_apart() -> Result<()> {
    let mut team = Team::start().await?;
    let (id, _) = team.answered("echo um").await?;

    let frames = team.tab.done(command("topics", &id)).await?;
    let reply = frames.last().context("no reply")?;
    assert_eq!(reply["topics"][0]["text"], "echo um", "{reply}");

    // Twice, as after a connection that fell: nothing is waiting, and nothing is made.
    let separate = json!({"type": "separate", "conversationId": id, "messageId": new_id(),
        "newConversationId": new_id()});
    team.tab.done(separate.clone()).await?;
    team.tab.done(separate).await?;
    // One that comes now is told how all stands; the first may still be waiting to hear it.
    let again = team.running.tab().await?;
    let listed = again.workspace["conversations"].as_array().map(Vec::len);
    assert_eq!(listed, Some(1));
    team.running.server.shutdown().await;
    Ok(())
}
