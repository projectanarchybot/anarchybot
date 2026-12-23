//! The private network of Tailscale, when this computer has it: its name in that network, and its
//! address over HTTPS that leads to the port of the server. Its program is the only thing used,
//! and only its `serve` of our own port, with the certificate that goes with it: never `funnel`,
//! and no other setting.

use std::{
    collections::HashMap,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

use anarchy_platform::{process, program};
use serde::{Deserialize, Serialize};
use tokio::{process::Command, time::timeout};

use crate::access;

/// Keeps the address turned on, for the next start. It is of this computer alone.
const KEPT: &str = "private-network";
const PATIENCE: Duration = Duration::from_secs(20);
/// Making a certificate takes longer than all else.
const CERTIFYING: Duration = Duration::from_secs(180);

/// Why the private network is not as asked. The screen has words for each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Trouble {
    /// Its program is not on this computer.
    Missing,
    SignedOut,
    /// Certificates are off in that network.
    HttpsOff,
    /// The person running the server may not change it.
    Denied,
    /// Its HTTPS port already serves something else.
    Taken,
    /// Our address was turned off by other means.
    Gone,
    Failed,
}

#[derive(Debug, Serialize)]
pub(crate) struct PrivateNetwork {
    pub(crate) on: bool,
    /// The name of this computer there, when it can be told.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) trouble: Option<Trouble>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Status {
    backend_state: String,
    #[serde(rename = "Self")]
    this: Option<Node>,
    cert_domains: Option<Vec<String>>,
}

#[derive(Deserialize)]
struct Node {
    #[serde(rename = "DNSName")]
    dns_name: String,
}

