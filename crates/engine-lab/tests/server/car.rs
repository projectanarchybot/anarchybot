//! What the car asks: what there is to hear, a yes or a no by voice and a message said while
//! driving.

use super::*;

fn said(approval: &str, said: &str) -> Value {
    json!({"type": "answerSaid", "approvalId": approval, "said": said, "language": "pt"})
}

async fn with_nina() -> Result<(Running, Tab, String)> {
    let running = Running::start().await?;
    let mut tab = running.tab().await?;
    let nina = tab.new_agent("Nina").await?;
    Ok((running, tab, nina))
}

#[tokio::test]
async fn a_thing_kept_to_read_later_is_spoken_once_and_goes_when_it_is_done() -> Result<()> {
    let (running, mut tab) = voiced().await?;
    let item = json!({"kind": "bookmark", "title": "Receita de pão"});
    tab.done(json!({"type": "saveItem", "item": item})).await?;

    let listening = json!({"type": "listening", "language": "pt"});
    let listed = tab.reply_to(listening.clone(), "listening").await?;
    assert_eq!(listed["voice"], true);
    assert_eq!(listed["groups"][0]["kind"], "later");
    let piece = &listed["groups"][0]["pieces"][0];
    assert_eq!(piece["title"], "Receita de pão");
    let path = format!(
        "/listen/{}?language=pt",
        piece["id"].as_str().context("no id")?
    );

    assert_eq!(running.get(&path, &[]).await?.status, 401);
    let cookie = [("Cookie", running.cookie.as_str())];
    let sound = running.get(&path, &cookie).await?;
    assert_eq!(sound.status, 200);
    assert!(sound.head.contains("audio/wav"), "{}", sound.head);
    let unknown = running.get("/listen/iabc?language=pt", &cookie).await?;
    assert_eq!(unknown.status, 404);

    let id = piece["id"].as_str().context("no id")?;
    tab.done(json!({"type": "removeItem", "id": &id[1..]}))
        .await?;
    let listed = tab.reply_to(listening, "listening").await?;
    assert_eq!(listed["groups"], json!([]));
    assert_eq!(running.get(&path, &cookie).await?.status, 404);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_voice_never_allows_a_command_and_a_no_refuses_it() -> Result<()> {
    let (running, mut tab, nina) = with_nina().await?;
    let conversation = new_id();
    tab.done(create(&conversation, &nina, "use bash make"))
        .await?;
    let workspace = tab
        .workspace_where(|it| it["requests"][0]["approval"]["id"].is_string())
        .await?;
    let approval = workspace["requests"][0]["approval"]["id"]
        .as_str()
        .context("no request")?;

    for (heard, outcome) in [
        ("pode", "needsTouch"),
        ("pode, mas depois", "unsure"),
        ("não", "refused"),
    ] {
        let became = tab.reply_to(said(approval, heard), "said").await?;
        assert_eq!(became, outcome, "{heard}");
    }
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn who_drives_is_told_to_the_bot_with_that_message_alone() -> Result<()> {
    let (running, mut tab, nina) = with_nina().await?;
    let conversation = new_id();
    let mut view = View::default();
    let first = create(&conversation, &nina, "echo um");
    tab.converse(&conversation, &mut view, first, 2).await?;

    let mut message = written("echo dois");
    message["driving"] = json!(true);
    let second = json!({"type": "send", "conversationId": conversation, "message": message});
    tab.converse(&conversation, &mut view, second, 4).await?;
    let third = send(&conversation, "echo tres");
    tab.converse(&conversation, &mut view, third, 6).await?;

    let answers = [&view.messages[3].1, &view.messages[5].1];
    assert!(answers[0].contains("driving"), "{answers:?}");
    assert!(!answers[1].contains("driving"), "{answers:?}");
    running.server.shutdown().await;
    Ok(())
}
