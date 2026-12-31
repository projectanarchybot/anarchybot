//! Signing in to a connector over HTTP: the way out, the way back and the pasted address.

use engine_lab::FakeSignIn;

use super::*;

/// The value of a header of an answer, as it came.
fn header_of(answer: &Answer, name: &str) -> Result<String> {
    let found = answer.raw_head.lines().find_map(|line| {
        let (key, value) = line.split_once(": ")?;
        key.eq_ignore_ascii_case(name).then(|| value.to_owned())
    });
    found.with_context(|| format!("no {name}"))
}

/// The host and the path of an `http` address.
fn split(address: &str) -> Result<(&str, &str)> {
    let rest = address.strip_prefix("http://").context("not http")?;
    let slash = rest.find('/').context("no path")?;
    Ok(rest.split_at(slash))
}

struct Way {
    /// Where the authorization server sends the browser back.
    back: String,
    /// What only the browser that began has.
    cookie: String,
}

impl Running {
    /// From the click of the person to the address the authorization server sends them back to.
    async fn go_and_allow(&self, tab: &mut Tab, id: &str) -> Result<Way> {
        let command = json!({"type": "signIn", "id": id});
        let mut frames = tab.done(command).await?;
        let reply = frames.pop().context("no reply")?;
        let next = &reply["signIn"];
        ensure!(next["host"] == "127.0.0.1", "{reply}");
        let path = next["path"].as_str().context("no path")?;

        // Only for who entered.
        let alone = exchange(&self.host, "GET", path, &[], b"").await?;
        ensure!(alone.status == 401, "{}", alone.status);
        let cookie = [("Cookie", self.cookie.as_str())];
        let sent = exchange(&self.host, "GET", path, &cookie, b"").await?;
        ensure!(sent.status == 303, "{}", sent.status);
        let given = header_of(&sent, "set-cookie")?;
        ensure!(
            given.contains("SameSite=Lax") && given.contains("HttpOnly"),
            "{given}"
        );
        let cookie = given.split(';').next().context("no cookie")?.to_owned();

        let address = header_of(&sent, "location")?;
        let (host, path) = split(&address)?;
        let allowed = exchange(host, "GET", path, &[], b"").await?;
        let back = header_of(&allowed, "location")?;
        Ok(Way { back, cookie })
    }
}

/// A connector the person allowed, on the way back to the server it was asked from.
struct Allowed {
    /// Listens while the test goes on, so every test has to hold it.
    _server: FakeSignIn,
    running: Running,
    tab: Tab,
    id: String,
    way: Way,
}

impl Allowed {
    async fn start() -> Result<Self> {
        let server = FakeSignIn::start().await?;
        let running = Running::start().await?;
        let mut tab = running.tab().await?;
        let id = new_id();
        let put = json!({
            "type": "putConnector", "id": id, "name": "Crm", "address": server.address(),
            "on": true,
        });
        let settings = tab.settings(put).await?;
        ensure!(settings["connectors"][0]["error"] == "signIn", "{settings}");
        let way = running.go_and_allow(&mut tab, &id).await?;
        Ok(Self {
            _server: server,
            running,
            tab,
            id,
            way,
        })
    }
}

