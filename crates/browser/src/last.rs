//! What a last button would send, read from the page at this moment: asked of the person before
//! it is pressed, and read again right before pressing.

use std::{
    hash::{DefaultHasher, Hash as _, Hasher as _},
    sync::Arc,
};

use anarchy_engine::{Bill, LastPress};
use serde::Deserialize;
use serde_json::json;

use crate::{
    BrowserError,
    act::{BOT_WIDTH, picture, without_secrets},
    bill::bill as bill_of,
    dom::Element,
    fill::{SCRIPT, WORLD},
    given::{Tab, Wanted},
    hush::Known,
    money::amount_of,
    page::Page,
    surface::Surface,
};

/// What the script found: the fields filled in, the lines that say a total, and all that would
/// be sent with what the page shows of money.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Read {
    fields: Vec<(String, String)>,
    totals: Vec<String>,
    state: String,
    /// The lines of the page that name a sum.
    money: Vec<String>,
    /// All the form says, absent when it is too much to look through.
    said: Option<String>,
    /// Whether something only the person types is still to be typed.
    asks_secret: bool,
}

/// What pressing `button` would send from the page as it is now.
pub(crate) async fn read(page: &Page, button: Element<'_>) -> Result<LastPress, BrowserError> {
    let (found, url, bill) = looked(page, button).await?;
    let picture = picture(Surface::Own(page), BOT_WIDTH).await?.picture;
    let known = page.known();
    Ok(last_press(
        found,
        &url,
        &button.label(),
        &known,
        picture,
        bill,
    ))
}

/// What the script finds around `button`, the address it was found at and what a press would pay.
pub(crate) async fn looked(
    page: &Page,
    button: Element<'_>,
) -> Result<(Read, String, Option<Bill>), BrowserError> {
    let world = page.world(WORLD).await?;
    let backend = button.backend();
    // A button inside a frame has no place in the world apart: it is read in the frame's own.
    let apart = json!({"backendNodeId": backend, "executionContextId": world});
    let (node, framed) = match page.call("DOM.resolveNode", apart).await {
        Ok(node) => (node, false),
        Err(_) => {
            let own = json!({"backendNodeId": backend});
            (page.call("DOM.resolveNode", own).await?, true)
        }
    };
    let object = &node["object"]["objectId"];
    let mut answered = page
        .call(
            "Runtime.callFunctionOn",
            json!({
                "objectId": object, "functionDeclaration": SCRIPT,
                "arguments": [{"value": {"want": "last"}}, {"objectId": object}],
                "returnByValue": true,
            }),
        )
        .await?;
    let mut found: Read =
        serde_json::from_value(answered["result"]["value"].take()).unwrap_or_default();
    // What is in a frame is of another page than the address says.
    if framed {
        found.said = None;
    }
    let url = page.place().await?.url;
    let label = button.label();
    let bill = found
        .said
        .as_deref()
        .filter(|_| !found.asks_secret)
        .and_then(|said| bill_of(&url, &label, &found.totals, &found.money, said));
    Ok((found, url, bill))
}

/// The same, asked of the extension that holds the tab, which runs the same script.
pub(crate) async fn of_tab(tab: &Arc<Tab>, button: Element<'_>) -> Result<LastPress, BrowserError> {
    let node = button.backend();
    let found = tab.ask(Wanted::Last { node }).await?;
    let found = serde_json::from_value(found).unwrap_or_default();
    let picture = picture(Surface::Given(tab), BOT_WIDTH).await?.picture;
    // A tab the person gave is theirs to pay on: no bill is read of it.
    let (url, label) = (tab.url(), button.label());
    Ok(last_press(found, &url, &label, &tab.known(), picture, None))
}

fn last_press(
    found: Read,
    url: &str,
    label: &str,
    known: &Known,
    picture: Option<String>,
    bill: Option<Bill>,
) -> LastPress {
    let scrubbed = |text: &str| known.scrub(text).into_owned();
    let mut hasher = DefaultHasher::new();
    (without_secrets(url), label, &found.state, &bill).hash(&mut hasher);
    LastPress {
        rows: found
            .fields
            .iter()
            .map(|(label, value)| (scrubbed(label), scrubbed(value)))
            .collect(),
        total: amount_of(&found.totals),
        stamp: format!("{:016x}", hasher.finish()),
        picture,
        bill,
    }
}
