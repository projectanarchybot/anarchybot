//! The browser of an agent through the whole server: the agent asks to open a page, the person
//! allows it, watches it, takes it over and gives it back.

use engine_lab::{Browser, serve_folder};
use tokio::process::Child;

use super::*;

const PAGE: &str = "<title>Orders</title><h1>Orders</h1>";

/// The whole server with a browser, its project being a page served to it.
pub(super) async fn with_site(page: &str) -> Result<(Running, Child, String)> {
    let folders = Folders::new()?;
    let project = folders.root.path().join("project");
    fs::write(project.join("index.html"), page)?;
    let (site, url) = serve_folder(&project).await?;
    let mut config = folders.config(PING_EVERY);
    let chrome = anarchy_browser::find(None).context("this test needs Chrome")?;
    config.browser = Some(chrome);
    let running = Running::configured(folders, config).await?;
    Ok((running, site, url))
}

/// A bot with a browser, asked to open `url`: with what the person sees while it asks to.
pub(super) async fn asked_to_open(tab: &mut Tab, url: &str) -> Result<(String, String, Value)> {
    let mut wanted = profile("Nina", "claude");
    wanted["tools"]["browser"] = true.into();
    let agent = new_id();
    tab.done(create_agent(&agent, &wanted)).await?;
    let conversation = new_id();
    let open = format!("tool browser_open {}", json!({"url": url}));
    tab.done(create(&conversation, &agent, &open)).await?;
    let asked = |it: &Value| it["requests"][0]["approval"]["kind"] == "web";
    let workspace = tab.workspace_where(asked).await?;
    Ok((agent, conversation, workspace))
}

/// The status with which the window of a conversation refuses to open.
async fn upgrade_refused(
    running: &Running,
    id: &str,
    cookie: &str,
    origin: &str,
) -> Result<http::StatusCode> {
    let mut request = format!("ws://{}/browser/{id}", running.host).into_client_request()?;
    for (name, value) in [("cookie", cookie), ("origin", origin)] {
        request.headers_mut().insert(name, value.parse()?);
    }
    match connect_async(request).await {
        Err(tokio_tungstenite::tungstenite::Error::Http(answer)) => Ok(answer.status()),
        other => bail!("not refused: {other:?}"),
    }
}

#[tokio::test]
async fn an_agent_browses_and_the_person_watches_and_takes_over() -> Result<()> {
    let (running, _site, url) = with_site(PAGE).await?;
    let mut tab = running.tab().await?;
    assert_eq!(tab.workspace["browser"], true);

    let (agent, conversation, workspace) = asked_to_open(&mut tab, &url).await?;
    assert_eq!(workspace["agents"][0]["browses"], true);
    let approval_id = workspace["requests"][0]["approval"]["id"].clone();
    tab.done(json!({"type": "answer", "approvalId": approval_id, "answer": "once"}))
        .await?;

    let watcher = Browser::open(&running.server).await?;
    let mut watching = watcher.watch(&conversation).await?;
    let state = watching.state(|state| state["title"] == "Orders").await;
    let state = state.context("the page was not shown")?;
    assert_eq!(
        (&state["agentId"], &state["open"]),
        (&json!(agent), &json!(true))
    );
    let size = json!({"type": "size", "width": 600, "height": 400, "scale": 1});
    watching.say(size).await?;
    let picture = watching.picture().await.context("no picture came")?;
    assert!(picture.starts_with(&[0xff, 0xd8]));

    // What only the person does is told in words, and giving the browser back answers it.
    tab.until(|told| told["activities"][0]["state"] == "done")
        .await
        .context("the opening did not end")?;
    let hand = r#"tool browser_hand_over {"task": "Sign in"}"#;
    tab.done(send(&conversation, hand)).await?;
    let asked = |it: &Value| it["requests"][0]["approval"]["kind"] == "handover";
    let workspace = tab.workspace_where(asked).await;
    let workspace = workspace.context("nothing was handed over")?;
    let approval = &workspace["requests"][0]["approval"];
    assert_eq!(approval["reason"], "Sign in");
    assert_eq!(approval["command"], url);
    watching.say(json!({"type": "take"})).await?;
    let taken = watching.state(|state| state["held"] == true).await;
    taken.context("it was not taken")?;
    watching.say(json!({"type": "give"})).await?;
    let given = watching.state(|state| state["held"] == false).await;
    given.context("it was not given back")?;
    tab.workspace_where(|it| it["requests"] == json!([]))
        .await
        .context("the request stayed")?;

    // Only who entered, from the page of the server, and only a conversation there is.
    let origin = format!("http://{}", running.host);
    let refused = async |id: &str, cookie: &str, origin: &str| {
        upgrade_refused(&running, id, cookie, origin).await
    };
    assert_eq!(refused(&conversation, "", &origin).await?, 401);
    let elsewhere = "http://evil.example";
    assert_eq!(
        refused(&conversation, &running.cookie, elsewhere).await?,
        403
    );
    assert_eq!(refused("none", &running.cookie, &origin).await?, 404);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn who_only_looks_knows_the_bot_browses_and_receives_nothing_of_the_page() -> Result<()> {
    let (running, _site, url) = with_site(PAGE).await?;
    let mut tab = running.tab().await?;
    let (_, conversation, workspace) = asked_to_open(&mut tab, &url).await?;
    let approval_id = workspace["requests"][0]["approval"]["id"].clone();
    tab.done(json!({"type": "answer", "approvalId": approval_id, "answer": "once"}))
        .await?;
    tab.until(|told| told["activities"][0]["state"] == "done")
        .await
        .context("the opening did not end")?;

    let cookie = running.joined(&mut tab, "Vera", "viewer").await?;
    let (mut vera, _) = running.greeted(&cookie).await?;

    // Neither the window nor the picture of the page of a request opens.
    let origin = format!("http://{}", running.host);
    assert_eq!(
        upgrade_refused(&running, &conversation, &cookie, &origin).await?,
        403
    );
    let approval = approval_id.as_str().context("no id")?;
    let picture = format!("/approvals/{approval}/picture");
    assert_eq!(
        running.get(&picture, &[("cookie", &cookie)]).await?.status,
        403
    );

    // The step says what was done, not what the page is.
    let open = json!({"type": "open", "conversationId": conversation});
    for (who, sees) in [(&mut tab, true), (&mut vera, false)] {
        let frames = who.done(open.clone()).await?;
        let shown = frames
            .iter()
            .find(|frame| frame["type"] == "conversation")
            .context("not shown")?;
        let steps = &shown["conversation"]["messages"][1]["steps"];
        assert_eq!(steps[0]["kind"], "web", "{steps}");
        assert_eq!(steps[0]["target"] != "", sees, "{steps}");
    }
    running.server.shutdown().await;
    Ok(())
}
