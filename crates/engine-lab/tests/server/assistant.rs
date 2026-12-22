//! How each person has the program, and their assistant, over a real socket.

use super::*;

fn chosen_persona() -> Value {
    json!({"callsMe": "Marina", "manner": "direct", "length": "short", "remember": "",
        "subjects": ["agenda"]})
}

fn mode_of<'a>(workspace: &'a Value, person: &str) -> Option<&'a Value> {
    let modes = workspace["modes"].as_array()?;
    modes.iter().find(|mode| mode["personId"] == person)
}

#[tokio::test]
async fn each_person_has_their_own_mode() -> Result<()> {
    let running = Running::start().await?;
    let mut owner = running.tab().await?;
    let cookie = running.joined(&mut owner, "Bia", "member").await?;
    let (mut member, me) = running.greeted(&cookie).await?;
    let member_id = me["id"].as_str().context("no id")?.to_owned();

    owner
        .done(json!({"type": "setMode", "advanced": true}))
        .await?;
    member
        .done(json!({"type": "setMode", "advanced": false}))
        .await?;

    let both = owner
        .workspace_where(|it| mode_of(it, &member_id).is_some())
        .await?;
    assert_eq!(
        mode_of(&both, "owner").context("no owner")?["advanced"],
        true
    );
    assert_eq!(
        mode_of(&both, &member_id).context("no member")?["advanced"],
        false
    );
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn the_first_use_gives_the_owner_an_assistant_that_stays() -> Result<()> {
    let running = Running::start().await?;
    let mut owner = running.tab().await?;
    let (agent, conversation) = (new_id(), new_id());
    let start = json!({"type": "startAssistant", "agentId": agent, "conversationId": conversation,
        "messageId": new_id(), "name": "Lia", "shape": "bowl", "color": "violet",
        "persona": chosen_persona(), "greeting": "Oi, Marina!"});
    let (_, reason) = owner.refusal(start.clone()).await?;
    assert_eq!(reason, "notSignedIn");

    let key = json!({"type": "setKey", "engine": "claude", "key": "sk-test-0123456789abcdef"});
    owner.settings(key).await?;
    owner.done(start).await?;

    let workspace = owner
        .workspace_where(|it| mode_of(it, "owner").is_some())
        .await?;
    assert_eq!(
        mode_of(&workspace, "owner").context("no owner")?["assistantId"],
        agent.as_str()
    );
    let persona = owner
        .reply_to(json!({"type": "persona"}), "persona")
        .await?;
    assert_eq!(persona, chosen_persona());
    let remove = json!({"type": "removeAgent", "agentId": agent});
    owner.refused(remove).await?;
    running.server.shutdown().await;
    Ok(())
}
