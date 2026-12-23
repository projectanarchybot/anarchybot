//! More than one address at a time: the private network, turned on and off from the screen by an
//! imitated Tailscale, and the other device brought in.

use std::fs;

use super::{
    https::free_port,
    pages::{Made, path_of},
    *,
};

const NAME: &str = "house.example.ts.net";

/// A server whose Tailscale says `state`.
async fn with_tailscale(state: Value) -> Result<Running> {
    let folders = Folders::new()?;
    let root = folders.root.path();
    fs::write(root.join("tailscale.json"), state.to_string())?;
    let fake = Path::new(env!("CARGO_BIN_EXE_fake-tailscale"));
    let program = install_fake(fake, root, "tailscale")?;
    let mut config = folders.config(PING_EVERY);
    config.tailscale = Some(program);
    Running::configured(folders, config).await
}

impl Running {
    /// What the imitated Tailscale was asked.
    fn asked_of_tailscale(&self) -> Result<String> {
        Ok(fs::read_to_string(
            self.folders.root.path().join("tailscale.log"),
        )?)
    }

    /// The status of a request that names `host` and comes from the page at `origin`.
    async fn named(&self, host: &str, origin: &str) -> Result<u16> {
        let headers = [
            ("Host", host),
            ("Origin", origin),
            ("Cookie", &self.cookie),
            ("Content-Type", "application/json"),
        ];
        let answer = self.request("POST", "/session", &headers, "{}").await?;
        Ok(answer.status)
    }

    /// A tab that came through the private network, which passes requests on.
    async fn tab_from_elsewhere(&self) -> Result<Tab> {
        let origin = format!("https://{NAME}");
        let mut request = self.upgrade(&[("cookie", &self.cookie), ("origin", &origin)])?;
        let headers = request.headers_mut();
        headers.insert("host", NAME.parse()?);
        headers.insert("x-forwarded-for", "100.64.0.9".parse()?);
        let (socket, _) = connect_async(request).await?;
        let tab = Tab {
            socket,
            requests: 0,
            run: String::new(),
            seen: HashMap::new(),
            workspace: Value::Null,
        };
        tab.begun(json!({"type": "start", "open": []})).await
    }
}

impl Tab {
    async fn places(&mut self, command: Value) -> Result<Value> {
        self.reply_to(command, "places").await
    }
}

fn set_private(on: bool, code: Option<&str>) -> Value {
    json!({"type": "setPrivate", "on": on, "code": code})
}

