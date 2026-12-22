//! From a press on a page to the picture of what it changed on the screen of who watches, through
//! the browser, the server and the socket.

use std::time::{Duration, Instant};

use anarchy_server::Server;
use anyhow::{Context, Result};
use engine_lab::{Browser, serve_folder, wire_profile};
use serde_json::json;
use tokio::time::timeout;

use super::{config, report_percentiles, within};

const PRESSES: usize = 100;
/// Longer than the browser takes to draw what is left of the press before.
const QUIET: Duration = Duration::from_millis(100);
const PAGE: &str = "<title>Measured</title><body style='margin:0;height:100vh' \
    onmousedown=\"document.body.style.background = \
    document.body.style.background === 'black' ? 'white' : 'black'\">";

pub(crate) async fn run(limit: Option<Duration>) -> Result<()> {
    let folder = tempfile::tempdir()?;
    std::fs::write(folder.path().join("index.html"), PAGE)?;
    let (_site, url) = serve_folder(folder.path()).await?;
    let mut config = config(folder.path())?;
    config.browser = Some(anarchy_browser::find(None).context("no browser to measure")?);
    let server = Server::start(config).await?;
    let mut tab = Browser::open(&server).await?;
    tab.next("workspace").await?;
    let mut profile = wire_profile("Nina", "claude");
    profile["tools"]["browser"] = true.into();
    profile["autonomy"] = "act".into();
    let create =
        json!({"type": "createAgent", "request": 1, "agentId": "nina", "profile": profile});
    tab.say(&create).await?;
    let open = format!("tool browser_open {}", json!({"url": url}));
    let begin = json!({
        "type": "create", "request": 2, "conversationId": "measured",
        "agentIds": ["nina"], "message": {"id": "asked", "text": open},
    });
    tab.say(&begin).await?;
    // Watched once it is there: the two answers are to the agent and to the conversation.
    tab.next("reply").await?;
    tab.next("reply").await?;

    let mut watching = tab.watch("measured").await?;
    watching.state(|state| state["title"] == "Measured").await?;
    watching.say(json!({"type": "take"})).await?;
    watching.state(|state| state["held"] == true).await?;
    let press = |kind: &str| {
        json!({"type": "input", "input":
            {"type": "mouse", "kind": kind, "x": 100, "y": 100, "button": "left", "count": 1}})
    };
    let mut delays = Vec::with_capacity(PRESSES);
    for _ in 0..PRESSES {
        while timeout(QUIET, watching.picture()).await.is_ok() {}
        let started = Instant::now();
        watching.say(press("down")).await?;
        watching.picture().await?;
        delays.push(started.elapsed());
        watching.say(press("up")).await?;
    }
    delays.sort_unstable();
    let p95 = report_percentiles(
        "browser: from a press to its picture",
        &delays,
        &[50, 95, 99],
    )?;
    server.shutdown().await;
    within(p95, limit)
}
