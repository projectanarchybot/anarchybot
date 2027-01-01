//! A visit of whoever helps with the server, over a real socket: what it may, what it never
//! reads, how it ends, and the use of the server told in numbers.

use std::collections::{BTreeMap, BTreeSet};

use anarchy_server::{end_visits, use_numbers, visit_link};
use jiff::Timestamp;
use tokio::process::Command;

use super::{between::program_itself, people::TABLE, *};

/// The same file the test of the table reads.
const DECIDED: &str = include_str!("../../../server/src/visitor.json");
/// Where the routes of the server are written.
const ROUTER: &str = include_str!("../../../server/src/http.rs");

/// Each route as the router writes it, with a request for those that are closed to a visit. The
/// others are of anyone, with a secret of their own or nothing of anybody.
const ROUTES: [(&str, Option<(&str, &str)>); 71] = [
    ("ENTER", None),
    ("LIVE", None),
    (r#""/terminal/{id}""#, Some(("GET", "/terminal/a"))),
    (r#""/browser/{id}""#, Some(("GET", "/browser/a"))),
    ("EXTENSION", None),
    ("HEALTH", None),
    ("contract::PATH", None),
    ("updating::PATH", Some(("POST", "/program/update"))),
    ("updating::APP", Some(("GET", "/app/android"))),
    ("updating::APP_FILE", Some(("GET", "/app/android/apk"))),
    (
        "updating::APP_INSTALL",
        Some(("GET", "/app/android/install")),
    ),
    ("SESSION", None),
    ("FILES", Some(("POST", "/files"))),
    (r#""/files/{id}""#, Some(("GET", "/files/a"))),
    (r#""/files/{id}/pdf""#, Some(("GET", "/files/a/pdf"))),
    (
        r#""/files-of/{conversation}/{message}""#,
        Some(("GET", "/files-of/a/a")),
    ),
    (r#""/transcripts/{id}""#, Some(("GET", "/transcripts/a"))),
    (
        r#""/approvals/{id}/picture""#,
        Some(("GET", "/approvals/a/picture")),
    ),
    (
        r#""/connectors/{id}/icon""#,
        Some(("GET", "/connectors/a/icon")),
    ),
    ("DOCUMENTS", Some(("POST", "/documents"))),
    (r#""/documents/{id}""#, Some(("GET", "/documents/a"))),
    ("MAIL_FILES", Some(("GET", "/mail-files?id=a&part=1"))),
    ("MAIL_ORIGINAL", Some(("GET", "/mail-original?id=a"))),
    ("SKILL_FILES", Some(("POST", "/skill-files"))),
    ("BACKGROUND", Some(("GET", "/background"))),
    (r#""/faces/{person}""#, Some(("GET", "/faces/a?taken=1"))),
    (
        r#""/faces/group/{id}""#,
        Some(("GET", "/faces/group/a?taken=1")),
    ),
    ("UPLOADS", Some(("POST", "/uploads"))),
    (r#""/uploads/{id}""#, Some(("GET", "/uploads/a"))),
    (r#""/uploads/{id}/done""#, Some(("POST", "/uploads/a/done"))),
    ("HEAR", Some(("POST", "/hear"))),
    (r#""/noting/{id}/{number}""#, Some(("POST", "/noting/a/1"))),
    (r#""/speak/{id}""#, Some(("GET", "/speak/a"))),
    (r#""/speak/file/{id}""#, Some(("GET", "/speak/file/a"))),
    (r#""/listen/{id}""#, Some(("GET", "/listen/a"))),
    (r#""/speak/voice/{voice}""#, Some(("GET", "/speak/voice/a"))),
    (r#""/call/{id}""#, None),
    ("WHATSAPP", None),
    (r#""/feed/{file}""#, None),
    ("APPS", None),
    (r#""/p/{token}""#, None),
    (r#""/p/{token}/{ticket}/{file}""#, None),
    ("form_page::STYLE", None),
    ("form_page::SCRIPT", None),
    (r#""/f/{token}""#, None),
    ("site_window::STYLE", None),
    ("site_window::SCRIPT", None),
    (r#""/s/{token}""#, None),
    (r#""/s/{token}/{visit}""#, None),
    (r#""/s/{token}/{visit}/person""#, None),
    (
        r#""/form-preview/{project}/{flow}""#,
        Some(("GET", "/form-preview/a/a")),
    ),
    (
        r#"&format!("{EXPORT}/{{secret}}")"#,
        Some(("GET", "/export/a")),
    ),
    (
        r#"&format!("{MY_DATA}/{{secret}}")"#,
        Some(("GET", "/my-data/a")),
    ),
    ("CARRIED", Some(("POST", "/own-copy"))),
    (
        r#"&format!("{CARRIED}/{{secret}}")"#,
        Some(("GET", "/own-copy/a")),
    ),
    (r#""/figures""#, None),
    ("COPIES", None),
    (r#""/copies/{stamp}/{object}""#, None),
    // Proved by a pass of the account, and then by what that gave.
    ("relocating::HELLO", None),
    ("relocating::PARTS", None),
    ("relocating::DONE", None),
    // Proved by a pass of the account.
    ("elsewhere::GREET", None),
    ("elsewhere::AGREE", None),
    ("elsewhere::HELD", None),
    ("elsewhere::ASK", None),
    ("elsewhere::TAKE", None),
    ("elsewhere::TAKEN", None),
    ("oauth::GO", Some(("GET", "/oauth/go"))),
    ("RETURN_PATH", None),
    ("CLIENT_PATH", None),
    (r#""/oauth/openrouter/{state}""#, None),
];

/// Where a server keeps its data.
fn data(running: &Running) -> PathBuf {
    running.folders.root.path().join("data")
}

/// The path of a link for a visit of half an hour.
fn link_to(running: &Running) -> Result<String> {
    let address = format!("http://{}", running.host);
    let link = visit_link(&data(running), &address, 30)?;
    Ok(link
        .strip_prefix(&address)
        .context("another address")?
        .to_owned())
}

/// A server with its owner at a tab, who has told Nina `text` in a conversation.
async fn told(text: &str) -> Result<(Running, Tab, String)> {
    let conversation = new_id();
    let running = Running::start().await?;
    let mut owner = running.tab().await?;
    let nina = owner.new_agent("Nina").await?;
    owner.done(create(&conversation, &nina, text)).await?;
    Ok((running, owner, conversation))
}

/// Follows a new link, and returns the cookie and a tab of whoever came.
async fn visiting(running: &Running) -> Result<(String, Tab)> {
    let cookie = entered(&running.host, &link_to(running)?).await?;
    let tab = running
        .connect_as(&cookie)
        .await?
        .begun(json!({"type": "start", "open": []}))
        .await?;
    Ok((cookie, tab))
}

fn helped(workspace: &Value) -> bool {
    workspace["visit"]["until"].is_i64()
}

#[tokio::test]
async fn a_visit_reads_nothing_and_asks_only_what_was_decided() -> Result<()> {
    let (running, mut owner, conversation) = told("use bash make for Marina").await?;
    // What the bot asks to run is something of the house too.
    let asks = |it: &Value| it["requests"][0]["approval"]["command"] == "make for Marina";
    owner.workspace_where(asks).await?;
    // What the server is called is of the house, and a visit is not told.
    owner
        .done(json!({"type": "setServerName", "name": "Casa"}))
        .await?;

    let cookie = entered(&running.host, &link_to(&running)?).await?;
    let mut helper = running.connect_as(&cookie).await?;
    // What a tab says it shows is not followed.
    helper
        .say(json!({"type": "start", "open": [{"id": conversation}]}))
        .await?;
    let welcome = helper.next().await?;
    assert_eq!(welcome["me"], json!({"id": "visitor", "role": "viewer"}));
    assert!(welcome["name"].is_null(), "{welcome}");
    helper.workspace_where(helped).await?;
    assert!(helper.workspace["serverName"].is_null());
    owner.workspace_where(helped).await?;
    for empty in ["conversations", "agents", "requests", "live"] {
        assert_eq!(helper.workspace[empty], json!([]), "{empty}");
    }

    let table: BTreeMap<String, Vec<Value>> = serde_json::from_str(TABLE)?;
    let decided: BTreeMap<String, BTreeSet<String>> = serde_json::from_str(DECIDED)?;
    for command in table.values().flatten() {
        let kind = command["type"].as_str().context("no type")?;
        if decided["may"].contains(kind) {
            continue;
        }
        let (_, reason) = helper.refusal(command.clone()).await?;
        assert_eq!(reason, "role", "{command}");
    }

    let mut heard = Vec::new();
    for command in ["settings", "general", "rules", "keptServers"] {
        heard.extend(helper.done(json!({"type": command})).await?);
    }
    let heard = json!(heard).to_string();
    assert!(
        !heard.contains("Marina") && !heard.contains("use bash"),
        "{heard}"
    );
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn every_route_is_decided_and_the_private_ones_are_closed_to_a_visit() -> Result<()> {
    let written: BTreeSet<&str> = ROUTER
        .split(".route(")
        .skip(1)
        .filter_map(|rest| rest.split_once(',').map(|(path, _)| path.trim()))
        .collect();
    let decided: BTreeSet<&str> = ROUTES.iter().map(|(path, _)| *path).collect();
    assert_eq!(written, decided, "a route was not decided for a visit");

    let running = Running::start().await?;
    let (cookie, _helper) = visiting(&running).await?;
    let origin = format!("http://{}", running.host);
    let as_who = |cookie| [("Cookie", cookie), ("Origin", origin.as_str())];
    for (method, path) in ROUTES.iter().filter_map(|(_, request)| *request) {
        let closed = running
            .request(method, path, &as_who(cookie.as_str()), "")
            .await?;
        assert_eq!(closed.status, 403, "{method} {path}");
        // For who owns the server it is a route that knows who asks.
        let known = running
            .request(method, path, &as_who(running.cookie.as_str()), "")
            .await?;
        assert_ne!(known.status, 500, "{method} {path}: {}", known.body);
    }
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn anyone_of_the_house_ends_every_visit_and_so_does_the_machine() -> Result<()> {
    let running = Running::start().await?;
    let mut owner = running.tab().await?;
    let (first, mut one) = visiting(&running).await?;
    let (second, mut other) = visiting(&running).await?;
    owner.workspace_where(helped).await?;

    owner.done(json!({"type": "endVisit"})).await?;

    one.closing_code().await?;
    other.closing_code().await?;
    owner.workspace_where(|it| it["visit"].is_null()).await?;
    for cookie in [&first, &second] {
        assert_eq!(running.status(cookie).await?, 401);
    }

    // Asked beside the server, a link not followed yet goes too.
    let (cookie, mut helper) = visiting(&running).await?;
    let waiting = link_to(&running)?;
    owner.workspace_where(helped).await?;
    end_visits(&data(&running))?;
    helper.closing_code().await?;
    owner.workspace_where(|it| it["visit"].is_null()).await?;
    assert_eq!(running.status(&cookie).await?, 401);
    assert_eq!(running.get(&waiting, &[]).await?.status, 401);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_visit_ends_at_its_time_with_its_page_open() -> Result<()> {
    let running = Running::start().await?;
    let mut owner = running.tab().await?;
    let (cookie, mut helper) = visiting(&running).await?;
    owner.workspace_where(helped).await?;

    // The half hour goes by.
    let soon = Timestamp::now().as_millisecond() + 1500;
    for kept in fs::read_dir(data(&running).join("visits"))? {
        fs::write(kept?.path(), soon.to_string())?;
    }

    helper.closing_code().await?;
    assert!(Timestamp::now().as_millisecond() >= soon);
    owner.workspace_where(|it| it["visit"].is_null()).await?;
    assert_eq!(running.status(&cookie).await?, 401);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_link_is_good_once_for_a_while_and_the_visit_outlives_a_restart() -> Result<()> {
    let running = Running::start().await?;
    let address = format!("http://{}", running.host);
    for minutes in [4, 241] {
        assert!(visit_link(&data(&running), &address, minutes).is_err());
    }
    assert!(visit_link(&data(&running).join("nothing"), &address, 30).is_err());

    let link = link_to(&running)?;
    // Whoever is already in stays who they are, and spends nothing.
    let owner = running.get(&link, &[("Cookie", &running.cookie)]).await?;
    assert!(owner.status == 303 && !owner.head.contains("set-cookie"));
    let entered = running.get(&link, &[]).await?;
    assert_eq!(entered.status, 303);
    assert!(entered.head.contains("max-age=1800"), "{}", entered.head);
    assert_eq!(running.get(&link, &[]).await?.status, 401);
    assert_eq!(running.get("/enter?visit=", &[]).await?.status, 401);
    let cookie = entered.cookie()?;

    let running = running.restarted().await?;
    assert_eq!(running.status(&cookie).await?, 204);
    let mut owner = running.tab().await?;
    owner.workspace_where(helped).await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn what_a_visit_changes_is_told_apart_in_the_history() -> Result<()> {
    let running = Running::start().await?;
    let mut owner = running.tab().await?;
    let (_, mut helper) = visiting(&running).await?;
    let general = helper
        .reply_to(json!({"type": "general"}), "general")
        .await?;
    let mut pace = general["pace"].clone();
    pace.as_object_mut().context("no pace")?.remove("automatic");
    pace["atOnce"] = 2.into();

    helper
        .done(json!({"type": "setPace", "pace": pace}))
        .await?;

    let deeds = owner.reply_to(json!({"type": "deeds"}), "deeds").await?;
    // Both may be of the same millisecond, and so in either order.
    let mut kinds = BTreeSet::new();
    for deed in deeds.as_array().context("no list")? {
        assert!(deed["agentId"].is_null(), "{deed}");
        kinds.insert(deed["kind"].as_str().context("no kind")?);
    }
    assert_eq!(kinds, BTreeSet::from(["helpEntered", "helpPace"]));
    running.server.shutdown().await;
    Ok(())
}

/// What `use` prints, which has a number for today.
fn today(numbers: &str) -> Result<u64> {
    let numbers: Value = serde_json::from_str(numbers)?;
    let days = numbers["days"].as_array().context("no days")?;
    ensure!(days.len() == 35, "{} days", days.len());
    days[34]["messages"].as_u64().context("no count")
}

#[tokio::test]
async fn the_program_makes_and_ends_visits_and_counts_the_use() -> Result<()> {
    let (running, mut owner, conversation) = told("Marina pays on Friday").await?;
    owner
        .done(
            json!({"type": "send", "conversationId": conversation, "message": written("Bia too")}),
        )
        .await?;
    let data = data(&running);
    let data = data.to_str().context("not text")?;
    let program = program_itself()?;
    let run = |args: Vec<String>| {
        let mut command = Command::new(&program);
        command.args(args);
        async move {
            let done = command.output().await?;
            ensure!(done.status.success(), "{done:?}");
            anyhow::Ok(String::from_utf8(done.stdout)?)
        }
    };
    let asked = |words: &[&str]| {
        let words = words.iter().map(|word| (*word).to_owned());
        run(words
            .chain(["--data".to_owned(), data.to_owned()])
            .collect())
    };

    let printed = asked(&["link", "--visit", "5"]).await?;
    let token = printed.trim().split_once("/enter?visit=");
    let path = format!("/enter?visit={}", token.context("no link")?.1);
    let cookie = entered(&running.host, &path).await?;
    assert_eq!(running.status(&cookie).await?, 204);
    asked(&["link", "--end-visits"]).await?;
    assert_eq!(running.status(&cookie).await?, 401);

    let numbers = asked(&["use"]).await?;
    assert_eq!(today(&numbers)?, 2, "{numbers}");
    for private in ["Marina", "Bia", "Nina", &conversation] {
        assert!(!numbers.contains(private), "{private} in {numbers}");
    }

    let kept = PathBuf::from(data);
    running.server.shutdown().await;
    assert_eq!(today(&use_numbers(&kept)?)?, 2);
    assert_eq!(today(&asked(&["use"]).await?)?, 2);
    asked(&["link", "--end-visits"]).await?;
    Ok(())
}
