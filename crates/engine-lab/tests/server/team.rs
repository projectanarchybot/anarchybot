//! One agent asking another over the socket, and what is told of it.

use super::*;

#[tokio::test]
async fn what_one_asks_another_is_shown_and_listed() -> Result<()> {
    let Team {
        running,
        mut tab,
        nina,
    } = Team::start().await?;
    let ivo = tab.new_agent("Ivo").await?;
    let mut profile = profile("Nina", "claude");
    profile["team"] = json!({"delegates": true});
    tab.done(json!({"type": "updateAgent", "agentId": nina, "profile": profile}))
        .await?;
    tab.workspace_where(|it| {
        it["agents"]
            .as_array()
            .is_some_and(|all| all.iter().any(|one| one["team"]["delegates"] == true))
    })
    .await?;

    let id = new_id();
    let ask = r#"tool ask_teammate {"name":"Ivo","task":"echo conferido"}"#;
    tab.done(create(&id, &nina, ask)).await?;
    let asked = tab
        .until(|frame| !frame["message"]["asked"].is_null())
        .await?;
    let asked = &asked.last().context("no frame")?["message"];
    assert_eq!(asked["agentId"], ivo.as_str());
    assert_eq!(asked["asked"]["agentId"], nina.as_str());
    assert_eq!(asked["asked"]["task"], "echo conferido");

    tab.workspace_where(|it| {
        it["conversations"][0]["latest"]
            .as_str()
            .is_some_and(|latest| latest.starts_with("Nina: "))
    })
    .await?;
    let handoffs = tab
        .reply_to(json!({"type": "handoffs", "since": 0}), "handoffs")
        .await?;
    assert_eq!(handoffs[0]["from"], nina.as_str());
    assert_eq!(handoffs[0]["to"], ivo.as_str());
    assert_eq!(handoffs[0]["status"], "done");
    assert_eq!(handoffs[0]["conversationId"], id.as_str());
    running.server.shutdown().await;
    Ok(())
}
