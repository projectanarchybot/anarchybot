//! Real tools of our list, installed from where their makers publish them and opened with no
//! account: this checks the files and their sums, the start, the handshake and what each says.

use std::{
    path::Path,
    time::{Duration, Instant},
};

use anarchy_core::{Core, Programs, Settings};
use anarchy_store::{ProviderId, Store};
use anyhow::{Context, Result, bail, ensure};
use tokio::time::{sleep, timeout};

use crate::report;

/// The ones that answer with no account, by models of their own that cost nothing.
const OPEN: [&str; 1] = ["opencode"];
/// Downloading and opening one takes no longer than this.
const INSTALL: Duration = Duration::from_secs(5 * 60);

pub(crate) async fn run(ids: &[&str]) -> Result<()> {
    // Why one did not open is only in the log.
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .init();
    let folder = tempfile::tempdir()?;
    // The two other programs are not started here.
    let programs = Programs {
        claude: Path::new("claude").into(),
        codex: Path::new("codex").into(),
    };
    let settings = Settings::new(programs, folder.path().to_owned(), 1);
    let store = Store::open(&folder.path().join("tools.db"))?;
    let core = Core::start(store, settings).await?;
    let mut failed = Vec::new();
    for id in ids {
        if let Err(error) = with_no_account(&core, id).await {
            println!("{id}: {error:#}");
            failed.push(*id);
        }
    }
    core.shutdown().await;
    ensure!(failed.is_empty(), "failed: {failed:?}");
    Ok(())
}

async fn with_no_account(core: &Core, id: &str) -> Result<()> {
    let began = Instant::now();
    core.install_tool(id.parse::<ProviderId>()?, None)?;
    let installed = async {
        loop {
            let status = core.tools_status(false).await?;
            match status.installing {
                Some(one) => {
                    if let Some(failure) = one.failed {
                        bail!("not installed: {failure:?}");
                    }
                }
                None => return Ok(status.added),
            }
            sleep(Duration::from_millis(200)).await;
        }
    };
    let added = timeout(INSTALL, installed).await??;
    let added = added
        .into_iter()
        .find(|one| one.tool.id.to_string() == id)
        .context("not kept")?;
    let open = OPEN.contains(&id);
    let signed_in = added.tool.signed_in;
    ensure!(
        signed_in == open,
        "signed in with no account is {signed_in}, not {open}"
    );
    report(&format!("{id}: install and open"), began.elapsed());
    let said = if open { "opened" } else { "refused" };
    println!("{id}: {} {said} with no account", added.tool.version);
    Ok(())
}