#[tokio::test]
async fn signs_in_over_http_and_refuses_a_return_without_the_cookie_or_twice() -> Result<()> {
    let Allowed {
        _server,
        running,
        mut tab,
        way,
        ..
    } = Allowed::start().await?;
    let (_, path) = split(&way.back)?;
    let stranger = exchange(&running.host, "GET", path, &[], b"").await?;
    assert_eq!(stranger.status, 400);

    // Coming from another site, only the cookie made to come back is sent.
    let cookie = [
        ("Cookie", way.cookie.as_str()),
        ("Accept-Language", "pt-BR"),
    ];
    let done = exchange(&running.host, "GET", path, &cookie, b"").await?;
    assert_eq!(done.status, 200);
    assert!(done.body.contains("Pode fechar esta aba"), "{}", done.body);
    assert!(done.head.contains("referrer-policy: no-referrer"));
    assert!(done.head.contains("cache-control: no-store"));
    assert!(done.head.contains("default-src 'none'"));
    assert!(!done.body.contains("<script"));
    let again = exchange(&running.host, "GET", path, &cookie, b"").await?;
    assert_eq!(again.status, 400);

    let settings = tab.settings(json!({"type": "settings"})).await?;
    assert_eq!(settings["connectors"][0]["signedIn"], true);
    assert_eq!(settings["connectors"][0]["tools"], 2);
    let shown = settings.to_string();
    assert!(
        !shown.contains("access-") && !shown.contains("refresh-"),
        "{shown}"
    );
    let document = exchange(&running.host, "GET", "/oauth/client.json", &[], b"").await?;
    assert_eq!(document.status, 404);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn the_address_a_browser_stopped_at_finishes_the_sign_in() -> Result<()> {
    let Allowed {
        _server,
        running,
        mut tab,
        id,
        way,
    } = Allowed::start().await?;

    let wrong = json!({"type": "finishSignIn", "address": "http://example.com/"});
    let (_, reason) = tab.refusal(wrong).await?;
    assert_eq!(reason, "invalid");
    let pasted = json!({"type": "finishSignIn", "address": way.back});
    let settings = tab.settings(pasted).await?;
    assert_eq!(settings["connectors"][0]["signedIn"], true);
    let settings = tab.settings(json!({"type": "signOut", "id": id})).await?;
    assert_eq!(settings["connectors"][0]["error"], "signIn");
    assert_eq!(settings["connectors"][0]["signedIn"], Value::Null);
    running.server.shutdown().await;
    Ok(())
}

/// The browser of a telephone has no session: it hands the way back to the app, which began the
/// sign-in and finishes it.
#[tokio::test]
async fn a_sign_in_begun_by_the_app_is_handed_back_to_it() -> Result<()> {
    let server = FakeSignIn::start().await?;
    let running = Running::start().await?;
    let mut tab = running.tab().await?;
    let id = new_id();
    let put = json!({
        "type": "putConnector", "id": id, "name": "Crm", "address": server.address(),
        "on": true,
    });
    tab.settings(put).await?;
    let mut frames = tab.done(json!({"type": "signIn", "id": id})).await?;
    let reply = frames.pop().context("no reply")?;
    let path = format!(
        "{}&app=1",
        reply["signIn"]["path"].as_str().context("no path")?
    );
    let cookie = [("Cookie", running.cookie.as_str())];
    let sent = exchange(&running.host, "GET", &path, &cookie, b"").await?;
    ensure!(sent.status == 303, "{}", sent.status);
    let address = header_of(&sent, "location")?;
    let (host, path) = split(&address)?;
    let allowed = exchange(host, "GET", path, &[], b"").await?;
    let back = header_of(&allowed, "location")?;
    let (_, path) = split(&back)?;
    let query = path.split_once('?').context("no query")?.1;

    let handed = exchange(
        &running.host,
        "GET",
        path,
        &[("Accept-Language", "pt-BR")],
        b"",
    )
    .await?;
    assert_eq!(handed.status, 200);
    let link = format!("anarchybot://signin/return?{}", query.replace('&', "&amp;"));
    assert!(handed.body.contains(&link), "{}", handed.body);
    assert!(handed.head.contains("default-src 'none'"));
    assert!(handed.head.contains("cache-control: no-store"));
    assert!(!handed.body.contains("<script"));

    // The page took nothing: the app, which holds the session, is the one who finishes.
    let finished = json!({"type": "finishSignIn", "address": back});
    let settings = tab.settings(finished).await?;
    assert_eq!(settings["connectors"][0]["signedIn"], true);
    let again = exchange(&running.host, "GET", path, &[], b"").await?;
    assert_eq!(again.status, 400);
    running.server.shutdown().await;
    Ok(())
}
