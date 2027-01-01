//! Invitations, and what each role is refused over a real socket.

use std::collections::BTreeMap;

use engine_lab::Watching;
use jiff::Timestamp;

use super::{
    browser::{asked_to_open, with_site},
    notices::{away, subscribe},
    *,
};

/// The same file the test of the table reads.
pub(super) const TABLE: &str = include_str!("../../../server/src/roles.json");

impl Running {
    /// The token of a new invitation, or of the link that `command` makes.
    pub(super) async fn token(owner: &mut Tab, command: Value) -> Result<String> {
        let link = owner.reply_to(command, "link").await?;
        let token = link.as_str().and_then(|link| link.split_once("/#invite="));
        Ok(token.context("no token in the link")?.1.to_owned())
    }

    async fn accept(&self, token: &str, name: &str, cookie: &str) -> Result<Answer> {
        accept(&self.host, token, name, cookie).await
    }

    /// Invites someone, lets them in, and returns their cookie.
    pub(super) async fn joined(&self, owner: &mut Tab, name: &str, role: &str) -> Result<String> {
        let token = Self::token(owner, invite(name, role)).await?;
        let answer = self.accept(&token, name, "").await?;
        ensure!(answer.status == 204, "did not get in: {}", answer.status);
        answer.cookie()
    }

    /// Invites Rui to see one conversation, lets them in, and returns their
    /// cookie.
    pub(super) async fn guest(&self, owner: &mut Tab, group: &str) -> Result<String> {
        let invite =
            json!({"type": "invite", "label": "Rui", "role": "guest", "conversationId": group});
        let token = Self::token(owner, invite).await?;
        self.accept(&token, "Rui", "").await?.cookie()
    }

    /// Rui, a guest of one conversation, looking at it: their cookie, their tab and what
    /// they were shown.
    pub(super) async fn guest_in(
        &self,
        owner: &mut Tab,
        group: &str,
    ) -> Result<(String, Tab, Vec<Value>)> {
        let cookie = self.guest(owner, group).await?;
        let mut rui = self.connect_as(&cookie).await?;
        rui.say(json!({"type": "start", "open": [{"id": group}]}))
            .await?;
        let seen = rui
            .until(|told| told["type"] == "conversation")
            .await
            .context("the group was not shown")?;
        Ok((cookie, rui, seen))
    }

    /// Waits for the tab of who was put out to end, and checks that their session ended.
    pub(super) async fn is_out(&self, tab: &mut Tab, cookie: &str) -> Result<()> {
        while tab.next().await.is_ok() {}
        let session = self.get("/session", &[("Cookie", cookie)]).await?;
        assert_eq!(session.status, 401);
        Ok(())
    }

    /// A tab of this browser, with what the server says it is.
    pub(super) async fn greeted(&self, cookie: &str) -> Result<(Tab, Value)> {
        let mut tab = self.connect_as(cookie).await?;
        tab.say(json!({"type": "start", "open": []})).await?;
        let welcome = tab.next().await?;
        ensure!(welcome["type"] == "welcome", "first came {welcome}");
        Ok((tab, welcome["me"].clone()))
    }

    /// Somebody taking part, with a tab open, and their id.
    pub(super) async fn member(&self, owner: &mut Tab, name: &str) -> Result<(Tab, String)> {
        let cookie = self.joined(owner, name, "member").await?;
        let (tab, me) = self.greeted(&cookie).await?;
        Ok((tab, me["id"].as_str().context("no id")?.to_owned()))
    }

    /// A server with Bia taking part and a tab of theirs open.
    pub(super) async fn with_bia() -> Result<Joined> {
        Self::start().await?.with_bia_in().await
    }

    /// Lets Bia into this server.
    async fn with_bia_in(self) -> Result<Joined> {
        let mut owner = self.tab().await?;
        let cookie = self.joined(&mut owner, "Bia", "member").await?;
        let (bia, me) = self.greeted(&cookie).await?;
        assert_eq!(me["role"], "member");
        Ok(Joined {
            running: self,
            owner,
            cookie,
            bia,
        })
    }
}

pub(super) struct Joined {
    pub(super) running: Running,
    pub(super) owner: Tab,
    /// Bia's.
    cookie: String,
    pub(super) bia: Tab,
}

