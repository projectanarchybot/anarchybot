//! What the programs of one person say to each other: one line of JSON for each thing.

use std::{io, path::Path};

use anarchy_platform::local;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncWrite, AsyncWriteExt, BufReader};

/// Where the program of the window and the icon is asked things.
pub const DESK: &str = "desk";
/// Where the server says what the icon shows.
pub const LIVE: &str = "live";

/// What is asked of the program of the window and the icon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "ask", rename_all = "camelCase")]
pub enum Ask {
    /// Show the window, at this place of the web.
    Open { route: String },
    /// Read again what was chosen, and reach the server again.
    Look,
    /// Close the window, take the icon away and end.
    Quit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Answer {
    Done,
    /// It does not open a window here: the usual browser is to be used.
    UsualBrowser,
}

/// What the icon tells the server when it starts to listen, and when that changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    /// Whether the desktop shows it.
    pub shown: bool,
}

/// What the server tells the icon, each time it changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Live {
    pub working: usize,
    pub waiting: usize,
    /// The person asked it to stop.
    #[serde(default)]
    pub stopped: bool,
}

/// # Errors
///
/// Fails when the other side is gone.
pub async fn say(to: &mut (impl AsyncWrite + Unpin), what: &impl Serialize) -> io::Result<()> {
    let mut line = serde_json::to_vec(what)?;
    line.push(b'\n');
    to.write_all(&line).await?;
    to.flush().await
}

/// The next thing said. `None` when the other side is gone, or says what is not known here.
pub async fn hear<T: DeserializeOwned>(from: &mut (impl AsyncBufRead + Unpin)) -> Option<T> {
    let mut line = String::new();
    match from.read_line(&mut line).await {
        Ok(1..) => serde_json::from_str(&line).ok(),
        _ => None,
    }
}

/// Asks the program of the window and the icon of `data`. `None` when there is none.
///
/// A `Quit` is only answered once that program ended.
pub async fn ask(data: &Path, what: &Ask) -> Option<Answer> {
    let mut line = BufReader::new(local::connect(data, DESK).await.ok()?);
    say(line.get_mut(), what).await.ok()?;
    let answer = hear(&mut line).await;
    if *what == Ask::Quit {
        // The line only closes with the program.
        let _ = hear::<Answer>(&mut line).await;
    }
    answer
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result, ensure};

    use super::*;

    /// Catches two sides that no longer read each other, and one that hangs on what it does not
    /// know.
    #[tokio::test]
    async fn what_is_said_is_heard_line_by_line() -> Result<()> {
        let mut wire = Vec::new();
        let open = Ask::Open {
            route: "#/celular".to_owned(),
        };
        say(&mut wire, &open).await?;
        say(&mut wire, &Ask::Quit).await?;
        wire.extend_from_slice(b"{\"ask\":\"fly\"}\n");

        let mut heard = wire.as_slice();
        ensure!(hear::<Ask>(&mut heard).await.context("the first")? == open);
        ensure!(hear::<Ask>(&mut heard).await == Some(Ask::Quit));
        ensure!(hear::<Ask>(&mut heard).await.is_none());
        ensure!(hear::<Ask>(&mut heard).await.is_none());
        Ok(())
    }
}