/// What `serve status --json` tells.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Serving {
    #[serde(rename = "TCP")]
    tcp: HashMap<String, Port>,
    #[serde(rename = "Web")]
    web: HashMap<String, Web>,
    #[serde(rename = "AllowFunnel")]
    funnel: HashMap<String, bool>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Port {
    #[serde(rename = "TCPForward")]
    forward: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Web {
    #[serde(rename = "Handlers")]
    handlers: HashMap<String, Handler>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Handler {
    #[serde(rename = "Proxy")]
    proxy: String,
}

/// What is on its port 443.
#[derive(Debug, PartialEq, Eq)]
enum Held {
    Nothing,
    Ours,
    Another,
}

fn held(serving: &Serving, ours: &str) -> Held {
    let on_443 = |at: &str| at.ends_with(":443");
    let forwarded = serving
        .tcp
        .get("443")
        .is_some_and(|port| !port.forward.is_empty());
    // Open to the whole internet, which we never do.
    let funneled = serving.funnel.iter().any(|(at, on)| *on && on_443(at));
    let mut handlers = serving
        .web
        .iter()
        .filter(|(at, _)| on_443(at))
        .flat_map(|(_, web)| &web.handlers)
        .peekable();
    if forwarded || funneled {
        Held::Another
    } else if handlers.peek().is_none() {
        Held::Nothing
    } else if handlers.all(|(path, handler)| path == "/" && handler.proxy == ours) {
        Held::Ours
    } else {
        Held::Another
    }
}

/// The name of this computer in the network, when certificates are had for it.
fn named(status: &[u8]) -> Result<String, Trouble> {
    let status: Status = serde_json::from_slice(status).map_err(|_| Trouble::Failed)?;
    if status.backend_state != "Running" {
        return Err(Trouble::SignedOut);
    }
    let name = status.this.map(|node| node.dns_name).unwrap_or_default();
    let name = name.trim_end_matches('.').to_ascii_lowercase();
    let mut certified = status.cert_domains.unwrap_or_default().into_iter();
    if name.is_empty() || !certified.any(|domain| domain.eq_ignore_ascii_case(&name)) {
        return Err(Trouble::HttpsOff);
    }
    Ok(name)
}

pub(crate) struct Tailnet {
    given: Option<PathBuf>,
    /// The port of the server, which the address leads to.
    port: u16,
    kept: PathBuf,
}

impl Tailnet {
    /// `given` is the program, when not the one found on this computer.
    pub(crate) fn new(given: Option<PathBuf>, port: u16, data: &Path) -> Self {
        Self {
            given,
            port,
            kept: data.join(KEPT),
        }
    }

    /// The address turned on before.
    pub(crate) fn kept(&self) -> Option<String> {
        let kept = fs::read_to_string(&self.kept).ok()?;
        access::address(kept.trim()).ok()
    }

    /// How it is, `on` or not.
    pub(crate) async fn look(&self, on: bool) -> PrivateNetwork {
        let name = self.name().await;
        let trouble = match &name {
            Err(trouble) => Some(*trouble),
            Ok(_) if on => match self.held().await {
                Ok(Held::Ours) => None,
                Ok(Held::Nothing) => Some(Trouble::Gone),
                Ok(Held::Another) => Some(Trouble::Taken),
                Err(trouble) => Some(trouble),
            },
            Ok(_) => None,
        };
        PrivateNetwork {
            on,
            name: name.ok(),
            trouble,
        }
    }

    /// Turns the address on and returns it.
    pub(crate) async fn turn_on(&self) -> Result<String, Trouble> {
        let name = self.name().await?;
        if self.held().await? == Held::Another {
            return Err(Trouble::Taken);
        }
        // It waits, with a page to visit, while the network does not allow it.
        let target = self.target();
        self.run(
            &["serve", "--bg", "--https=443", &target],
            Trouble::HttpsOff,
        )
        .await?;
        let origin = format!("https://{name}");
        fs::write(&self.kept, &origin).map_err(|_| Trouble::Failed)?;
        Ok(origin)
    }

    /// Has the certificate of an address made now. Without this the first page opened at it waits
    /// for that, which looks like an address that does not work.
    pub(crate) async fn certify(&self, name: &str) {
        // Told to us and dropped here: nothing of it is written anywhere.
        let args = ["cert", "--cert-file", "-", "--key-file", "-", name];
        // When it does not work it is made as the first page is opened, and what it said is noted.
        let _ = self.run_for(CERTIFYING, &args, Trouble::Failed).await;
    }

    /// Turns the address off, when it is ours, and forgets it.
    pub(crate) async fn turn_off(&self) -> Result<(), Trouble> {
        match fs::remove_file(&self.kept) {
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(Trouble::Failed),
            _ => {}
        }
        if self.held().await? == Held::Ours {
            self.run(
                &["serve", "--https=443", "--set-path=/", "off"],
                Trouble::Failed,
            )
            .await?;
        }
        Ok(())
    }

    fn target(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    async fn name(&self) -> Result<String, Trouble> {
        match self.run(&["status", "--json"], Trouble::Failed).await {
            Ok(status) => named(&status),
            Err(Trouble::Missing) => Err(Trouble::Missing),
            // It tells nothing while it is not running.
            Err(_) => Err(Trouble::SignedOut),
        }
    }

    async fn held(&self) -> Result<Held, Trouble> {
        let serving = self.run(&["serve", "status", "--json"], Trouble::Failed);
        let serving = serving.await?;
        let serving: Serving = if serving.trim_ascii().is_empty() {
            Serving::default()
        } else {
            serde_json::from_slice(&serving).map_err(|_| Trouble::Failed)?
        };
        Ok(held(&serving, &self.target()))
    }

    /// What its program prints, or why it did not do it: `late` when it takes too long.
    async fn run(&self, args: &[&str], late: Trouble) -> Result<Vec<u8>, Trouble> {
        self.run_for(PATIENCE, args, late).await
    }

    async fn run_for(
        &self,
        patience: Duration,
        args: &[&str],
        late: Trouble,
    ) -> Result<Vec<u8>, Trouble> {
        let found = self.given.clone().or_else(program::tailscale);
        let mut command = Command::new(found.ok_or(Trouble::Missing)?);
        command.args(args).stdin(Stdio::null()).kill_on_drop(true);
        process::without_window(&mut command);
        let output = timeout(patience, command.output())
            .await
            .map_err(|_| late)?;
        let output = output.map_err(|error| match error.kind() {
            ErrorKind::NotFound => Trouble::Missing,
            _ => Trouble::Failed,
        })?;
        if output.status.success() {
            return Ok(output.stdout);
        }
        let said = String::from_utf8_lossy(&output.stderr);
        tracing::warn!(said = said.trim(), ?args, "tailscale did not do it");
        if said.to_ascii_lowercase().contains("denied") {
            Err(Trouble::Denied)
        } else {
            Err(Trouble::Failed)
        }
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Result;

    use super::*;

    #[test]
    fn only_our_own_address_is_taken_as_ours() -> Result<()> {
        let ours = "http://127.0.0.1:4317";
        let handler = |path: &str, proxy: &str| {
            format!(
                r#"{{"Web":{{"a.ts.net:443":{{"Handlers":{{"{path}":{{"Proxy":"{proxy}"}}}}}}}}}}"#
            )
        };
        let funnel = r#"{"AllowFunnel":{"a.ts.net:443":true}}"#;
        let forward = r#"{"TCP":{"443":{"TCPForward":"127.0.0.1:22"}}}"#;
        let elsewhere = r#"{"Web":{"a.ts.net:8443":{"Handlers":{"/":{"Proxy":"x"}}}}}"#;

        for (serving, expected) in [
            ("{}".to_owned(), Held::Nothing),
            (elsewhere.to_owned(), Held::Nothing),
            (handler("/", ours), Held::Ours),
            (handler("/", "http://127.0.0.1:3000"), Held::Another),
            (handler("/photos", ours), Held::Another),
            (funnel.to_owned(), Held::Another),
            (forward.to_owned(), Held::Another),
        ] {
            assert_eq!(
                held(&serde_json::from_str(&serving)?, ours),
                expected,
                "{serving}"
            );
        }
        Ok(())
    }

    #[test]
    fn a_name_is_had_only_when_signed_in_with_certificates() {
        let status = |state: &str, domains: &str| {
            let text = format!(
                r#"{{"BackendState":"{state}","Self":{{"DNSName":"House.a.ts.net."}},"CertDomains":{domains}}}"#
            );
            named(text.as_bytes())
        };

        let certified = r#"["house.a.ts.net"]"#;
        assert_eq!(
            status("Running", certified),
            Ok("house.a.ts.net".to_owned())
        );
        assert_eq!(status("NeedsLogin", certified), Err(Trouble::SignedOut));
        assert_eq!(status("Running", "null"), Err(Trouble::HttpsOff));
    }
}