/// The line of the record that says how somebody came in.
pub(super) async fn invited_line(owner: &mut Tab, who: &Value) -> Result<Value> {
    let lines = owner
        .reply_to(json!({"type": "entries"}), "entries")
        .await?;
    lines
        .as_array()
        .context("no lines")?
        .iter()
        .find(|line| line["personId"] == who["id"] && line["kind"] == "invited")
        .cloned()
        .context("coming in was not kept")
}

pub(super) fn invite(label: &str, role: &str) -> Value {
    json!({"type": "invite", "label": label, "role": role})
}

/// Accepts an invitation as the page does.
pub(super) async fn accept(host: &str, token: &str, name: &str, cookie: &str) -> Result<Answer> {
    let origin = format!("http://{host}");
    let headers = [
        ("Origin", origin.as_str()),
        ("Content-Type", "application/json"),
        ("Cookie", cookie),
    ];
    let body = json!({"invite": token, "name": name}).to_string();
    exchange(host, "POST", "/session", &headers, body.as_bytes()).await
}

/// The id a person has in what the owner is told.
pub(super) async fn person(owner: &mut Tab, name: &str) -> Result<Value> {
    let people = owner.reply_to(json!({"type": "people"}), "people").await?;
    let found = people["people"]
        .as_array()
        .and_then(|all| all.iter().find(|one| one["name"] == name));
    Ok(found.context("no such person")?["id"].clone())
}

#[tokio::test]
async fn each_role_is_refused_what_is_not_its_own() -> Result<()> {
    let running = Running::start().await?;
    let mut owner = running.tab().await?;
    let table: BTreeMap<String, Vec<Value>> = serde_json::from_str(TABLE)?;
    let refused = [
        ("viewer", vec!["member", "admin", "owner"]),
        ("member", vec!["admin", "owner"]),
        ("admin", vec!["owner"]),
    ];

    for (role, above) in refused {
        let cookie = running.joined(&mut owner, role, role).await?;
        let (mut tab, me) = running.greeted(&cookie).await?;
        assert_eq!(me["role"], role);
        for command in above.iter().filter_map(|level| table.get(*level)).flatten() {
            let (_, reason) = tab.refusal(command.clone()).await?;
            assert_eq!(reason, "role", "{role} {command}");
        }
    }
    running.server.shutdown().await;
    Ok(())
}

/// All a guest may ask, which the rule of sight holds to their group.
const OF_GUESTS: [&str; 9] = [
    "start",
    "open",
    "older",
    "send",
    "typing",
    "watching",
    "reportAnswer",
    "reportsOnward",
    "eraseAccount",
];

