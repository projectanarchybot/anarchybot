//! What waits, what is kept for later, favourites and sending on, by two people over their own
//! connections.

use super::{people::Joined, *};

/// What a tab is shown of a conversation when it opens it.
async fn shown(tab: &mut Tab, id: &str) -> Result<Value> {
    let frames = tab
        .done(json!({"type": "open", "conversationId": id}))
        .await?;
    let found = frames.iter().find(|frame| frame["type"] == "conversation");
    Ok(found.context("not shown")?["conversation"].clone())
}

/// A conversation whose first answer has ended: its id, the message and the answer.
async fn begun(tab: &mut Tab, agents: &[&str]) -> Result<(String, Value, Value)> {
    let id = new_id();
    let message = written("echo oi");
    let said = message["id"].clone();
    let command =
        json!({"type": "create", "conversationId": id, "agentIds": agents, "message": message});
    tab.converse(&id, &mut View::default(), command, 2).await?;
    let answer = shown(tab, &id).await?["messages"][1]["id"].clone();
    Ok((id, said, answer))
}

fn favourite(conversation: &str, message: &Value) -> Value {
    json!({"type": "favourite", "conversationId": conversation, "messageId": message, "on": true})
}

fn queue(conversation: &str, change: Value) -> Value {
    json!({"type": "queue", "conversationId": conversation, "change": change})
}

fn schedule(conversation: &str, at: i64) -> Value {
    let message = written("echo amanhã");
    json!({"type": "schedule", "conversationId": conversation, "message": message, "at": at})
}

fn reschedule(conversation: &str, message: &Value, at: i64) -> Value {
    json!({"type": "reschedule", "conversationId": conversation, "messageId": message,
        "text": "echo mudado", "at": at})
}

fn unschedule(conversation: &str, message: &Value) -> Value {
    json!({"type": "unschedule", "conversationId": conversation, "messageId": message})
}

fn send_on(conversation: &str, answer: &Value, to: &str) -> Value {
    json!({"type": "sendOn", "conversationId": conversation, "messageId": answer,
        "targets": [{"conversationId": to, "messageId": new_id()}]})
}

#[tokio::test]
async fn what_one_keeps_in_a_conversation_of_both_is_theirs_alone() -> Result<()> {
    let Joined {
        running,
        mut owner,
        mut bia,
        ..
    } = Running::with_bia().await?;
    let nina = owner.new_agent("Nina").await?;
    let ivo = owner.new_agent("Ivo").await?;
    let group = [nina.as_str(), ivo.as_str()];
    // Of who was in before, so both see them; Bia's are hers alone.
    let (shared, said, answer) = begun(&mut owner, &[nina.as_str()]).await?;
    let (of_both, _, _) = begun(&mut owner, &group).await?;
    let (hers, hers_said, hers_answer) = begun(&mut bia, &[nina.as_str()]).await?;
    let (hers_group, _, _) = begun(&mut bia, &group).await?;

    // A favourite of one is not the other's.
    bia.done(favourite(&shared, &said)).await?;
    assert_eq!(shown(&mut bia, &shared).await?["favourites"], json!([said]));
    assert_eq!(shown(&mut owner, &shared).await?["favourites"], Value::Null);
    let (_, reason) = owner.refusal(favourite(&hers, &hers_said)).await?;
    assert_eq!(reason, "missing");

    // Nobody moves, changes or takes out what the other has waiting.
    owner.done(send(&shared, "slow")).await?;
    owner
        .until(|frame| frame["type"] == "text" && frame["conversationId"] == shared.as_str())
        .await?;
    let (one, two) = (written("echo um"), written("echo dois"));
    for message in [&one, &two] {
        let command = json!({"type": "send", "conversationId": shared, "message": message});
        owner.done(command).await?;
    }
    let waiting = json!([one["id"], two["id"]]);
    assert_eq!(shown(&mut owner, &shared).await?["waiting"], waiting);
    let text = json!({"kind": "text", "id": one["id"], "text": "echo da Bia"});
    bia.refused(queue(&shared, text)).await?;
    let drop = json!({"kind": "drop", "id": one["id"]});
    bia.refused(queue(&shared, drop.clone())).await?;
    let order = json!({"kind": "order", "ids": [two["id"], one["id"]]});
    bia.answered(queue(&shared, order)).await?;
    let now = shown(&mut owner, &shared).await?;
    assert_eq!(now["waiting"], waiting);
    let kept = now["messages"].as_array().context("no messages")?;
    assert!(kept.iter().any(|it| it["text"] == "echo um"), "{now}");
    // What is not seen answers as what does not exist.
    let unseen = owner.refusal(queue(&hers, drop.clone())).await?;
    assert_eq!(unseen, owner.refusal(queue(&new_id(), drop)).await?);

    // Nor what the other keeps for later.
    let ahead = anarchy_core::now() + 3_600_000;
    owner.done(schedule(&shared, ahead)).await?;
    let scheduled = shown(&mut owner, &shared).await?["scheduled"].clone();
    let id = scheduled[0]["id"].clone();
    assert_eq!(shown(&mut bia, &shared).await?["scheduled"], Value::Null);
    let (_, reason) = bia.refusal(reschedule(&shared, &id, ahead)).await?;
    assert_eq!(reason, "missing");
    bia.answered(unschedule(&shared, &id)).await?;
    assert_eq!(
        shown(&mut owner, &shared).await?["scheduled"],
        scheduled,
        "as it was"
    );

    // Nothing is sent on from what is not seen, nor to where it is not.
    for command in [
        send_on(&hers, &hers_answer, &of_both),
        send_on(&shared, &answer, &hers_group),
    ] {
        let (_, reason) = owner.refusal(command).await?;
        assert_eq!(reason, "missing");
    }
    bia.done(send_on(&shared, &answer, &of_both)).await?;
    let there = shown(&mut owner, &of_both).await?;
    assert_eq!(there["messages"][2]["origin"]["bot"], "Nina", "{there}");

    // Who only reads keeps favourites and uses none of the others.
    let cookie = running.joined(&mut owner, "Caio", "viewer").await?;
    let (mut caio, _) = running.greeted(&cookie).await?;
    caio.done(favourite(&shared, &said)).await?;
    for command in [
        queue(&shared, json!({"kind": "drop", "id": one["id"]})),
        schedule(&shared, ahead),
        reschedule(&shared, &id, ahead),
        unschedule(&shared, &id),
        send_on(&shared, &answer, &of_both),
    ] {
        let (_, reason) = caio.refusal(command.clone()).await?;
        assert_eq!(reason, "role", "{command}");
    }
    running.server.shutdown().await;
    Ok(())
}
