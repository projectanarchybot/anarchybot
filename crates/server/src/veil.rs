//! What of a page is kept from whoever only looks. They know a bot is in the browser and what kind
//! of thing it does there, never what it reads or presses: every frame to them passes here.

use axum::extract::ws::Utf8Bytes;
use serde_json::{Map, Value};

/// The kinds of request and of work in progress whose target may quote a page. A step that was
/// done says for itself whether it was of one.
const PAGE_KINDS: [&str; 10] = [
    "web", "read", "press", "fill", "handover", "signIn", "pay", "details", "confirm", "location",
];

/// The frame without what quotes a page. Most hold nothing of the kind, and go as they are.
pub(crate) fn veiled(frame: Utf8Bytes) -> Utf8Bytes {
    let may_quote = [
        "\"page\":true",
        "\"expiresAt\"",
        "\"step\":{",
        "\"waiting\"",
    ];
    if !may_quote.iter().any(|mark| frame.contains(mark)) {
        return frame;
    }
    // What was just serialized is read back: failing, nothing of it goes.
    let Ok(mut value) = serde_json::from_str::<Value>(&frame) else {
        return Utf8Bytes::from_static("{}");
    };
    veil(&mut value);
    value.to_string().into()
}

fn veil(value: &mut Value) {
    match value {
        Value::Object(fields) => {
            let done = fields.get("page") == Some(&Value::Bool(true));
            let asked = fields.contains_key("expiresAt")
                || fields.get("state").is_some_and(|state| state == "waiting");
            if done || asked && of_a_page(fields) {
                blank(fields);
            }
            if let Some(Value::Object(step)) = fields.get_mut("step")
                && of_a_page(step)
            {
                blank(step);
            }
            fields.values_mut().for_each(veil);
        }
        Value::Array(all) => all.iter_mut().for_each(veil),
        _ => {}
    }
}

fn of_a_page(fields: &Map<String, Value>) -> bool {
    let kind = fields.get("kind").and_then(Value::as_str);
    kind.is_some_and(|kind| PAGE_KINDS.contains(&kind))
}

fn blank(fields: &mut Map<String, Value>) {
    if let Some(target) = fields.get_mut("target") {
        *target = Value::String(String::new());
    }
    fields.remove("command");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_a_request_and_the_work_in_progress_lose_what_quotes_the_page() {
        let frame = Utf8Bytes::from_static(
            r#"{"steps":[{"kind":"read","target":"Pedido de Ana","page":true},{"kind":"read","target":"notas.txt"}],
            "approval":{"kind":"press","target":"Enviar","command":"loja.example","expiresAt":1},
            "activities":[{"state":"working","step":{"kind":"web","target":"loja.example"}},
            {"state":"waiting","kind":"command","target":"ls"}]}"#,
        );
        let veiled = veiled(frame);
        for gone in ["Ana", "Enviar", "loja"] {
            assert!(!veiled.contains(gone), "{veiled}");
        }
        for kept in ["notas.txt", "\"ls\""] {
            assert!(veiled.contains(kept), "{veiled}");
        }
    }
}
