//! Invitations, and what each role is refused over a real socket.

use std::collections::BTreeMap;

use engine_lab::{Came, Watching};

use super::*;

/// The same file the test of the table reads.
const TABLE: &str = include_str!("../../../server/src/roles.json");

impl Running {
    /// The token of a new invitation, or of the link that `command` makes.
    async fn token(owner: &mut Tab, command: Value) -> Result<String> {
        let link = owner.reply_to(command, "link").await?;
        let token = link.as_str().and_then(|link| link.split_once("/#invite="));
        Ok(token.context("no token in the link")?.1.to_owned())
    }

    /// Accepts an invitation as the page does.
    async fn accept(&self, token: &str, name: &str, cookie: &str) -> Result<Answer> {
        let origin = format!("http://{}", self.host);
        let headers = [
            ("Origin", origin.as_str()),
            ("Content-Type", "application/json"),
            ("Cookie", cookie),
        ];
        let body = json!({"invite": token, "name": name}).to_string();
        self.request("POST", "/session", &headers, &body).await
    }

    /// Invites someone, lets them in, and returns their cookie.
    pub(super) async fn joined(&self, owner: &mut Tab, name: &str, role: &str) -> Result<String> {
        let token = Self::token(owner, invite(name, role)).await?;
        let answer = self.accept(&token, name, "").await?;
        ensure!(answer.status == 204, "did not get in: {}", answer.status);
        answer.cookie()
    }

    /// A tab of this browser, with what the server says it is.
    pub(super) async fn greeted(&self, cookie: &str) -> Result<(Tab, Value)> {
        let mut tab = self.connect_as(cookie).await?;
        tab.say(json!({"type": "start", "open": []})).await?;
        let welcome = tab.next().await?;
        ensure!(welcome["type"] == "welcome", "first came {welcome}");
        Ok((tab, welcome["me"].clone()))
    }

    /// A server with Bia taking part and a tab of theirs open.
    pub(super) async fn with_bia() -> Result<Joined> {
        let running = Self::start().await?;
        let mut owner = running.tab().await?;
        let cookie = running.joined(&mut owner, "Bia", "member").await?;
        let (bia, me) = running.greeted(&cookie).await?;
        assert_eq!(me["role"], "member");
        Ok(Joined {
            running,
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

fn invite(label: &str, role: &str) -> Value {
    json!({"type": "invite", "label": label, "role": role})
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

/// The next thing the socket of a browser says about one kind.
async fn told(watching: &mut Watching, kind: &str) -> Result<Value> {
    loop {
        if let Came::Told(told) = watching.next().await?
            && told["type"] == kind
        {
            return Ok(told);
        }
    }
}

#[tokio::test]
async fn a_viewer_only_looks_at_a_browser() -> Result<()> {
    let running = Running::start().await?;
    let mut owner = running.tab().await?;
    let (agent, conversation) = (new_id(), new_id());
    owner
        .done(create_agent(&agent, &profile("Nina", "claude")))
        .await?;
    owner.done(create(&conversation, &agent, "hello")).await?;

    let cookie = running.joined(&mut owner, "Bia", "viewer").await?;
    let mut watching = Watching::open(&running.host, &conversation, &cookie).await?;
    let acts = [
        json!({"type": "take"}),
        json!({"type": "give"}),
        json!({"type": "go", "url": "example.com"}),
        json!({"type": "back"}),
        json!({"type": "forward"}),
        json!({"type": "reload"}),
        json!({"type": "input", "input": {"type": "text", "text": "a"}}),
        json!({"type": "size", "width": 600, "height": 400, "scale": 1}),
    ];
    for act in acts {
        watching.say(act.clone()).await?;
        told(&mut watching, "refused")
            .await
            .context(act.to_string())?;
    }
    watching.say(json!({"type": "read"})).await?;
    told(&mut watching, "text").await?;

    // Who takes part takes it over, which the viewer sees.
    let cookie = running.joined(&mut owner, "Caio", "member").await?;
    let mut acting = Watching::open(&running.host, &conversation, &cookie).await?;
    acting.say(json!({"type": "take"})).await?;
    watching.state(|state| state["held"] == true).await?;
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

    while bia.next().await.is_ok() {}
    let session = running.get("/session", &[("Cookie", &cookie)]).await?;
    assert_eq!(session.status, 401);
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
