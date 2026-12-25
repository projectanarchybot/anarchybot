//! The browser of an agent through the whole server: the agent asks to open a page, the person
//! allows it, watches it, takes it over and gives it back.

use engine_lab::{Browser, Watching, serve_folder};
use tokio::process::Child;

use super::*;

const PAGE: &str = "<title>Orders</title><h1>Orders</h1>";

/// The whole server with a browser, its project being a page served to it.
pub(super) async fn with_site(page: &str) -> Result<(Running, Child, String)> {
    with_site_set(page, |_| {}).await
}

/// The same, with other settings of the server.
pub(super) async fn with_site_set(
    page: &str,
    adjust: impl FnOnce(&mut Config),
) -> Result<(Running, Child, String)> {
    let folders = Folders::new()?;
    let project = folders.root.path().join("project");
    fs::write(project.join("index.html"), page)?;
    let (site, url) = serve_folder(&project).await?;
    let mut config = folders.config(PING_EVERY);
    let chrome = anarchy_browser::find(None).context("this test needs Chrome")?;
    config.browser = Some(chrome);
    adjust(&mut config);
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

/// A bot that opened this page: the bot, its conversation and the request answered for it.
pub(super) async fn opened(tab: &mut Tab, url: &str) -> Result<(String, String, Value)> {
    let (agent, conversation, workspace) = asked_to_open(tab, url).await?;
    let approval_id = workspace["requests"][0]["approval"]["id"].clone();
    tab.done(json!({"type": "answer", "approvalId": approval_id, "answer": "once"}))
        .await?;
    tab.until(|told| told["activities"][0]["state"] == "done")
        .await
        .context("the opening did not end")?;
    Ok((agent, conversation, approval_id))
}

/// The same, with the person already watching the page, whose title is `title`.
async fn watched(page: &str, title: &str) -> Result<(Running, Child, Tab, String, Watching)> {
    let (running, site, url) = with_site(page).await?;
    let mut tab = running.tab().await?;
    let (_, conversation, _) = opened(&mut tab, &url).await?;
    let watcher = Browser::open(&running.server).await?;
    let mut watching = watcher.watch(&conversation).await?;
    watching.state(|state| state["title"] == title).await?;
    Ok((running, site, tab, conversation, watching))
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
    let (_, conversation, approval_id) = opened(&mut tab, &url).await?;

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

/// The left button of the person at a point, as their screen says it.
fn pointer(kind: &str, x: u32, y: u32) -> Value {
    json!({"type": "input", "input":
        {"type": "mouse", "kind": kind, "x": x, "y": y, "button": "left", "count": 1}})
}

/// A button that takes all of the corner, so that where to press it is known.
const BUTTON: &str = "<title>Orders</title><body style='margin:0'>\
    <button style='width:200px;height:100px' onclick=\"document.title = 'Pressed'; location.hash = 'pressed'\">Greet</button>";

#[tokio::test]
async fn what_the_person_shows_is_kept_repeated_and_forgotten() -> Result<()> {
    let (running, _site, _tab, _, mut watching) = watched(BUTTON, "Orders").await?;

    watching.say(json!({"type": "teach"})).await?;
    watching.told("teaching").await?;
    let press = |kind: &str| pointer(kind, 100, 50);
    watching.say(press("down")).await?;
    let noted = watching.told("teaching").await?;
    assert_eq!(noted["steps"][1]["target"]["name"], "Greet", "{noted}");
    watching.say(press("up")).await?;
    let pressed = watching.state(|state| state["title"] == "Pressed").await;
    pressed.context("after the press")?;
    watching
        .say(json!({"type": "taught", "name": "Greet"}))
        .await?;
    let learned = watching.told("learned").await?;
    assert_eq!(learned["learned"][0]["name"], "Greet", "{learned}");
    let id = learned["learned"][0]["id"].clone();

    watching.say(json!({"type": "reload"})).await?;
    let reloaded = watching.state(|state| state["title"] == "Orders").await;
    reloaded.context("after the reload")?;
    watching.say(json!({"type": "copy"})).await?;
    assert_eq!(watching.told("copied").await?["text"], "");
    watching.say(json!({"type": "newTab"})).await?;
    let state = watching
        .state(|state| state["tabs"].as_array().is_some_and(|tabs| tabs.len() == 2))
        .await
        .context("after the new tab")?;
    let other = state["tabs"][1]["id"].clone();
    watching
        .say(json!({"type": "closeTab", "id": other}))
        .await?;
    watching
        .state(|state| state["tabs"].as_array().is_some_and(|tabs| tabs.len() == 1))
        .await
        .context("after closing the tab")?;
    watching.say(json!({"type": "give"})).await?;
    let given = watching.state(|state| state["held"] == false).await;
    given.context("after giving it back")?;

    watching.say(json!({"type": "repeat", "id": id})).await?;
    loop {
        let said = watching
            .state(|state| {
                state["replay"]["waiting"]["for"].is_string()
                    || state["title"] == "Pressed" && state["replay"].is_null()
            })
            .await
            .context("while repeating")?;
        match said["replay"]["waiting"]["for"].as_str() {
            Some("yes") => watching.say(json!({"type": "allow", "yes": true})).await?,
            Some(_) => bail!("it waits for the person: {said}"),
            None => break,
        }
    }

    watching.say(json!({"type": "forget", "id": id})).await?;
    let learned = watching.told("learned").await?;
    assert_eq!(learned["learned"], json!([]));
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn profiles_of_the_browser_are_named_used_and_removed() -> Result<()> {
    let (running, _site, _) = with_site(PAGE).await?;
    let mut tab = running.tab().await?;
    let agent = tab.new_agent("Nina").await?;
    let id = new_id();
    let wanted = |private: bool, proxy: Option<&str>| {
        json!({"type": "putBrowserProfile", "id": id, "name": "Work", "color": "blue",
            "private": private, "proxy": proxy, "proxyUser": "ana",
            "password": "s3cret-word", "agentIds": [agent]})
    };
    let address = "http://127.0.0.1:9";
    let profiles = tab
        .reply_to(wanted(true, Some(address)), "browserProfiles")
        .await?;
    let [first, work] = profiles.as_array().context("no profiles")?.as_slice() else {
        bail!("{profiles}");
    };
    assert_eq!(
        (&first["private"], &work["name"], &work["proxy"]),
        (&json!(false), &json!("Work"), &json!(address))
    );
    assert_eq!(work["agentIds"], json!([agent]));
    assert_eq!(work["hasPassword"], true);
    assert!(!profiles.to_string().contains("s3cret-word"), "{profiles}");

    // An address that is not of a proxy is not kept.
    tab.refused(wanted(true, Some("ftp://elsewhere"))).await?;

    let remove = json!({"type": "removeBrowserProfile", "id": id});
    let profiles = tab.reply_to(remove, "browserProfiles").await?;
    assert_eq!(profiles.as_array().map(Vec::len), Some(1), "{profiles}");
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn where_the_person_is_is_asked_in_their_browser_and_rounded() -> Result<()> {
    let (running, _site, _) = with_site(PAGE).await?;
    let mut tab = running.tab().await?;
    let mut wanted = profile("Nina", "claude");
    wanted["tools"]["browser"] = true.into();
    let (agent, conversation) = (new_id(), new_id());
    tab.done(create_agent(&agent, &wanted)).await?;
    let ask = r#"tool browser_locate {"why": "what is near", "precision": "city"}"#;
    let mut view = View::default();
    view.take_all(
        &conversation,
        &tab.done(create(&conversation, &agent, ask)).await?,
    );
    // What is said of the conversation while the request comes is part of it.
    while tab.workspace["requests"][0]["approval"]["kind"] != "location" {
        let frame = tab.next().await?;
        view.take(&conversation, &frame);
    }
    let share = json!({"type": "shareLocation",
        "approvalId": tab.workspace["requests"][0]["approval"]["id"],
        "latitude": -23.55052, "longitude": -46.633308});
    view.take_all(&conversation, &tab.done(share).await?);
    tab.whole(&conversation, &mut view, 2).await?;
    let answer = view.answer().context("no answer")?;
    assert!(
        answer.contains("-23.6") && !answer.contains("23.55"),
        "{answer}"
    );
    running.server.shutdown().await;
    Ok(())
}

/// A box of proof at the corner, which goes once it is marked.
const PROOF: &str = "<title>Check</title><input type=\"checkbox\" class=\"captcha\" \
    style=\"position:fixed;left:0;top:0;width:100px;height:100px;margin:0\" \
    onclick=\"setTimeout(() => { this.remove(); document.title = 'Passed' })\">";

#[tokio::test]
async fn a_proof_is_the_persons_and_the_bot_goes_on_by_itself() -> Result<()> {
    let (running, _site, mut tab, conversation, mut watching) = watched(PROOF, "Check").await?;
    let asked = |it: &Value| it["requests"][0]["approval"]["kind"] == "handover";
    let hand = |task: &str| {
        let input = json!({"task": task, "proof": true});
        format!("tool browser_hand_over {input}")
    };

    tab.done(send(&conversation, &hand("Mark the box"))).await?;
    let workspace = tab.workspace_where(asked).await.context("not asked")?;
    assert_eq!(workspace["requests"][0]["approval"]["proof"], true);
    watching.say(json!({"type": "take"})).await?;
    let taken = watching.state(|state| state["held"] == true).await;
    taken.context("it was not taken")?;
    for kind in ["down", "up"] {
        watching.say(pointer(kind, 50, 50)).await?;
    }
    // Nobody presses the button that gives it back.
    let back = watching.state(|state| state["held"] == false).await;
    back.context("it did not go back by itself")?;
    // The end of the answer may be told before the list without the request: waited for first.
    tab.until(|told| told["activities"][0]["state"] == "done")
        .await
        .context("the bot did not go on")?;
    tab.workspace_where(|it| it["requests"] == json!([]))
        .await
        .context("the request stayed")?;

    // Asked a third time in one answer, the person is not called.
    let thrice = format!(
        "all {} && {} && {}",
        hand("One"),
        hand("Two"),
        hand("Three")
    );
    tab.done(send(&conversation, &thrice)).await?;
    for task in ["One", "Two"] {
        tab.workspace_where(|it| it["requests"][0]["approval"]["reason"] == task)
            .await
            .context("not called")?;
        watching.say(json!({"type": "take"})).await?;
        let taken = watching.state(|state| state["held"] == true).await;
        taken.context("it was not taken again")?;
        watching.say(json!({"type": "give"})).await?;
        let given = watching.state(|state| state["held"] == false).await;
        given.context("it was not given back")?;
    }
    // Were the third put to them, the answer would be waiting.
    tab.until(|told| told["activities"][0]["state"] == "done")
        .await
        .context("called a third time")?;
    running.server.shutdown().await;
    Ok(())
}
