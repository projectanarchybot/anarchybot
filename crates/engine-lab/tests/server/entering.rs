//! Entering with the code, and the sessions that follow.

use std::time::SystemTime;

use super::*;

const AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) Gecko/20100101 Firefox/140.0";

impl Running {
    /// Types a code as the screen does, with some headers changed.
    async fn type_code(&self, code: &str, changed: &[(&str, &str)]) -> Result<Answer> {
        let origin = format!("http://{}", self.host);
        let mut headers = vec![
            ("Origin", origin.as_str()),
            ("Content-Type", "application/json"),
            ("User-Agent", AGENT),
        ];
        for (name, value) in changed {
            headers.retain(|(known, _)| known != name);
            if !value.is_empty() {
                headers.push((name, value));
            }
        }
        let body = json!({"code": code}).to_string();
        self.request("POST", "/session", &headers, &body).await
    }

    /// Another browser, entered with the code.
    pub(super) async fn another_browser(&self) -> Result<String> {
        let answer = self.type_code(&self.server.code(), &[]).await?;
        ensure!(answer.status == 204, "did not get in: {}", answer.status);
        answer.cookie()
    }

    /// Follows a link of the server, which is to let a browser in.
    pub(super) async fn opens(&self, link: &str) -> Result<()> {
        let entered = self.get(link, &[]).await?;
        ensure!(entered.status == 303, "{link}: {}", entered.status);
        assert_eq!(self.status(&entered.cookie()?).await?, 204);
        Ok(())
    }

    pub(super) async fn status(&self, cookie: &str) -> Result<u16> {
        Ok(self.get("/session", &[("Cookie", cookie)]).await?.status)
    }
}

/// A code that is not the right one.
fn wrong(code: &str) -> &'static str {
    if code == "000000" { "000001" } else { "000000" }
}