#[tokio::test]
async fn the_private_network_is_turned_on_and_off_with_the_code() -> Result<()> {
    let running = with_tailscale(json!({"name": NAME})).await?;
    let mut tab = running.tab().await?;
    let origin = format!("https://{NAME}");

    let before = tab.places(json!({"type": "places"})).await?;
    assert_eq!(before["private"], json!({"on": false, "name": NAME}));
    assert_eq!(before["needsCode"], false);
    assert_eq!(running.named(NAME, &origin).await?, 403);

    let code = running.server.code();
    let wrong = if code == "000000" { "000001" } else { "000000" };
    let (_, reason) = tab.refusal(set_private(true, Some(wrong))).await?;
    assert_eq!(reason, "wrongCode");
    let after = tab.places(set_private(true, Some(&code))).await?;
    assert_eq!(after["private"], json!({"on": true, "name": NAME}));

    // Three addresses answer at once, and no fourth, nor one with the origin of another.
    let port = running.host.rsplit_once(':').context("no port")?.1;
    let local = format!("localhost:{port}");
    let locally = format!("http://{local}");
    assert_ne!(running.named(NAME, &origin).await?, 403);
    assert_ne!(running.named(&local, &locally).await?, 403);
    assert_ne!(
        running
            .named(&running.host, &format!("http://{}", running.host))
            .await?,
        403
    );
    for (host, origin) in [
        ("other.example.ts.net", "https://other.example.ts.net"),
        (NAME, locally.as_str()),
        (local.as_str(), origin.as_str()),
    ] {
        assert_eq!(running.named(host, origin).await?, 403, "{host} {origin}");
    }

    // From elsewhere the terminal is off until asked, and turning things off takes the code.
    let mut away = running.tab_from_elsewhere().await?;
    let settings = away
        .reply_to(json!({"type": "settings"}), "settings")
        .await?;
    assert_eq!(
        settings["terminal"],
        json!({"on": false, "needsCode": true})
    );
    assert_eq!(
        away.places(json!({"type": "places"})).await?["needsCode"],
        true
    );
    let (_, reason) = away.refusal(set_private(false, None)).await?;
    assert_eq!(reason, "wrongCode");

    let off = tab.places(set_private(false, None)).await?;
    assert_eq!(off["private"]["on"], false);
    assert_eq!(running.named(NAME, &origin).await?, 403);
    // The certificate is asked for behind, so that nobody waits for it.
    let certificate = format!("cert --cert-file - --key-file - {NAME}");
    timeout(PATIENCE, async {
        while !running.asked_of_tailscale()?.contains(&certificate) {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        anyhow::Ok(())
    })
    .await??;
    let asked = running.asked_of_tailscale()?;
    assert!(asked.contains(&format!("serve --bg --https=443 http://127.0.0.1:{port}")));
    assert!(asked.contains("serve --https=443 --set-path=/ off"));
    assert!(!asked.contains("funnel"), "{asked}");
    running.server.shutdown().await;
    Ok(())
}

fn set_network(on: bool, code: Option<&str>) -> Value {
    json!({"type": "setNetwork", "on": on, "code": code})
}

#[tokio::test]
async fn the_network_of_the_house_is_turned_on_with_the_code_and_is_there_after_a_restart()
-> Result<()> {
    let folders = Folders::new()?;
    let mut config = folders.config(PING_EVERY);
    config.port = free_port()?;
    let running = Running::configured(folders, config.clone()).await?;
    let mut tab = running.tab().await?;

    let before = tab.places(json!({"type": "places"})).await?;
    assert_eq!(before["network"]["on"], false);
    let address = before["network"]["address"].as_str().context("nowhere")?;
    assert!(TcpStream::connect(address).await.is_err());
    let (_, reason) = tab.refusal(set_network(true, None)).await?;
    assert_eq!(reason, "wrongCode");
    let code = running.server.code();
    let after = tab.places(set_network(true, Some(&code))).await?;
    assert_eq!(after["network"], json!({"on": true, "address": address}));

    // It answers to its own address alone: who comes by it is not at the computer.
    let cookie = ("Cookie", running.cookie.as_str());
    let reached = exchange(address, "GET", "/session", &[cookie], b"").await?;
    assert!(reached.status < 300, "{}", reached.status);
    let disguised = [cookie, ("Host", running.host.as_str())];
    let disguised = exchange(address, "GET", "/session", &disguised, b"").await?;
    assert_eq!(disguised.status, 403);

    let Running {
        server, folders, ..
    } = running;
    server.shutdown().await;
    let running = Running::configured(folders, config).await?;
    timeout(PATIENCE, async {
        while TcpStream::connect(address).await.is_err() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await?;
    let mut tab = running.tab().await?;
    let off = tab.places(set_network(false, None)).await?;
    assert_eq!(off["network"], json!({"on": false, "address": address}));
    assert!(TcpStream::connect(address).await.is_err());
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn what_keeps_the_private_network_off_is_said() -> Result<()> {
    let taken = json!({"Web": {format!("{NAME}:443"): {"Handlers": {"/": {"Proxy": "x"}}}}});
    for (state, trouble) in [
        (json!({"name": NAME, "backend": "NeedsLogin"}), "signedOut"),
        (json!({"name": NAME, "certificates": false}), "httpsOff"),
        (json!({"name": NAME, "denied": true}), "denied"),
        (json!({"name": NAME, "serving": taken}), "taken"),
    ] {
        let running = with_tailscale(state).await?;
        let mut tab = running.tab().await?;
        let command = set_private(true, Some(&running.server.code()));

        let places = tab.places(command).await?;

        assert_eq!(places["private"]["on"], false, "{trouble}");
        assert_eq!(places["private"]["trouble"], trouble);
        running.server.shutdown().await;
    }
    Ok(())
}

#[tokio::test]
async fn a_computer_without_tailscale_says_so() -> Result<()> {
    let folders = Folders::new()?;
    let mut config = folders.config(PING_EVERY);
    config.tailscale = Some(folders.root.path().join("nothing-here"));
    let running = Running::configured(folders, config).await?;

    let places = running
        .tab()
        .await?
        .places(json!({"type": "places"}))
        .await?;

    assert_eq!(
        places["private"],
        json!({"on": false, "trouble": "missing"})
    );
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn another_device_enters_once_by_code_or_by_link() -> Result<()> {
    let running = with_tailscale(json!({"name": NAME})).await?;
    let mut tab = running.tab().await?;
    let pair = json!({"type": "pair"});

    let alone = tab.reply_to(pair.clone(), "pairing").await?;
    assert_eq!(alone["seconds"], 300);
    assert!(
        alone["url"].is_null(),
        "no other device reaches it: {alone}"
    );
    let code = alone["code"].as_str().context("no code")?;
    let origin = format!("http://{}", running.host);
    let headers = [
        ("Origin", origin.as_str()),
        ("Content-Type", "application/json"),
    ];
    let body = json!({"code": code}).to_string();
    let entered = running.request("POST", "/session", &headers, &body).await?;
    assert_eq!(entered.status, 204);
    let again = running.request("POST", "/session", &headers, &body).await?;
    assert_eq!(again.status, 401);

    tab.places(set_private(true, Some(&running.server.code())))
        .await?;
    let reached = tab.reply_to(pair, "pairing").await?;
    let url = reached["url"].as_str().context("no link")?;
    let path = url
        .strip_prefix(&format!("https://{NAME}"))
        .context("not the private address")?;
    let elsewhere = [("Host", NAME)];
    let entered = running.get(path, &elsewhere).await?;
    assert_eq!(entered.status, 303);
    assert!(entered.head.contains("; secure"), "{}", entered.head);
    let again = running.get(path, &elsewhere).await?;
    assert_eq!(again.status, 401);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn the_private_address_holds_after_a_restart() -> Result<()> {
    let running = with_tailscale(json!({"name": NAME})).await?;
    let command = set_private(true, Some(&running.server.code()));
    running.tab().await?.places(command).await?;
    let Running {
        server, folders, ..
    } = running;
    server.shutdown().await;

    let running = Running::over(folders, PING_EVERY).await?;

    let origin = format!("https://{NAME}");
    assert_ne!(running.named(NAME, &origin).await?, 403);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_link_of_a_page_holds_only_while_the_program_is_reached_from_outside() -> Result<()> {
    let mut made = Made::over(with_tailscale(json!({"name": NAME})).await?).await?;
    assert_eq!(made.page().await?["linkable"], false);
    let code = made.running.server.code();
    made.tab.places(set_private(true, Some(&code))).await?;

    let path = path_of(&made.link(None).await?, &format!("https://{NAME}"))?;

    // As the private network passes it on, with no cookie.
    let headers = [("Host", NAME), ("x-forwarded-for", "100.64.0.9")];
    let body = json!({"password": null}).to_string();
    let shown = made.running.request("POST", &path, &headers, &body).await?;
    assert_eq!(shown.status, 200);
    assert!(shown.body.contains("leite"), "{}", shown.body);

    made.tab.places(set_private(false, None)).await?;
    let gone = made.running.request("POST", &path, &headers, &body).await?;
    assert_eq!(gone.status, 404);
    let command = json!({"type": "linkPage", "id": made.id(), "days": 7});
    let why = made.tab.refused(command).await?;
    assert!(why.contains("only on this machine"), "{why}");
    made.running.server.shutdown().await;
    Ok(())
}
