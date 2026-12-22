//! A Chromium of its own: headless, with a profile nobody else uses, behind the wall, and talked
//! to through a pipe, so that no other program and no page can drive it. It ends when the pipe
//! closes, which also happens when the server is killed.

use std::{net::SocketAddr, path::Path, process::Stdio};

use anarchy_engine::{StderrTail, inherited_env};
use nix::{
    sys::signal::{Signal, killpg},
    unistd::Pid,
};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};

/// The pipes Chromium is driven by are its descriptors 3 and 4, which only a shell can give it
/// here. The program and its options go as arguments, never as text of the shell.
const PIPES: &str = r#"exec "$0" "$@" 3<&0 4>&1 </dev/null >/dev/null"#;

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
];

/// Only in a container, which keeps the browser in by itself and lets it make no sandbox.
const IN_A_CONTAINER: [&str; 2] = ["--no-sandbox", "--disable-dev-shm-usage"];

pub(crate) struct Chromium {
    child: Child,
    /// The process group, until it is killed.
    group: Option<Pid>,
    pub(crate) errors: StderrTail,
}

impl Chromium {
    pub(crate) fn launch(
        program: &Path,
        profile: &Path,
        wall: SocketAddr,
        sandbox: bool,
    ) -> std::io::Result<(Self, ChildStdin, ChildStdout)> {
        let mut command = Command::new("/bin/sh");
        command
            .args(["-c", PIPES])
            .arg(program)
            .args(OPTIONS)
            .arg(format!("--proxy-server=http://{wall}"))
            .arg(format!("--user-data-dir={}", profile.display()));
        if !sandbox {
            command.args(IN_A_CONTAINER);
        }
        let mut child = command
            .env_clear()
            .envs(inherited_env())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0)
            .kill_on_drop(true)
            .spawn()?;
        let group = child
            .id()
            .and_then(|id| i32::try_from(id).ok())
            .map(Pid::from_raw);
        let missing = || std::io::Error::other("a pipe is missing");
        let input = child.stdin.take().ok_or_else(missing)?;
        let output = child.stdout.take().ok_or_else(missing)?;
        let errors = StderrTail::start(child.stderr.take().ok_or_else(missing)?);
        let chromium = Self {
            child,
            group,
            errors,
        };
        Ok((chromium, input, output))
    }

    /// Waits for it to leave by itself, then kills whatever is left.
    pub(crate) async fn end(&mut self, patience: std::time::Duration) {
        // Whether it ended or ran out of time, the group is killed next.
        let _ = tokio::time::timeout(patience, self.child.wait()).await;
        self.kill();
        // Failing means it was already waited for.
        let _ = self.child.wait().await;
    }

    fn kill(&mut self) {
        if let Some(group) = self.group.take() {
            // An error means that nothing of the group is left.
            let _ = killpg(group, Signal::SIGKILL);
        }
    }
}

impl Drop for Chromium {
    fn drop(&mut self) {
        self.kill();
    }
}