#[tokio::test]
async fn the_code_lets_a_browser_in() -> Result<()> {
    let running = Running::start().await?;
    let code = running.server.code();
    assert!(code.len() == 6 && code.bytes().all(|byte| byte.is_ascii_digit()));

    let answer = running.type_code(&code, &[]).await?;

    assert_eq!(answer.status, 204);
    for attribute in ["httponly", "samesite=strict", "path=/"] {
        assert!(answer.head.contains(attribute), "{}", answer.head);
    }
    let cookie = answer.cookie()?;
    assert_ne!(cookie, running.cookie);
    assert_eq!(running.status(&cookie).await?, 204);
    let tab = running.connect_as(&cookie).await?;
    tab.begun(json!({"type": "start", "open": []})).await?;
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_code_is_only_taken_from_the_page_of_the_server() -> Result<()> {
    let running = Running::start().await?;
    let code = running.server.code();
    let long = "1".repeat(2000);

    for (changed, status) in [
        (("Origin", ""), 403),
        (("Origin", "http://evil.example"), 403),
        (("Origin", "http://127.0.0.1:1"), 403),
        (("Host", "evil.example"), 403),
        (("Content-Type", ""), 415),
        (("Content-Type", "text/plain"), 415),
        (("Content-Type", "application/x-www-form-urlencoded"), 415),
    ] {
        let answer = running.type_code(&code, &[changed]).await?;
        assert_eq!(answer.status, status, "{changed:?}");
        assert!(!answer.head.contains("set-cookie"), "{changed:?}");
    }
    assert_eq!(running.type_code(&long, &[]).await?.status, 413);
    let origin = format!("http://{}", running.host);
    let headers = [
        ("Origin", origin.as_str()),
        ("Content-Type", "application/json"),
    ];
    let nonsense = running.request("POST", "/session", &headers, "no").await?;
    assert_eq!(nonsense.status, 400);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn guessing_the_code_makes_everyone_wait() -> Result<()> {
    let running = Running::start().await?;
    let code = running.server.code();
    for _ in 0..5 {
        assert_eq!(running.type_code(wrong(&code), &[]).await?.status, 401);
    }

    let answer = running.type_code(&code, &[]).await?;

    assert_eq!(answer.status, 429);
    assert!(answer.head.contains("retry-after: 30"), "{}", answer.head);
    // Who has the link is not guessing.
    assert_eq!(running.get(&running.enter, &[]).await?.status, 303);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_new_code_ends_the_old_one() -> Result<()> {
    let running = Running::start().await?;
    let mut tab = running.tab().await?;
    let old = running.server.code();

    let frames = tab.done(json!({"type": "newCode"})).await?;

    let new = frames.last().context("no reply")?["code"]
        .as_str()
        .context("no code")?
        .to_owned();
    assert_eq!(new, running.server.code());
    if new != old {
        assert_eq!(running.type_code(&old, &[]).await?.status, 401);
    }
    assert_eq!(running.type_code(&new, &[]).await?.status, 204);
    assert_eq!(running.get(&running.enter, &[]).await?.status, 401);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn the_door_at_home_says_how_it_stands_and_lets_nobody_in() -> Result<()> {
    let running = Running::start().await?;
    let passed_on: &[(&str, &str)] = &[("X-Forwarded-For", "203.0.113.7")];
    for (headers, here) in [(&[][..], true), (passed_on, false)] {
        let answer = running.get("/session", headers).await?;

        assert_eq!(answer.status, 401);
        assert!(!answer.head.contains("set-cookie"), "{}", answer.head);
        let door: Value = serde_json::from_str(&answer.body)?;
        assert_eq!(door, json!({"door": "home", "joined": false, "here": here}));
    }
    running.server.shutdown().await;
    Ok(())
}

// With no code to type on the screen, these two are how nobody is left outside.
#[tokio::test]
async fn a_server_in_no_account_still_opens_at_its_own_computer() -> Result<()> {
    let running = Running::start().await?;
    let data = running.folders.root.path().join("data");
    let address = format!("http://{}", running.host);
    let shortcut = anarchy_server::link(&data, &address)?;
    let shortcut = shortcut.strip_prefix(&address).context("another address")?;

    for link in [running.enter.as_str(), shortcut] {
        running.opens(link).await?;
    }
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn whoever_was_in_stays_in_when_it_starts_again() -> Result<()> {
    let running = Running::start().await?;
    let cookie = running.another_browser().await?;
    let Running {
        server, folders, ..
    } = running;
    server.shutdown().await;

    let running = Running::over(folders, PING_EVERY).await?;

    assert_eq!(running.status(&cookie).await?, 204);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_session_is_listed_and_ended_with_its_tabs() -> Result<()> {
    let running = Running::start().await?;
    let cookie = running.another_browser().await?;
    let mut tab = running.tab().await?;
    let start = json!({"type": "start", "open": []});
    let mut other = running.connect_as(&cookie).await?.begun(start).await?;

    let settings = tab.settings(json!({"type": "settings"})).await?;
    let sessions = settings["sessions"].as_array().context("no sessions")?;
    assert_eq!(sessions.len(), 2);
    let theirs = sessions
        .iter()
        .find(|one| one["current"] != true)
        .context("both are the current one")?;
    assert_eq!(theirs["name"], "Firefox · Linux");
    let id = theirs["id"].clone();
    let end = json!({"type": "endSession", "id": id});
    let settings = tab.settings(end).await?;

    assert_eq!(settings["sessions"].as_array().map(Vec::len), Some(1));
    assert_eq!(other.closing_code().await?, None);
    assert_eq!(running.status(&cookie).await?, 401);
    assert!(running.connect_as(&cookie).await.is_err());

    // Ending its own: the answer comes before the goodbye.
    let own = settings["sessions"][0]["id"].clone();
    tab.settings(json!({"type": "endSession", "id": own}))
        .await?;
    assert_eq!(tab.closing_code().await?, Some(1008));
    assert_eq!(running.status(&running.cookie).await?, 401);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn two_servers_of_one_computer_keep_their_own_sessions() -> Result<()> {
    let (first, second) = (Running::start().await?, Running::start().await?);
    // What a browser sends to each: cookies are not kept apart by port.
    let both = format!("{}; {}", first.cookie, second.cookie);

    let name = |cookie: &str| cookie.split('=').next().map(str::to_owned);
    assert_ne!(name(&first.cookie), name(&second.cookie));
    for running in [first, second] {
        assert_eq!(running.status(&both).await?, 204);
        running.server.shutdown().await;
    }
    Ok(())
}

#[tokio::test]
async fn whoever_watches_over_it_knows_it_is_well() -> Result<()> {
    let running = Running::start().await?;
    let port = running
        .host
        .rsplit_once(':')
        .context("no port")?
        .1
        .parse()?;
    let ask = move || tokio::task::spawn_blocking(move || anarchy_server::check(port));

    ask().await??;
    running.server.shutdown().await;
    assert!(ask().await?.is_err());
    Ok(())
}

#[tokio::test]
async fn a_code_made_beside_a_server_without_a_window_is_good_once() -> Result<()> {
    let running = Running::start().await?;
    let data = running.folders.root.path().join("data");

    let code = anarchy_server::code(&data)?;
    assert!(code.len() == 6 && code.bytes().all(|byte| byte.is_ascii_digit()));
    assert_eq!(running.type_code(&code, &[]).await?.status, 204);
    if code != running.server.code() {
        assert_ne!(running.type_code(&code, &[]).await?.status, 204);
    }

    let late = anarchy_server::code(&data)?;
    for kept in fs::read_dir(data.join("links"))? {
        let file = fs::File::options().write(true).open(kept?.path())?;
        file.set_modified(SystemTime::now() - Duration::from_secs(360))?;
    }
    if late != running.server.code() {
        assert_ne!(running.type_code(&late, &[]).await?.status, 204);
    }
    assert!(anarchy_server::code(&data.join("nothing")).is_err());
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_link_made_beside_the_server_enters_once_and_not_for_long() -> Result<()> {
    let running = Running::start().await?;
    let data = running.folders.root.path().join("data");
    let address = format!("http://{}", running.host);
    let made = || -> Result<String> {
        let link = anarchy_server::link(&data, &address)?;
        let path = link.strip_prefix(&address).context("another address")?;
        Ok(path.to_owned())
    };

    let (first, second) = (made()?, made()?);
    let entered = running.get(&first, &[]).await?;
    assert_eq!(entered.status, 303);
    assert_eq!(running.status(&entered.cookie()?).await?, 204);
    assert_eq!(running.get(&first, &[]).await?.status, 401);

    // Three minutes go by.
    for kept in fs::read_dir(data.join("links"))? {
        let old = SystemTime::now() - Duration::from_secs(180);
        // Setting a time takes the right to write, on some systems.
        let file = fs::File::options().write(true).open(kept?.path())?;
        file.set_modified(old)?;
    }
    assert_eq!(running.get(&second, &[]).await?.status, 401);
    assert_eq!(running.get("/enter?once=", &[]).await?.status, 401);
    assert!(anarchy_server::link(&data.join("nothing"), &address).is_err());
    running.server.shutdown().await;
    Ok(())
}
