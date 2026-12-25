//! What is kept from whoever only looks and from a guest: every frame to them passes here. The
//! first know a bot is in the browser and what kind of thing it does there, never what it reads or
//! presses, and that it reached a limit, never of how much. A guest knows who is at work, and
//! nothing of what they work on nor what it costs.

use anarchy_store::Role;
use axum::extract::ws::Utf8Bytes;
use serde_json::{Map, Value};

/// The kinds of request and of work in progress whose target may quote a page. A step that was
/// done says for itself whether it was of one.
const PAGE_KINDS: [&str; 10] = [
    "web", "read", "press", "fill", "handover", "signIn", "pay", "details", "confirm", "location",
];

/// The frame without what someone in this role is not told. Most hold nothing of the kind, and go
/// as they are.
pub(crate) fn veiled(frame: Utf8Bytes, role: Role) -> Utf8Bytes {
    let guest = match role {
        Role::Guest | Role::Visitor => true,
        Role::Viewer => false,
        Role::Member | Role::Admin | Role::Owner => return frame,
    };
    let told: &[&str] = if guest {
        &["\"state\":"]
    } else {
        &[
            "\"page\":true",
            "\"approval\":{",
            "\"step\":{",
            "\"limitUsd\":",
        ]
    };
    if !told.iter().any(|mark| frame.contains(mark)) {
        return frame;
    }
    // What was just serialized is read back: failing, nothing of it goes.
    let Ok(mut value) = serde_json::from_str::<Value>(&frame) else {
        return Utf8Bytes::from_static("{}");
    };
    each(
        &mut value,
        if guest {
            nothing_of_the_work
        } else {
            no_page_nor_amount
        },
    );
    value.to_string().into()
}

fn each(value: &mut Value, veil: fn(&mut Map<String, Value>)) {
    match value {
        Value::Object(fields) => {
            veil(fields);
            fields.values_mut().for_each(|value| each(value, veil));
        }
        Value::Array(all) => all.iter_mut().for_each(|value| each(value, veil)),
        _ => {}
    }
}

fn no_page_nor_amount(fields: &mut Map<String, Value>) {
    if fields.get("state").and_then(Value::as_str) == Some("limit") {
        fields.remove("usedUsd");
        fields.remove("limitUsd");
    }
    if fields.get("page") == Some(&Value::Bool(true)) {
        blank(fields);
    }
    // What is done now, and what is asked before it is done.
    for name in ["step", "approval"] {
        if let Some(Value::Object(at)) = fields.get_mut(name)
            && of_a_page(at)
        {
            blank(at);
        }
    }
}

/// Of the state of a bot, the one part of a frame to a guest that says what it does.
fn nothing_of_the_work(fields: &mut Map<String, Value>) {
    if !fields.contains_key("agentId") {
        return;
    }
    let state = fields.get("state").and_then(Value::as_str);
    match state.unwrap_or_default() {
        "working" => {
            fields.remove("step");
        }
        "waiting" => {
            if let Some(Value::Object(asked)) = fields.get_mut("approval") {
                blank(asked);
            }
        }
        // One that ran out of money and one that failed are told alike, without the why.
        "limit" | "failed" => {
            fields.retain(|name, _| name == "agentId");
            fields.insert("state".to_owned(), "failed".into());
            fields.insert("kind".to_owned(), "other".into());
            fields.insert("message".to_owned(), "".into());
        }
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
            {"state":"waiting","approval":{"kind":"press","target":"Enviar"}},
            {"state":"waiting","approval":{"kind":"command","target":"ls"}},
            {"state":"limit","of":"agent","usedUsd":4.5,"limitUsd":5.0}]}"#,
        );
        let veiled = veiled(frame, Role::Viewer);
        for gone in ["Ana", "Enviar", "loja", "4.5", "5.0"] {
            assert!(!veiled.contains(gone), "{veiled}");
        }
        for kept in ["notas.txt", "\"ls\""] {
            assert!(veiled.contains(kept), "{veiled}");
        }
    }

    #[test]
    fn a_guest_is_told_who_is_at_work_and_not_on_what() {
        let frame = Utf8Bytes::from_static(
            r#"{"activities":[{"agentId":"a","state":"working","since":1,"step":{"kind":"read","target":"notas.txt"}},
            {"agentId":"b","state":"waiting","approval":{"kind":"command","target":"ls"}},
            {"agentId":"c","state":"limit","usedUsd":4.5,"limitUsd":5.0},
            {"agentId":"d","state":"failed","kind":"other","message":"/home/ana"},
            {"agentId":"e","state":"done","tookMs":7}]}"#,
        );
        let veiled = veiled(frame, Role::Guest);
        for gone in ["notas", "ls\"", "4.5", "5.0", "ana"] {
            assert!(!veiled.contains(gone), "{gone} in {veiled}");
        }
        for kept in ["working", "waiting", "failed", "\"tookMs\":7"] {
            assert!(veiled.contains(kept), "{veiled}");
        }
    }
}
