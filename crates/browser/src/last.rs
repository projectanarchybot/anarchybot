//! What a last button would send, read from the page at this moment: asked of the person before
//! it is pressed, and read again right before pressing.

use std::{
    hash::{DefaultHasher, Hash as _, Hasher as _},
    sync::Arc,
};

use anarchy_engine::LastPress;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    BrowserError,
    act::{picture, without_secrets},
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
struct Read {
    fields: Vec<(String, String)>,
    totals: Vec<String>,
    state: String,
}

/// What pressing `button` would send from the page as it is now.
pub(crate) async fn read(page: &Page, button: Element<'_>) -> Result<LastPress, BrowserError> {
    let world = page.world(WORLD).await?;
    let backend = button.backend();
    // A button inside a frame has no place in the world apart: it is read in the frame's own.
    let apart = json!({"backendNodeId": backend, "executionContextId": world});
    let node = match page.call("DOM.resolveNode", apart).await {
        Ok(node) => node,
        Err(_) => {
            page.call("DOM.resolveNode", json!({"backendNodeId": backend}))
                .await?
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
    let found = answered["result"]["value"].take();
    let url = page.place().await?.url;
    let picture = picture(Surface::Own(page)).await?.picture;
    Ok(last_press(found, &url, button, &page.known(), picture))
}

/// The same, asked of the extension that holds the tab, which runs the same script.
pub(crate) async fn of_tab(tab: &Arc<Tab>, button: Element<'_>) -> Result<LastPress, BrowserError> {
    let node = button.backend();
    let found = tab.ask(Wanted::Last { node }).await?;
    let picture = picture(Surface::Given(tab)).await?.picture;
    Ok(last_press(found, &tab.url(), button, &tab.known(), picture))
}

fn last_press(
    found: Value,
    url: &str,
    button: Element<'_>,
    known: &Known,
    picture: Option<String>,
) -> LastPress {
    let found: Read = serde_json::from_value(found).unwrap_or_default();
    let scrubbed = |text: &str| known.scrub(text).into_owned();
    let mut hasher = DefaultHasher::new();
    (without_secrets(url), button.label(), &found.state).hash(&mut hasher);
    LastPress {
        rows: found
            .fields
            .iter()
            .map(|(label, value)| (scrubbed(label), scrubbed(value)))
            .collect(),
        total: amount_of(&found.totals),
        stamp: format!("{:016x}", hasher.finish()),
        picture,
    }
}
