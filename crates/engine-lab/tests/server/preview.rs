//! The preview of the app being made: another door, which leads only to this machine and never
//! to the server.

use std::{
    net::{Ipv4Addr, SocketAddr},
    process::Stdio,
};

use axum::{
    Router,
    extract::ws::{WebSocket, WebSocketUpgrade},
    http::{HeaderMap, StatusCode, header},
    response::{AppendHeaders, IntoResponse},
    routing::get,
};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    net::TcpListener,
    process::Command,
};

use super::*;

/// An app on this machine that says what reached it, and answers as a hostile one would.
struct App {
    port: u16,
}

impl App {
    async fn start() -> Result<Self> {
        let router = Router::new()
            .route(
                "/seen",
                get(|headers: HeaderMap| async move { format!("{headers:?}") }),
            )
            .route("/moves", get(moves))
            .route("/sets", get(sets))
            .route("/echo", get(echo));
        let listener = TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0))).await?;
        let port = listener.local_addr()?.port();
        tokio::spawn(async move { axum::serve(listener, router).await });
        Ok(Self { port })
    }
}

/// Sends the browser wherever the header `x-to` says.
async fn moves(headers: HeaderMap) -> impl IntoResponse {
    let to = headers.get("x-to").cloned();
    (
        StatusCode::FOUND,
        to.map(|to| AppendHeaders([(header::LOCATION, to)])),
    )
}

async fn sets() -> impl IntoResponse {
    let headers = AppendHeaders([
        (header::SET_COOKIE, "anarchy-1a2b=stolen; Path=/"),
        (header::SET_COOKIE, "mine=1; Domain=127.0.0.1; Path=/"),
        (header::X_FRAME_OPTIONS, "DENY"),
        (header::REFRESH, "0; url=http://evil.example/"),
    ]);
    (headers, "set")
}

async fn echo(upgrade: WebSocketUpgrade) -> impl IntoResponse {
    upgrade.on_upgrade(|mut socket: WebSocket| async move {
        while let Some(Ok(message)) = socket.recv().await {
            if socket.send(message).await.is_err() {
                break;
            }
        }
    })
}

/// A browser that opened the preview.
struct Frame {
    /// `127.0.0.1:port`
    host: String,
    cookie: String,
}

impl Frame {
    async fn get(&self, path: &str, headers: &[(&str, &str)]) -> Result<Answer> {
        let mut all = vec![("Cookie", self.cookie.as_str())];
        all.extend_from_slice(headers);
        exchange(&self.host, "GET", path, &all, b"").await
    }

    fn origin(&self) -> String {
        format!("http://{}", self.host)
    }

    fn socket_request(&self, origin: &str) -> Result<http::Request<()>> {
        let mut request = format!("ws://{}/echo", self.host).into_client_request()?;
        request.headers_mut().insert("cookie", self.cookie.parse()?);
        request.headers_mut().insert("origin", origin.parse()?);
        Ok(request)
    }
}

fn open_preview(port: u16, path: &str) -> Value {
    json!({"type": "openPreview", "port": port, "path": path})
}

impl Tab {
    /// Where the preview of `port` is, and the path that lets in, good once.
    async fn preview(&mut self, port: u16) -> Result<(String, String)> {
        let frames = self.done(open_preview(port, "/seen")).await?;
        let url = frames.last().context("no reply")?["previewUrl"].clone();
        let url = url.as_str().context("no address")?;
        let rest = url.strip_prefix("http://").context("not local")?;
        let (host, path) = rest.split_once('/').context("no path")?;
        Ok((host.to_owned(), format!("/{path}")))
    }

    /// Goes through the door of the preview, as the frame of the screen does.
    async fn frame(&mut self, port: u16) -> Result<Frame> {
        let (host, path) = self.preview(port).await?;
        let entered = exchange(&host, "GET", &path, &[], b"").await?;
        ensure!(entered.status == 303, "did not get in: {}", entered.status);
        assert!(entered.head.contains("location: /seen"), "{}", entered.head);
        for attribute in ["httponly", "samesite=strict"] {
            assert!(entered.head.contains(attribute), "{}", entered.head);
        }
        Ok(Frame {
            cookie: entered.cookie()?,
            host,
        })
    }
}

