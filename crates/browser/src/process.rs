//! A Chromium of its own: headless, with a profile nobody else uses, behind the wall, and talked
//! to through a pipe, so that no other program and no page can drive it. It ends when the pipe
//! closes, which also happens when the server is killed.

use std::{ffi::OsString, net::SocketAddr, path::Path, time::Duration};

use anarchy_engine::StderrTail;
use anarchy_platform::{chromium, process::Tree};
use tokio::process::ChildStderr;

const OPTIONS: &[&str] = &[
    "--headless=new",
    "--remote-debugging-pipe",
    // Everything through the wall, this machine included.
    "--proxy-bypass-list=<-loopback>",
    // No name is looked up but by the wall.
    "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1",
    // What could leave beside the proxy. The first is the one Chrome and Chromium read, the second
    // the one a headless shell does.
    "--webrtc-ip-handling-policy=disable_non_proxied_udp",
    "--force-webrtc-ip-handling-policy=disable_non_proxied_udp",
    "--disable-quic",
    "--dns-prefetch-disable",
    "--no-pings",
    "--disable-background-networking",
    "--disable-component-update",
    "--disable-default-apps",
    "--disable-domain-reliability",
    "--disable-extensions",
    "--disable-sync",
    "--disable-breakpad",
    "--disable-crash-reporter",
    "--disable-client-side-phishing-detection",
    "--disable-features=Translate,MediaRouter,DialMediaRouteProvider,OptimizationHints,AutofillServerCommunication",
    "--no-first-run",
    "--no-default-browser-check",
    "--password-store=basic",
    "--use-mock-keychain",
    "--mute-audio",
    // No video plays before somebody asks it to.
    "--autoplay-policy=document-user-activation-required",
];

/// Only in a container, which keeps the browser in by itself and lets it make no sandbox.
const IN_A_CONTAINER: [&str; 2] = ["--no-sandbox", "--disable-dev-shm-usage"];

pub(crate) struct Chromium {
    /// Killed when dropped.
    tree: Tree,
    pub(crate) errors: StderrTail,
}

/// Starts one. The pipe it is driven through is in what comes back.
pub(crate) fn launch(
    program: &Path,
    first: Vec<OsString>,
    profile: &Path,
    wall: SocketAddr,
    sandbox: bool,
    trusted: Option<&str>,
) -> std::io::Result<chromium::Started> {
    let mut args = first;
    args.extend(OPTIONS.iter().map(OsString::from));
    args.push(format!("--proxy-server=http://{wall}").into());
    let mut kept = OsString::from("--user-data-dir=");
    kept.push(profile);
    args.push(kept);
    // One key, whose private half only the wall holds.
    if let Some(trusted) = trusted {
        args.push(format!("--ignore-certificate-errors-spki-list={trusted}").into());
    }
    if !sandbox {
        args.extend(IN_A_CONTAINER.map(OsString::from));
    }
    chromium::spawn(program, &args)
}

impl Chromium {
    pub(crate) fn new(tree: Tree, errors: ChildStderr) -> Self {
        Self {
            tree,
            errors: StderrTail::start(errors),
        }
    }

    /// Waits for it to leave by itself, then kills whatever is left.
    pub(crate) async fn end(&mut self, patience: Duration) {
        // Whether it ended or ran out of time, all of it is killed next.
        let _ = tokio::time::timeout(patience, self.tree.wait()).await;
        self.tree.kill();
        // Failing means it was already waited for.
        let _ = self.tree.wait().await;
    }
}
