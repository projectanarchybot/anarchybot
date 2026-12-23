//! What a last button would send, read from the page at this moment: asked of the person before
//! it is pressed, and read again right before pressing.

use std::hash::{DefaultHasher, Hash as _, Hasher as _};

use anarchy_engine::LastPress;
use serde::Deserialize;
use serde_json::json;

use crate::{
    BrowserError,
    act::{picture, without_secrets},
    dom::Element,
    fill::{SCRIPT, WORLD},
    money::amount_of,
    page::Page,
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
    let answered = page
        .call(
            "Runtime.callFunctionOn",
            json!({
                "objectId": object, "functionDeclaration": SCRIPT,
                "arguments": [{"value": {"want": "last"}}, {"objectId": object}],
                "returnByValue": true,
            }),
        )
        .await?;
    let found: Read =
        serde_json::from_value(answered["result"]["value"].clone()).unwrap_or_default();
    let known = page.known();
    let scrubbed = |text: &str| known.scrub(text).into_owned();
    let url = without_secrets(&page.place().await?.url);
    let mut hasher = DefaultHasher::new();
    (&url, button.label(), &found.state).hash(&mut hasher);
    Ok(LastPress {
        rows: found
            .fields
            .iter()
            .map(|(label, value)| (scrubbed(label), scrubbed(value)))
            .collect(),
        total: amount_of(&found.totals),
        stamp: format!("{:016x}", hasher.finish()),
        picture: picture(page).await?.picture,
    })
}