#[tokio::test]
async fn a_guest_has_one_group_and_nothing_of_the_work_in_it() -> Result<()> {
    let (running, mut owner, nina) = with_nina().await?;
    let (group, other) = (new_id(), new_id());
    owner.done(create(&other, &nina, "hello")).await?;
    owner.done(create(&group, &nina, "use bash make")).await?;
    let asks = |it: &Value| it["requests"][0]["approval"]["command"] == "make";
    let workspace = owner.workspace_where(asks).await?;
    let request = workspace["requests"][0]["approval"]["id"].clone();

    let (cookie, mut rui, seen) = running.guest_in(&mut owner, &group).await?;
    let workspace = seen
        .iter()
        .find(|told| told["type"] == "workspace")
        .context("no workspace")?;
    let workspace = &workspace["workspace"];
    let ids: Vec<_> = workspace["conversations"]
        .as_array()
        .context("no list")?
        .iter()
        .map(|one| &one["id"])
        .collect();
    assert_eq!(ids, [&json!(group)]);
    assert_eq!(workspace["requests"], json!([]));
    let shown = &seen.last().context("nothing")?["conversation"];
    assert_eq!(shown["messages"][0]["text"], "use bash make");
    assert_eq!(shown["messages"][1]["steps"], Value::Null, "{shown}");
    assert_eq!(shown["messages"][1]["approval"], Value::Null, "{shown}");
    let waiting = &shown["activities"][0];
    assert_eq!(waiting["state"], "waiting", "{shown}");
    assert_eq!(waiting["approval"]["target"], "", "{shown}");

    let (_, reason) = rui
        .refusal(json!({"type": "open", "conversationId": other}))
        .await?;
    assert_eq!(reason, "missing");
    let table: BTreeMap<String, Vec<Value>> = serde_json::from_str(TABLE)?;
    let refused = |command: &&Value| !OF_GUESTS.iter().any(|one| command["type"] == *one);
    for command in table.values().flatten().filter(refused) {
        let (_, reason) = rui.refusal(command.clone()).await?;
        assert_eq!(reason, "role", "{command}");
    }
    let picture = format!("/approvals/{}/picture", request.as_str().context("no id")?);
    // Nor is their own group downloaded.
    let transcript = format!("/transcripts/{group}");
    for path in [picture, transcript] {
        let answer = running.get(&path, &[("cookie", &cookie)]).await?;
        assert_eq!(answer.status, 403, "{path}");
    }
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_viewer_does_not_reach_a_browser_and_a_member_takes_it_over() -> Result<()> {
    let running = Running::start().await?;
    let mut owner = running.tab().await?;
    let (agent, conversation) = (new_id(), new_id());
    owner
        .done(create_agent(&agent, &profile("Nina", "claude")))
        .await?;
    owner.done(create(&conversation, &agent, "hello")).await?;

    let cookie = running.joined(&mut owner, "Bia", "viewer").await?;
    let refused = Watching::open(&running.host, &running.host, &conversation, &cookie).await;
    assert!(refused.is_err(), "a viewer got into the browser");

    let cookie = running.joined(&mut owner, "Caio", "member").await?;
    let mut acting = Watching::open(&running.host, &running.host, &conversation, &cookie).await?;
    acting.say(json!({"type": "take"})).await?;
    acting.state(|state| state["held"] == true).await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn an_invitation_lets_one_person_in() -> Result<()> {
    let running = Running::start().await?;
    let mut owner = running.tab().await?;
    for round in 0..ROUNDS {
        let token = Running::token(&mut owner, invite("bia", "member")).await?;
        // Whoever is already in stays who they are, and spends nothing.
        let own = running.accept(&token, "Ana", &running.cookie).await?;
        assert_eq!(own.status, 409);

        let (first, second) = tokio::join!(
            running.accept(&token, "Bia", ""),
            running.accept(&token, "Caio", ""),
        );

        let mut statuses = [first?.status, second?.status];
        statuses.sort_unstable();
        assert_eq!(statuses, [204, 401], "round {round}");
    }
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn another_link_ends_the_older_one() -> Result<()> {
    let running = Running::start().await?;
    let mut owner = running.tab().await?;
    let older = Running::token(&mut owner, invite("bia", "viewer")).await?;
    let people = owner.reply_to(json!({"type": "people"}), "people").await?;
    let id = people["invitations"][0]["id"].clone();

    let newer = Running::token(&mut owner, json!({"type": "inviteLink", "id": id})).await?;

    assert_eq!(running.accept(&older, "Bia", "").await?.status, 401);
    assert_eq!(running.accept(&newer, "Bia", "").await?.status, 204);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_change_of_role_reaches_the_open_tab() -> Result<()> {
    let Joined {
        running,
        mut owner,
        cookie,
        mut bia,
    } = Running::with_bia().await?;

    let id = person(&mut owner, "Bia").await?;
    owner
        .done(json!({"type": "setRole", "id": id, "role": "viewer"}))
        .await?;

    // The frames of the greeting may still be on their way.
    while bia.next().await.is_ok() {}
    let (_, me) = running.greeted(&cookie).await?;
    assert_eq!(me["role"], "viewer");
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_role_that_does_not_answer_writes_in_no_request() -> Result<()> {
    let Joined {
        running,
        mut owner,
        cookie,
        ..
    } = Running::with_bia().await?;
    let id = person(&mut owner, "Bia").await?;
    let role = new_id();
    let named = json!({"id": role, "name": "Filhos", "role": "member", "answers": false});
    owner
        .done(json!({"type": "putRole", "named": named}))
        .await?;
    owner
        .done(json!({"type": "setRole", "id": id, "role": "member", "roleId": role}))
        .await?;

    let (mut bia, _) = running.greeted(&cookie).await?;
    let pay = json!({"type": "writePayment", "approvalId": "a", "code": "123"});
    assert_eq!(bia.refusal(pay).await?.1, "role");
    let sign_in = json!({
        "type": "writeSignIn", "approvalId": "a", "user": "a", "password": "a", "keep": false
    });
    assert_eq!(bia.refusal(sign_in).await?.1, "role");
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_removed_person_does_not_come_back() -> Result<()> {
    let Joined {
        running,
        mut owner,
        cookie,
        mut bia,
    } = Running::with_bia().await?;
    let origin = format!("http://{}", running.host);
    // The terminal is the owner's alone, even before the removal.
    let line = running.line_request("any", &cookie, &origin)?;
    assert!(connect_async(line).await.is_err());

    let id = person(&mut owner, "Bia").await?;
    owner
        .done(json!({"type": "removePerson", "id": id}))
        .await?;

    running.is_out(&mut bia, &cookie).await?;
    assert!(running.connect_as(&cookie).await.is_err());
    let line = running.line_request("any", &cookie, &origin)?;
    assert!(connect_async(line).await.is_err());
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn what_an_agent_may_spend_is_the_owners_to_say() -> Result<()> {
    let Joined {
        running,
        mut owner,
        mut bia,
        ..
    } = Running::with_bia().await?;
    let mut spending = profile("Gil", "claude");
    spending["limitUsd"] = json!(5);

    let create = create_agent(&new_id(), &spending);
    assert_eq!(bia.refusal(create.clone()).await?.1, "role");

    owner.done(create).await?;
    running.server.shutdown().await;
    Ok(())
}

/// The kinds whose `id` is of a memory page, of a folder or of a routine.
const OF_A_PAGE: [&str; 4] = [
    "memoryPage",
    "memoryVersions",
    "removeMemoryPage",
    "restoreMemoryVersion",
];
const OF_A_ROUTINE: [&str; 3] = ["removeRoutine", "runRoutine", "newCallAddress"];

/// These make the thing whose id they carry, so another's is refused: no id can be taken.
const MAKING: [&str; 7] = [
    "create",
    "separate",
    "createAgent",
    "acceptBots",
    "startAssistant",
    "runFlow",
    "testAutomation",
];

struct Things {
    conversation: String,
    bot: String,
    page: String,
    folder: String,
    routine: String,
}

/// `written` naming these things, or `None` when it names none of them.
fn naming(written: &Value, of: &Things) -> Option<Value> {
    fn swap(value: &mut Value, of: &Things) -> bool {
        let mut found = false;
        match value {
            Value::Object(fields) => {
                for (name, value) in fields.iter_mut() {
                    let with = match name.as_str() {
                        "conversationId" => json!(of.conversation),
                        "agentId" => json!(of.bot),
                        "agentIds" => json!([of.bot]),
                        "folderId" => json!(of.folder),
                        _ => {
                            found |= swap(value, of);
                            continue;
                        }
                    };
                    // What names nothing goes on naming nothing.
                    if !value.is_null() {
                        *value = with;
                        found = true;
                    }
                }
            }
            Value::Array(values) => {
                for value in values {
                    found |= swap(value, of);
                }
            }
            _ => {}
        }
        found
    }

    let mut command = written.clone();
    let mut found = swap(&mut command, of);
    let kind = written["type"].as_str()?;
    let id = match kind {
        kind if OF_A_PAGE.contains(&kind) => Some(&of.page),
        kind if OF_A_ROUTINE.contains(&kind) => Some(&of.routine),
        "removeFolder" => Some(&of.folder),
        _ => None,
    };
    if let Some(id) = id {
        command["id"] = json!(id);
        found = true;
    }
    found.then_some(command)
}

/// How a command was answered, leaving out what differs from one request to another.
async fn answer_to(tab: &mut Tab, command: Value) -> Result<(Value, Value)> {
    let frames = tab.answered(command).await?;
    let reply = frames.last().context("no reply")?;
    Ok((reply["type"].clone(), reply["reason"].clone()))
}

#[tokio::test]
async fn what_is_of_another_answers_as_what_does_not_exist() -> Result<()> {
    let Joined {
        running,
        mut owner,
        mut bia,
        ..
    } = Running::with_bia().await?;
    let hers = Things {
        conversation: new_id(),
        bot: bia.new_agent("Dora").await?,
        page: new_id(),
        folder: new_id(),
        routine: new_id(),
    };
    bia.done(create(&hers.conversation, &hers.bot, "hello"))
        .await?;
    let table: BTreeMap<String, Vec<Value>> = serde_json::from_str(TABLE)?;
    let written = |kind: &str| {
        let mut all = table.values().flatten();
        all.find(|command| command["type"] == kind)
            .cloned()
            .with_context(|| format!("no {kind} in the table"))
    };
    let mut page = written("putMemoryPage")?;
    page["page"]["id"] = json!(hers.page);
    bia.done(page).await?;
    let mut folder = written("putFolder")?;
    folder["id"] = json!(hers.folder);
    folder["projectId"] = owner.workspace["project"]["id"].clone();
    bia.done(folder).await?;

    let caio = running.joined(&mut owner, "Caio", "member").await?;
    let (mut caio, _) = running.greeted(&caio).await?;
    let viewer = running.joined(&mut owner, "Eva", "viewer").await?;
    let (mut viewer, _) = running.greeted(&viewer).await?;

    let mut asked = 0;
    for command in table.values().flatten() {
        let kind = command["type"].as_str().context("no type")?;
        let nothing = Things {
            conversation: new_id(),
            bot: new_id(),
            page: new_id(),
            folder: new_id(),
            routine: new_id(),
        };
        let pair = naming(command, &hers).zip(naming(command, &nothing));
        let Some((of_hers, of_nothing)) = pair else {
            continue;
        };
        if MAKING.contains(&kind) {
            continue;
        }
        for tab in [&mut owner, &mut caio, &mut viewer] {
            let answer = answer_to(tab, of_hers.clone()).await?;
            assert_eq!(answer, answer_to(tab, of_nothing.clone()).await?, "{kind}");
        }
        asked += 1;
    }
    assert!(asked > 40, "only {asked} commands name something");
    // And hers is still there for her.
    bia.done(json!({"type": "open", "conversationId": hers.conversation}))
        .await?;
    running.server.shutdown().await;
    Ok(())
}

/// Leaves a bot to who created it.
pub(super) fn restrict(bot: &str) -> Value {
    json!({"type": "setBotPeople", "agentId": bot, "audience": "mine", "people": []})
}

/// Allows the one time a bot asks to open a site in this conversation, and waits for it to be done.
pub(super) async fn let_browse(tab: &mut Tab, conversation: &str) -> Result<()> {
    let of_it = |request: &&Value| {
        request["conversationId"] == conversation && request["approval"]["kind"] == "web"
    };
    let asked = |it: &Value| {
        let requests = it["requests"].as_array();
        requests.into_iter().flatten().find(of_it).cloned()
    };
    let mut came = Vec::new();
    let request = loop {
        if let Some(request) = asked(&tab.workspace) {
            break request;
        }
        let frame = tab.next().await;
        let frame = frame.with_context(|| format!("nothing asked to open: {came:?}"))?;
        ensure!(
            frame["activities"][0]["state"] != "done",
            "it did not ask: {came:?} {frame}"
        );
        if frame["type"] != "workspace" {
            came.push(frame);
        }
    };
    let id = request["approval"]["id"].clone();
    tab.done(json!({"type": "answer", "approvalId": id, "answer": "once"}))
        .await
        .context("not answered")?;
    tab.until(|told| told["activities"][0]["state"] == "done")
        .await
        .context("never opened")?;
    Ok(())
}

#[tokio::test]
async fn each_person_of_a_shared_bot_browses_apart() -> Result<()> {
    // The page tells whether this browser had been there before.
    let page = "<title>Orders</title><script>\
        document.title = localStorage.seen ? 'Again' : 'First'; localStorage.seen = 1</script>";
    let (running, _site, url) = with_site(page).await?;
    let Joined {
        running,
        mut owner,
        cookie,
        mut bia,
    } = running.with_bia_in().await?;
    let (nina, his, _) = asked_to_open(&mut owner, &url).await?;
    let_browse(&mut owner, &his).await.context("the owner")?;
    let mut of_owner = Watching::open(&running.host, &running.host, &his, &running.cookie).await?;
    of_owner.state(|state| state["title"] == "First").await?;

    // The same conversation, seen by Bia, has no page of the owner, nor a way to take it over.
    let mut beside = Watching::open(&running.host, &running.host, &his, &cookie).await?;
    let state = beside.state(|_| true).await?;
    assert_eq!((&state["open"], &state["url"]), (&json!(false), &json!("")));
    beside.say(json!({"type": "take"})).await?;
    beside.told("refused").await?;

    // Bia's browser never was there, and what Bia does is out of the owner's sight.
    let hers = new_id();
    let open = format!("tool browser_open {}", json!({"url": url}));
    bia.done(create(&hers, &nina, &open)).await?;
    let_browse(&mut bia, &hers).await.context("Bia")?;
    let mut of_bia = Watching::open(&running.host, &running.host, &hers, &cookie).await?;
    let state = of_bia.state(|state| state["title"] == "First").await?;
    assert_eq!(state["agentId"], json!(nina));
    let peeking = Watching::open(&running.host, &running.host, &hers, &running.cookie).await;
    assert!(peeking.is_err());

    // Without the bot, Bia's browser closes at once.
    owner.done(restrict(&nina)).await.context("restricting")?;
    of_bia.state(|state| state["open"] == false).await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn an_automation_stops_when_its_person_loses_the_bot() -> Result<()> {
    let (fake, team) = away().await?;
    let (running, mut owner, nina) = (team.running, team.tab, team.nina);
    let (mut bia, _) = running.member(&mut owner, "Bia").await?;
    let automation = json!({
        "id": new_id(), "name": "Aviso", "event": "item_made",
        "steps": [{"agentId": nina, "task": "echo ok", "wait": false}],
        "ask": "outside", "on": true
    });
    bia.done(json!({"type": "putAutomation", "automation": automation}))
        .await?;
    owner.done(restrict(&nina)).await?;

    let item = json!({"kind": "task", "title": "x"});
    bia.done(subscribe(&fake.endpoint("bia"))).await?;
    bia.done(json!({"type": "saveItem", "item": item})).await?;

    let stopped = async {
        loop {
            let ask = json!({"type": "automations"});
            let kept = bia.reply_to(ask, "automations").await?;
            if kept["list"][0]["off"] == "access" {
                return anyhow::Ok(());
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    timeout(PATIENCE, stopped).await??;
    // And who made it is told.
    fake.first_push("bia").await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn saving_a_list_of_bots_keeps_the_ones_out_of_sight() -> Result<()> {
    let Joined {
        running,
        mut owner,
        mut bia,
        ..
    } = Running::with_bia().await?;
    let nina = owner.new_agent("Nina").await?;
    let dora = bia.new_agent("Dora").await?;
    let id = new_id();
    let skill = |bots: &[&str], version: &Value| {
        let skill = json!({
            "id": id, "name": "Receitas", "about": "a", "text": "x", "icon": "book",
            "color": "blue", "version": version, "agentIds": bots
        });
        json!({"type": "putSkill", "skill": skill})
    };
    let hers = skill(&[&dora, &nina], &json!(0));
    let saved = bia.reply_to(hers, "skill").await?;
    let bots_of = async |tab: &mut Tab| {
        let kept = tab.reply_to(json!({"type": "skills"}), "skills").await?;
        let found = kept["skills"]
            .as_array()
            .and_then(|all| all.iter().find(|one| one["id"] == id.as_str()));
        let bots = &found.context("no such skill")?["agentIds"];
        anyhow::Ok(bots.as_array().context("no bots")?.clone())
    };

    // The owner does not see Dora, and saving what the owner sees does not take it away.
    assert_eq!(bots_of(&mut owner).await?, [json!(nina)]);
    owner.done(skill(&[&nina], &saved["version"])).await?;

    let kept = bots_of(&mut bia).await?;
    assert!(kept.contains(&json!(dora)) && kept.contains(&json!(nina)));
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn who_does_not_take_care_sees_only_what_they_spent() -> Result<()> {
    let Joined {
        running,
        mut owner,
        mut bia,
        ..
    } = Running::with_bia().await?;
    let nina = owner.new_agent("Nina").await?;
    let mut view = View::default();
    let (his, hers) = (new_id(), new_id());
    owner
        .converse(&his, &mut view, create(&his, &nina, "echo ok"), 2)
        .await?;
    let mut view = View::default();
    bia.converse(&hers, &mut view, create(&hers, &nina, "echo ok"), 2)
        .await?;

    let month: String = Timestamp::now().to_string().chars().take(7).collect();
    let ask = json!({"type": "usage", "month": month, "offset": 0});
    let turns = async |tab: &mut Tab| {
        let usage = tab.reply_to(ask.clone(), "usage").await?;
        let bots = usage["agents"].as_array().context("no bots")?;
        anyhow::Ok(
            bots.iter()
                .filter_map(|bot| bot["turns"].as_u64())
                .sum::<u64>(),
        )
    };
    // A turn is counted when it ends, a little after its answer is whole.
    let counted = async {
        while turns(&mut owner).await? < 2 {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        anyhow::Ok(())
    };
    timeout(PATIENCE, counted).await??;
    assert_eq!(turns(&mut bia).await?, 1);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_side_conversation_stays_of_whom_it_left() -> Result<()> {
    let Joined {
        running,
        mut owner,
        mut bia,
        ..
    } = Running::with_bia().await?;
    let nina = owner.new_agent("Nina").await?;
    let (hers, aside) = (new_id(), new_id());
    let mut view = View::default();
    bia.converse(&hers, &mut view, create(&hers, &nina, "echo ok"), 2)
        .await?;
    let answer = view.messages[1].0.clone();

    bia.done(json!({
        "type": "takeAside", "conversationId": hers, "messageId": answer,
        "newConversationId": aside
    }))
    .await?;

    let open = |id: &str| json!({"type": "open", "conversationId": id});
    let nothing = answer_to(&mut owner, open(&new_id())).await?;
    assert_eq!(answer_to(&mut owner, open(&aside)).await?, nothing);
    bia.done(open(&aside)).await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn two_people_do_not_see_the_servers_of_one_another() -> Result<()> {
    let Joined {
        running,
        mut owner,
        mut bia,
        ..
    } = Running::with_bia().await?;
    let keep = |name: &str, id: Option<&Value>| json!({"type": "keepServer", "id": id, "name": name, "address": "loja.exemplo.com"});
    let kept = json!({"type": "keptServers"});
    owner.done(keep("Loja", None)).await?;
    let of_owner = owner.reply_to(kept.clone(), "keptServers").await?;
    assert_eq!(of_owner[0]["name"], "Loja", "{of_owner}");
    assert_eq!(bia.reply_to(kept.clone(), "keptServers").await?, json!([]));

    // Nor does one rename or remove what is of the other, knowing its id.
    let id = &of_owner[0]["id"];
    bia.refused(keep("Minha", Some(id))).await?;
    let forget = json!({"type": "forgetServer", "id": id});
    answer_to(&mut bia, forget).await?;
    assert_eq!(owner.reply_to(kept, "keptServers").await?, of_owner);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_link_that_asks_shows_nothing_of_the_house_until_a_yes() -> Result<()> {
    let running = Running::start().await?;
    let mut owner = running.tab().await?;
    let mut asking = invite("Carla", "member");
    asking["asks"] = json!(true);
    let token = Running::token(&mut owner, asking).await?;

    let answer = running.accept(&token, "Carla", "").await?;
    assert_eq!(answer.status, 202);
    let cookie = answer.cookie()?;
    let session = running.get("/session", &[("Cookie", &cookie)]).await?;
    assert_eq!(session.status, 202);
    assert!(running.connect_as(&cookie).await.is_err(), "nothing to see");

    let people = owner.reply_to(json!({"type": "people"}), "people").await?;
    let request = people["requests"][0]["id"].clone();
    assert_eq!(people["requests"][0]["name"], "Carla");
    owner
        .done(json!({"type": "answerJoin", "id": request, "yes": true}))
        .await?;

    let session = running.get("/session", &[("Cookie", &cookie)]).await?;
    assert_eq!(session.status, 204);
    let (_tab, me) = running.greeted(&cookie).await?;
    assert_eq!(me["role"], "member");
    // It is in the record as any other who came by a link, and can be sent away from there.
    let came = invited_line(&mut owner, &me).await?;
    assert_eq!(came["open"], true);
    running.server.shutdown().await;
    Ok(())
}
