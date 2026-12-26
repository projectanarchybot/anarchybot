//! Routines over the socket, and the calls that outside services make to their addresses.

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

use super::*;

const NOBODY: &str = "00000000-0000-4000-8000-000000000000";

pub(super) fn put(id: &str, agent: &str, on: bool) -> Value {
    json!({"type": "putRoutine", "routine": {
        "id": id, "name": "Avisos", "agentId": agent, "task": "echo Chegou.", "on": on,
        "when": {"kind": "call"}, "zone": "America/Sao_Paulo", "where": "same",
    }})
}

impl Tab {
    pub(super) async fn routines(&mut self) -> Result<Value> {
        let frames = self.done(json!({"type": "routines"})).await?;
        Ok(frames.last().context("no reply")?["routines"]["list"].clone())
    }

    /// Waits for the only routine to have run so many times, the last one to the end.
    pub(super) async fn ran(&mut self, times: usize) -> Result<()> {
        timeout(PATIENCE, async {
            loop {
                let list = self.routines().await?;
                let runs = list[0]["runs"].as_array().context("no runs")?;
                ensure!(runs.len() <= times, "ran too often: {list}");
                if runs.len() == times && runs[0]["status"] == "done" {
                    return Ok(());
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await?
    }
}

pub(super) fn signature(secret: &str, body: &str) -> Result<String> {
    let mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes())?;
    let bytes = mac.chain_update(body).finalize().into_bytes();
    Ok(bytes.iter().fold("sha256=".to_owned(), |text, byte| {
        format!("{text}{byte:02x}")
    }))
}

#[tokio::test]
async fn an_outside_service_runs_a_routine_by_its_address() -> Result<()> {
    let Team {
        running,
        mut tab,
        nina,
    } = Team::start().await?;
    let id = new_id();
    tab.done(put(&id, &nina, true)).await?;
    let frames = tab
        .done(json!({"type": "newCallAddress", "id": id}))
        .await?;
    let address = &frames.last().context("no reply")?["callAddress"];
    let url = address["url"].as_str().context("no address")?;
    let secret = address["secret"].as_str().context("no secret")?;
    let path = format!("/call/{id}");
    ensure!(url.ends_with(&path), "another address: {url}");
    let bearer = format!("Bearer {secret}");
    let known = ("Authorization", bearer.as_str());
    let call = async |path: &str, headers: &[(&str, &str)], body: &str| {
        running.request("POST", path, headers, body).await
    };

    // A wrong secret and an address that does not exist are not told apart.
    let guess = ("Authorization", "Bearer guess");
    let wrong = call(&path, &[guess], "oi").await?;
    let unknown = call(&format!("/call/{NOBODY}"), &[known], "oi").await?;
    assert_eq!((wrong.status, &wrong.body), (401, &unknown.body));
    assert_eq!(unknown.status, 401);
    assert_eq!(call(&path, &[], "oi").await?.status, 401);
    let large = call(&path, &[known, ("Content-Length", "70000")], "").await?;
    assert_eq!(large.status, 413);

    let once = [known, ("Idempotency-Key", "entrega-1")];
    assert_eq!(call(&path, &once, "oi").await?.status, 202);
    tab.ran(1).await?;
    assert_eq!(call(&path, &once, "oi").await?.status, 202);
    tab.ran(1).await?;
    let signed = signature(secret, "assinado")?;
    let headers = [("X-Hub-Signature-256", signed.as_str())];
    assert_eq!(call(&path, &headers, "assinado").await?.status, 202);
    tab.ran(2).await?;
    assert_eq!(call(&path, &headers, "trocado").await?.status, 401);

    tab.done(put(&id, &nina, false)).await?;
    assert_eq!(call(&path, &[known], "oi").await?.status, 409);
    tab.done(json!({"type": "removeRoutine", "id": id})).await?;
    assert_eq!(tab.routines().await?, json!([]));
    assert_eq!(call(&path, &[known], "oi").await?.status, 401);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn an_address_called_too_often_is_told_to_wait() -> Result<()> {
    let running = Running::start().await?;
    let path = format!("/call/{NOBODY}");

    for _ in 0..30 {
        let answer = running.request("POST", &path, &[], "").await?;
        assert_eq!(answer.status, 401);
    }
    let answer = running.request("POST", &path, &[], "").await?;

    assert_eq!(answer.status, 429);
    assert!(answer.head.contains("retry-after: "), "{}", answer.head);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_phone_subscribes_with_the_secret_of_its_address_alone() -> Result<()> {
    let Team {
        running, mut tab, ..
    } = Team::start().await?;
    let thing = json!({"kind": "task", "title": "Pagar a luz", "date": "2099-01-05"});
    tab.done(json!({"type": "saveItem", "item": thing})).await?;
    let frames = tab.done(json!({"type": "newCalendarFeed"})).await?;
    let url = frames.last().context("no reply")?["calendarAddress"]
        .as_str()
        .context("no address")?
        .to_owned();
    let path = &url[url.find("/feed/").context("another address")?..];

    let served = running.request("GET", path, &[], "").await?;
    assert_eq!(served.status, 200);
    assert!(served.head.contains("text/calendar"), "{}", served.head);
    let unknown = running.request("GET", "/feed/guess.ics", &[], "").await?;
    assert_eq!(unknown.status, 404);
    tab.done(json!({"type": "endCalendarFeed"})).await?;
    assert_eq!(running.request("GET", path, &[], "").await?.status, 404);
    for _ in 0..30 {
        running.request("GET", "/feed/again.ics", &[], "").await?;
    }
    let often = running.request("GET", "/feed/again.ics", &[], "").await?;
    assert_eq!(often.status, 429);
    running.server.shutdown().await;
    Ok(())
}

/// One change to the folders of routines of who asks.
fn arrange(change: Value) -> Value {
    json!({"type": "routineFolders", "change": change})
}

/// The folders told with the routines, to the one asking.
async fn folders(tab: &mut Tab) -> Result<Value> {
    let frames = tab.done(json!({"type": "routines"})).await?;
    Ok(frames.last().context("no reply")?["routines"]["folders"].clone())
}

#[tokio::test]
async fn folders_are_seen_and_changed_only_by_who_made_them() -> Result<()> {
    let (running, mut owner, nina) = with_nina().await?;
    let (mut bia, _) = running.member(&mut owner, "Bia").await?;
    let (routine, folder, group) = (new_id(), new_id(), new_id());
    owner.done(put(&routine, &nina, true)).await?;
    let save = |name: &str| arrange(json!({"do": "save", "id": folder, "name": name}));
    let file = |into: Value| arrange(json!({"do": "file", "item": routine, "folder": into}));
    owner.done(save("Casa")).await?;
    owner.done(file(json!(folder))).await?;
    let mine = json!([{"id": folder, "name": "Casa", "items": [routine]}]);
    assert_eq!(folders(&mut owner).await?, mine);

    assert_eq!(folders(&mut bia).await?, Value::Null);
    // With the very id of it, nothing of the other changes and nothing of it is told.
    bia.done(save("Outra")).await?;
    bia.done(file(json!(folder))).await?;
    bia.done(file(Value::Null)).await?;
    bia.done(arrange(json!({"do": "move", "id": folder})))
        .await?;
    bia.done(arrange(json!({"do": "remove", "id": folder})))
        .await?;
    assert_eq!(folders(&mut bia).await?, Value::Null);
    assert_eq!(folders(&mut owner).await?, mine);

    owner.done(create(&group, &nina, "hello")).await?;
    let (_, mut rui, _) = running.guest_in(&mut owner, &group).await?;
    rui.refused(save("De fora")).await?;
    rui.refused(file(json!(folder))).await?;
    rui.refused(json!({"type": "routines"})).await?;
    assert_eq!(folders(&mut owner).await?, mine);
    Ok(())
}
