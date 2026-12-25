//! What a person who never had a bot, or loses it, is left with: the lists, a flow run by hand
//! and what the browser kept.

use std::collections::BTreeMap;

use super::{
    browser::with_site,
    notices::{away, subscribe},
    people::{TABLE, let_browse, restrict},
    *,
};

/// The reading commands of who takes part, besides the ones of who only looks.
const READ_BY_MEMBERS: [&str; 11] = [
    "browserProfiles",
    "documentFiles",
    "factHistory",
    "facts",
    "keptForPages",
    "mailDrafts",
    "mailList",
    "memoryFindings",
    "previewPorts",
    "privateConversations",
    "retiring",
];
/// Greets the tab, which was greeted already, and takes who asks out of the server.
const NOT_A_READ: [&str; 2] = ["start", "eraseAccount"];

#[tokio::test]
async fn no_list_names_a_bot_or_a_conversation_out_of_sight() -> Result<()> {
    let running = Running::start().await?;
    let mut owner = running.tab().await?;
    // Who is let in keeps to themselves: what Bia makes is Bia's alone.
    let (mut bia, _) = running.member(&mut owner, "Bia").await?;
    let bot = bia.new_agent("Zulmira").await?;
    bia.done(restrict(&bot)).await?;
    let conversation = new_id();
    let mut view = View::default();
    let asked = create(&conversation, &bot, "echo segredoqwx");
    bia.converse(&conversation, &mut view, asked, 2).await?;

    // Something of each kind that keeps the bot with it.
    let project = bia.workspace["project"]["id"].clone();
    let steps = json!([{"agentId": bot, "task": "echo ok", "wait": false}]);
    for command in [
        json!({"type": "putRoutine", "routine": {
            "id": new_id(), "name": "Semana", "agentId": bot, "task": "echo ok", "on": true,
            "when": {"kind": "call"}, "zone": "UTC", "where": "same",
        }}),
        json!({"type": "putFlow", "id": new_id(), "name": "Mensal", "steps": steps}),
        json!({"type": "putAutomation", "automation": {
            "id": new_id(), "name": "Aviso", "event": "call", "steps": steps,
            "ask": "outside", "on": true,
        }}),
        json!({"type": "putSkill", "skill": {
            "id": new_id(), "name": "Receitas", "about": "a", "text": "x", "icon": "book",
            "color": "blue", "version": 0, "agentIds": [bot],
        }}),
        json!({"type": "putGroup", "projectId": project, "id": new_id(), "name": "Casa", "agentIds": [bot]}),
        json!({"type": "putTable", "id": new_id(), "agentId": bot, "name": "Contas",
            "columns": [{"name": "Pago", "kind": "yesno"}]}),
        json!({"type": "pin", "conversationId": conversation, "messageId": view.messages[1].0, "pinned": true}),
    ] {
        bia.done(command).await?;
    }

    let cookie = running.joined(&mut owner, "Caio", "member").await?;
    let (mut caio, _) = running.greeted(&cookie).await?;
    let table: BTreeMap<String, Vec<Value>> = serde_json::from_str(TABLE)?;
    let reads = table["viewer"]
        .iter()
        .chain(table["member"].iter().filter(|one| {
            one["type"]
                .as_str()
                .is_some_and(|kind| READ_BY_MEMBERS.contains(&kind))
        }));
    let hidden = [bot.as_str(), "zulmira", conversation.as_str(), "segredoqwx"];
    let mut seen = 0;
    // Every leak at once, not the first alone.
    let mut told = Vec::new();
    for command in reads.filter(|one| !NOT_A_READ.iter().any(|kind| one["type"] == *kind)) {
        let mut command = command.clone();
        // A search that would find it, saying only a part of the word it looks for.
        if command["type"] == "search" || command["type"] == "searchMemory" {
            command["text"] = "segredo".into();
        }
        let kind = command["type"].clone();
        for frame in caio.answered(command).await? {
            let frame = frame.to_string().to_lowercase();
            let found = hidden.iter().find(|one| frame.contains(*one));
            if let Some(found) = found {
                told.push(format!("{kind} told {found}: {frame}"));
            }
        }
        seen += 1;
    }
    ensure!(told.is_empty(), "{told:#?}");
    ensure!(seen > 60, "only {seen} reads were asked");
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn who_runs_a_flow_by_hand_is_told_when_they_lose_its_bot() -> Result<()> {
    let (fake, team) = away().await?;
    let nina = team.nina;
    let mut owner = team.tab;
    let (mut bia, _) = team.running.member(&mut owner, "Bia").await?;
    let flow = new_id();
    let steps = json!([{"agentId": nina, "task": "echo ok", "wait": true}]);
    owner
        .done(json!({"type": "putFlow", "id": flow, "name": "Semana", "steps": steps}))
        .await?;
    bia.done(
        json!({"type": "runFlow", "id": flow, "conversationId": new_id(),
        "message": written("vai")}),
    )
    .await?;
    bia.workspace_where(|it| it["requests"][0]["approval"]["kind"] == "step")
        .await
        .context("the flow did not ask")?;
    bia.done(subscribe(&fake.endpoint("bia"))).await?;
    // What was asked may still be on its way to them.
    tokio::time::sleep(Duration::from_millis(500)).await;
    let told = fake.pushed("bia").len();

    owner.done(restrict(&nina)).await?;

    let another = async {
        while fake.pushed("bia").len() <= told {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    timeout(PATIENCE, another).await.context("not told")?;
    bia.workspace_where(|it| it["requests"] == json!([]))
        .await?;
    team.running.server.shutdown().await;
    Ok(())
}

/// The names of the folders where the browser of this server keeps something.
fn kept_browsing(running: &Running) -> Result<Vec<String>> {
    let mut names = Vec::new();
    for folder in fs::read_dir(running.folders.root.path().join("data/browser"))? {
        names.push(folder?.file_name().to_string_lossy().into_owned());
    }
    names.sort();
    Ok(names)
}

/// Allows the site a bot asks to open in whichever conversation is new in the requests.
async fn let_browse_the_new_one(tab: &mut Tab, done: &mut Vec<String>) -> Result<()> {
    let new = |it: &Value| {
        let requests = it["requests"].as_array();
        requests.into_iter().flatten().find_map(|request| {
            let id = request["conversationId"].as_str()?;
            let web = request["approval"]["kind"] == "web";
            (web && !done.iter().any(|one| one == id)).then(|| id.to_owned())
        })
    };
    let workspace = tab.workspace_where(|it| new(it).is_some()).await?;
    let conversation = new(&workspace).context("nothing asked")?;
    // What happens in a conversation is told to the tabs that have it open.
    tab.done(json!({"type": "open", "conversationId": conversation}))
        .await?;
    let_browse(tab, &conversation).await?;
    done.push(conversation);
    Ok(())
}

#[tokio::test]
async fn what_runs_by_itself_browses_as_its_maker_and_goes_with_who_is_removed() -> Result<()> {
    let (running, _site, url) = with_site("<title>Orders</title>").await?;
    let mut owner = running.tab().await?;
    // The first bot is the assistant of the owner, which cannot be removed.
    owner.new_agent("Dora").await?;
    let mut wanted = profile("Nina", "claude");
    wanted["tools"]["browser"] = true.into();
    let nina = new_id();
    owner.done(create_agent(&nina, &wanted)).await?;
    let (mut bia, bia_id) = running.member(&mut owner, "Bia").await?;
    let hers = format!("{nina}@{bia_id}");
    let open = format!("tool browser_open {}", json!({"url": url}));
    let steps = json!([{"agentId": nina, "task": open, "wait": false}]);
    let mut done = Vec::new();

    let routine = new_id();
    bia.done(json!({"type": "putRoutine", "routine": {
        "id": routine, "name": "Semana", "agentId": nina, "task": open, "on": true,
        "when": {"kind": "call"}, "zone": "UTC", "where": "new",
    }}))
    .await?;
    bia.done(json!({"type": "runRoutine", "id": routine}))
        .await?;
    let_browse_the_new_one(&mut bia, &mut done).await?;
    let flow = new_id();
    bia.done(json!({"type": "putFlow", "id": flow, "name": "Mensal", "steps": steps}))
        .await?;
    bia.done(
        json!({"type": "runFlow", "id": flow, "conversationId": new_id(),
        "message": written("vai")}),
    )
    .await?;
    let_browse_the_new_one(&mut bia, &mut done).await?;
    bia.done(json!({"type": "putAutomation", "automation": {
        "id": new_id(), "name": "Aviso", "event": "item_made", "steps": steps,
        "ask": "outside", "on": true,
    }}))
    .await?;
    bia.done(json!({"type": "saveItem", "item": {"kind": "task", "title": "x"}}))
        .await?;
    let_browse_the_new_one(&mut bia, &mut done).await?;
    // None of them went by the sign-ins of who made the bot.
    assert_eq!(kept_browsing(&running)?, std::slice::from_ref(&hers));

    let his = new_id();
    owner.done(create(&his, &nina, &open)).await?;
    let_browse(&mut owner, &his).await?;
    assert_eq!(kept_browsing(&running)?, [nina.clone(), hers.clone()]);
    // Both browsers are still open as the person and then the bot are removed.
    owner
        .done(json!({"type": "removePerson", "id": bia_id}))
        .await?;
    assert_eq!(kept_browsing(&running)?, std::slice::from_ref(&nina));
    owner
        .done(json!({"type": "removeAgent", "agentId": nina}))
        .await?;
    assert_eq!(kept_browsing(&running)?, Vec::<String>::new());

    // What a stop in the middle left behind goes as the program starts.
    running.server.shutdown().await;
    let folders = running.folders;
    for left in [&nina, &hers] {
        fs::create_dir(folders.root.path().join("data/browser").join(left))?;
    }
    let again = Running::over(folders, PING_EVERY).await?;
    assert_eq!(kept_browsing(&again)?, Vec::<String>::new());
    again.server.shutdown().await;
    Ok(())
}