#[tokio::test]
async fn the_app_gets_nothing_of_the_server_and_sets_nothing_of_it() -> Result<()> {
    let app = App::start().await?;
    let running = Running::start().await?;
    let mut tab = running.tab().await?;
    let frame = tab.frame(app.port).await?;

    // The browser sends to every port the cookies of the machine.
    let cookies = format!("{}; {}; mine=1", running.cookie, frame.cookie);
    let seen = exchange(&frame.host, "GET", "/seen", &[("Cookie", &cookies)], b"").await?;
    assert_eq!(seen.status, 200);
    assert!(seen.body.contains("mine=1"), "{}", seen.body);
    assert!(!seen.body.contains("anarchy"), "{}", seen.body);
    assert!(
        seen.body.contains(&format!("localhost:{}", app.port)),
        "{}",
        seen.body
    );
    let server = format!("http://{}", running.host);
    let framed = format!("frame-ancestors {server}");
    assert!(seen.head.contains(&framed), "{}", seen.head);

    let set = frame.get("/sets", &[]).await?;
    assert!(
        set.head.contains("set-cookie: mine=1; path=/"),
        "{}",
        set.head
    );
    for gone in ["anarchy", "domain=", "x-frame-options", "refresh"] {
        assert!(!set.head.contains(gone), "{gone}: {}", set.head);
    }

    let page = running.get("/", &[("Cookie", &running.cookie)]).await?;
    let allowed = format!("frame-src {}", frame.origin());
    assert!(page.head.contains(&allowed), "{}", page.head);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn only_the_screen_of_the_person_opens_it() -> Result<()> {
    let app = App::start().await?;
    let running = Running::start().await?;
    let mut tab = running.tab().await?;
    let (host, path) = tab.preview(app.port).await?;
    assert_eq!(exchange(&host, "GET", &path, &[], b"").await?.status, 303);
    // The ticket is good once.
    assert_eq!(exchange(&host, "GET", &path, &[], b"").await?.status, 401);

    for (headers, status) in [
        (vec![], 401),
        (vec![("Cookie", running.cookie.as_str())], 401),
        (vec![("Host", "evil.example")], 403),
        (vec![("Host", running.host.as_str())], 403),
    ] {
        let answer = exchange(&host, "GET", "/seen", &headers, b"").await?;
        assert_eq!(answer.status, status, "{headers:?}");
    }
    let frame = tab.frame(app.port).await?;
    // A page of another port of this machine is of the same site, and its cookies go along.
    let posted = exchange(
        &frame.host,
        "POST",
        "/seen",
        &[("Cookie", &frame.cookie), ("Origin", "http://127.0.0.1:1")],
        b"",
    )
    .await?;
    assert_eq!(posted.status, 403);
    let request = frame.socket_request("http://127.0.0.1:1")?;
    assert!(connect_async(request).await.is_err());
    let worker = frame.get("/seen", &[("Service-Worker", "script")]).await?;
    assert_eq!(worker.status, 403);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn the_pages_of_the_app_cannot_act_as_the_person() -> Result<()> {
    let app = App::start().await?;
    let running = Running::start().await?;
    let mut tab = running.tab().await?;
    let id = tab.open_terminal().await?;
    let frame = tab.frame(app.port).await?;
    let origin = frame.origin();

    // What the browser would send from a page of the app: its origin, and the cookies of the machine.
    let both = format!("{}; {}", running.cookie, frame.cookie);
    let socket = running.upgrade(&[("cookie", &both), ("origin", &origin)])?;
    assert!(connect_async(socket).await.is_err());
    let terminal = running.line_request(&id, &both, &origin)?;
    assert!(connect_async(terminal).await.is_err());
    for path in ["/files", "/session"] {
        let headers = [
            ("Cookie", both.as_str()),
            ("Origin", origin.as_str()),
            ("Content-Type", "application/json"),
        ];
        let answer = running.request("POST", path, &headers, "{}").await?;
        assert_eq!(answer.status, 403, "{path}");
        assert!(!answer.head.contains("set-cookie"), "{path}");
    }
    // The cookie of the preview opens nothing at the server.
    for path in ["/session", "/live"] {
        let answer = running.get(path, &[("Cookie", &frame.cookie)]).await?;
        assert_eq!(answer.status, 401, "{path}");
    }
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn it_leads_only_to_an_app_of_this_machine() -> Result<()> {
    let app = App::start().await?;
    let running = Running::start().await?;
    let mut tab = running.tab().await?;
    let frame = tab.frame(app.port).await?;
    let port_of = |host: &str| -> Result<u16> {
        let (_, port) = host.rsplit_once(':').context("no port")?;
        Ok(port.parse()?)
    };
    let free = {
        let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        listener.local_addr()?.port()
    };

    for (port, path, reason) in [
        (port_of(&running.host)?, "/", "ownPort"),
        (port_of(&frame.host)?, "/", "ownPort"),
        (free, "/", "notListening"),
        (app.port, "//evil.example/", "invalid"),
        (app.port, "/\\evil.example", "invalid"),
    ] {
        let refused = tab.refusal(open_preview(port, path)).await?;
        assert_eq!(refused.1, reason, "{port} {path}");
    }
    let server = format!("http://{}/", running.host);
    for to in ["http://evil.example/", "//evil.example", server.as_str()] {
        let answer = frame.get("/moves", &[("x-to", to)]).await?;
        assert_eq!(answer.status, 502, "{to}");
        assert!(!answer.head.contains("location"), "{to}");
    }
    let own = format!("http://localhost:{}/seen", app.port);
    let answer = frame.get("/moves", &[("x-to", &own)]).await?;
    assert!(answer.head.contains("location: /seen"), "{}", answer.head);
    // A whole address in the request line names nobody else.
    let elsewhere = frame.get("http://evil.example/seen", &[]).await?;
    assert_eq!(elsewhere.status, 200);
    assert!(elsewhere.body.contains("localhost:"), "{}", elsewhere.body);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn sockets_pass_until_the_session_ends() -> Result<()> {
    let app = App::start().await?;
    let running = Running::start().await?;
    let mut tab = running.tab().await?;
    let other = running.another_browser().await?;
    let mut theirs = running
        .connect_as(&other)
        .await?
        .begun(json!({"type": "start", "open": []}))
        .await?;
    let frame = theirs.frame(app.port).await?;
    let (mut socket, _) = connect_async(frame.socket_request(&frame.origin())?).await?;
    socket.send(Message::Text("oi".into())).await?;
    let echoed = timeout(PATIENCE, socket.next())
        .await?
        .context("closed")??;
    assert_eq!(echoed, Message::Text("oi".into()));

    let settings = tab.settings(json!({"type": "settings"})).await?;
    let sessions = settings["sessions"].as_array().context("no sessions")?;
    let ended = sessions.iter().find(|one| one["current"] != true);
    let ended = ended.context("no other session")?["id"].clone();
    tab.settings(json!({"type": "endSession", "id": ended}))
        .await?;

    let after = timeout(PATIENCE, socket.next()).await?;
    assert!(!matches!(after, Some(Ok(Message::Text(_)))), "{after:?}");
    assert_eq!(frame.get("/seen", &[]).await?.status, 401);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn the_ports_listed_are_of_the_project() -> Result<()> {
    let elsewhere = App::start().await?;
    let running = Running::start().await?;
    let mut tab = running.tab().await?;
    let script = "import socket, time\ns = socket.socket()\ns.bind(('127.0.0.1', 0))\ns.listen()\n\
                  print(s.getsockname()[1], flush=True)\ntime.sleep(60)";
    let mut program = Command::new("python3")
        .args(["-c", script])
        .current_dir(running.folders.root.path().join("project"))
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let mut said = BufReader::new(program.stdout.take().context("no output")?).lines();
    let port: u16 = said.next_line().await?.context("no port")?.parse()?;

    let frames = tab.done(json!({"type": "previewPorts"})).await?;

    let preview = &frames.last().context("no reply")?["preview"];
    assert_eq!(preview["on"], true);
    // What listens from another folder is not of the project.
    assert_eq!(preview["ports"], json!([port]), "not {}", elsewhere.port);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn away_from_this_machine_it_needs_an_address_of_its_own() -> Result<()> {
    let app = App::start().await?;
    let running = Running::public().await?;
    let mut tab = running.tab().await?;

    let frames = tab.done(json!({"type": "previewPorts"})).await?;
    let preview = &frames.last().context("no reply")?["preview"];
    assert_eq!(preview["on"], false);
    let refused = tab.refusal(open_preview(app.port, "/")).await?;
    assert_eq!(refused.1, "previewOff");
    running.server.shutdown().await;
    Ok(())
}
