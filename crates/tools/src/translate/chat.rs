//! What a request of the Responses API says in the words of Chat Completions, and what comes back
//! in the words of the first, both as their public references describe them.

use std::collections::{BTreeMap, HashMap};

use serde_json::{Map, Value, json};

/// How a function the service was given is called back.
#[derive(Debug, Clone, Default)]
pub(super) struct Named {
    namespace: Option<String>,
    name: String,
    /// It takes text of its own rather than fields.
    free: bool,
}

pub(super) type Names = HashMap<String, Named>;

/// The request to the service, and what its functions stand for.
pub(super) fn request(asked: &Value) -> (Value, Names) {
    let mut messages = Vec::new();
    if let Some(told) = asked["instructions"]
        .as_str()
        .filter(|told| !told.is_empty())
    {
        messages.push(json!({"role": "system", "content": told}));
    }
    for item in asked["input"].as_array().into_iter().flatten() {
        add(&mut messages, item);
    }
    let mut names = Names::new();
    let mut tools = Vec::new();
    for tool in asked["tools"].as_array().into_iter().flatten() {
        offer(tool, None, &mut tools, &mut names);
    }
    let mut chat = json!({
        "model": asked["model"],
        "messages": messages,
        "stream": true,
        "stream_options": {"include_usage": true},
    });
    if !tools.is_empty() {
        chat["tools"] = tools.into();
    }
    (chat, names)
}

/// Adds one item of the conversation. What has no counterpart, like reasoning, is left out.
fn add(messages: &mut Vec<Value>, item: &Value) {
    let text = |name: &str| item[name].as_str().unwrap_or_default();
    match item["type"].as_str().unwrap_or("message") {
        "message" => {
            let role = match text("role") {
                "developer" | "system" => "system",
                "assistant" => "assistant",
                _ => "user",
            };
            messages.push(json!({"role": role, "content": content(&item["content"])}));
        }
        kind @ ("function_call" | "custom_tool_call") => {
            let arguments = if kind == "function_call" {
                text("arguments").to_owned()
            } else {
                json!({"input": text("input")}).to_string()
            };
            let name = match item["namespace"].as_str() {
                Some(namespace) => format!("{namespace}__{}", text("name")),
                None => text("name").to_owned(),
            };
            let call = json!({"id": text("call_id"), "type": "function",
                "function": {"name": name, "arguments": arguments}});
            // The calls of one answer are one message, with what it said before them.
            match messages.last_mut() {
                Some(last) if last["role"] == "assistant" => {
                    match last["tool_calls"].as_array_mut() {
                        Some(calls) => calls.push(call),
                        None => last["tool_calls"] = json!([call]),
                    }
                }
                _ => messages.push(json!({"role": "assistant", "content": null,
                    "tool_calls": [call]})),
            }
        }
        "function_call_output" | "custom_tool_call_output" => {
            let said = match &item["output"] {
                Value::String(said) => Value::from(said.as_str()),
                parts => content(parts),
            };
            messages
                .push(json!({"role": "tool", "tool_call_id": text("call_id"), "content": said}));
        }
        _ => {}
    }
}

/// Text alone as one string, which every service takes, and with images as parts.
fn content(parts: &Value) -> Value {
    let parts = parts.as_array().map_or(&[][..], Vec::as_slice);
    let image = |part: &Value| part["image_url"].as_str().map(str::to_owned);
    if parts.iter().all(|part| image(part).is_none()) {
        let texts: Vec<_> = parts
            .iter()
            .filter_map(|part| part["text"].as_str())
            .collect();
        return texts.join("\n\n").into();
    }
    parts
        .iter()
        .filter_map(|part| match image(part) {
            Some(url) => Some(json!({"type": "image_url", "image_url": {"url": url}})),
            None => part["text"]
                .as_str()
                .map(|text| json!({"type": "text", "text": text})),
        })
        .collect()
}

/// Gives the service one tool, or each of a group of them. What only the service of Codex can
/// run is left out.
fn offer(tool: &Value, namespace: Option<&str>, tools: &mut Vec<Value>, names: &mut Names) {
    let name = tool["name"].as_str().unwrap_or_default();
    let free = match tool["type"].as_str() {
        Some("function") => false,
        Some("custom") => true,
        Some("namespace") => {
            for one in tool["tools"].as_array().into_iter().flatten() {
                offer(one, Some(name), tools, names);
            }
            return;
        }
        _ => return,
    };
    let called = match namespace {
        Some(namespace) => format!("{namespace}__{name}"),
        None => name.to_owned(),
    };
    let parameters = if free {
        json!({"type": "object", "properties": {"input": {"type": "string"}},
            "required": ["input"]})
    } else {
        tool["parameters"].clone()
    };
    tools.push(json!({"type": "function", "function": {
        "name": called, "description": tool["description"], "parameters": parameters,
    }}));
    let namespace = namespace.map(str::to_owned);
    let name = name.to_owned();
    names.insert(
        called,
        Named {
            namespace,
            name,
            free,
        },
    );
}

#[derive(Debug, Default)]
struct Call {
    id: String,
    name: String,
    arguments: String,
}

/// One answer of the service as it arrives.
#[derive(Debug)]
pub(super) struct Reply {
    names: Names,
    started: bool,
    text: String,
    calls: BTreeMap<u64, Call>,
    usage: Option<Value>,
    /// The service said why it stopped.
    finished: bool,
    /// Nothing more is to be told.
    over: bool,
}

const RESPONSE: &str = "resp_translated";
const MESSAGE: &str = "msg_translated";

impl Reply {
    pub(super) fn new(names: Names) -> Self {
        Self {
            names,
            started: false,
            text: String::new(),
            calls: BTreeMap::new(),
            usage: None,
            finished: false,
            over: false,
        }
    }

    /// Takes the data of one event of the stream and gives the events it makes.
    pub(super) fn chunk(&mut self, data: &str) -> Vec<Value> {
        if data == "[DONE]" {
            self.finished = true;
            return self.end();
        }
        let Ok(chunk) = serde_json::from_str::<Value>(data) else {
            return Vec::new();
        };
        if self.over {
            return Vec::new();
        }
        let mut events = Vec::new();
        if !self.started {
            self.started = true;
            events.push(json!({"type": "response.created", "response": {"id": RESPONSE}}));
        }
        if let Some(error) = chunk.get("error").filter(|error| !error.is_null()) {
            self.over = true;
            let code = error["code"].as_str().or_else(|| error["type"].as_str());
            let failed = json!({"code": code.unwrap_or("server_error"),
                "message": error["message"]});
            events.push(json!({"type": "response.failed",
                "response": {"id": RESPONSE, "error": failed}}));
            return events;
        }
        if let Some(usage) = chunk.get("usage").filter(|usage| !usage.is_null()) {
            self.usage = Some(usage_of(usage));
        }
        let choice = &chunk["choices"][0];
        self.finished |= choice["finish_reason"].is_string();
        let delta = &choice["delta"];
        if let Some(text) = delta["content"].as_str().filter(|text| !text.is_empty()) {
            if self.text.is_empty() {
                events.push(item("response.output_item.added", 0, message(&[])));
            }
            self.text.push_str(text);
            events.push(
                json!({"type": "response.output_text.delta", "item_id": MESSAGE,
                "output_index": 0, "content_index": 0, "delta": text}),
            );
        }
        for (position, part) in delta["tool_calls"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            let index = part["index"].as_u64().unwrap_or(position as u64);
            let call = self.calls.entry(index).or_default();
            if let Some(id) = part["id"].as_str().filter(|id| !id.is_empty()) {
                id.clone_into(&mut call.id);
            }
            let function = &part["function"];
            call.name
                .push_str(function["name"].as_str().unwrap_or_default());
            call.arguments
                .push_str(function["arguments"].as_str().unwrap_or_default());
        }
        events
    }

    /// What is told when the service stops. Nothing when it did not get to its end.
    pub(super) fn end(&mut self) -> Vec<Value> {
        if self.over || !self.finished {
            return Vec::new();
        }
        self.over = true;
        let mut events = Vec::new();
        let done = "response.output_item.done";
        if !self.text.is_empty() {
            let whole = json!({"type": "output_text", "text": self.text});
            events.push(item(done, 0, message(&[whole])));
        }
        for (index, call) in std::mem::take(&mut self.calls) {
            let id = if call.id.is_empty() {
                format!("call_{index}")
            } else {
                call.id
            };
            let named = self
                .names
                .get(&call.name)
                .cloned()
                .unwrap_or_else(|| Named {
                    name: call.name.clone(),
                    ..Named::default()
                });
            let mut told = Map::new();
            told.insert("call_id".to_owned(), id.into());
            told.insert("name".to_owned(), named.name.into());
            if let Some(namespace) = named.namespace {
                told.insert("namespace".to_owned(), namespace.into());
            }
            if named.free {
                let input = serde_json::from_str::<Value>(&call.arguments)
                    .ok()
                    .and_then(|arguments| arguments["input"].as_str().map(str::to_owned));
                told.insert("type".to_owned(), "custom_tool_call".into());
                told.insert("input".to_owned(), input.unwrap_or(call.arguments).into());
            } else {
                told.insert("type".to_owned(), "function_call".into());
                told.insert("arguments".to_owned(), call.arguments.into());
            }
            events.push(item(done, index + 1, told.into()));
        }
        let mut response = json!({"id": RESPONSE});
        if let Some(usage) = self.usage.take() {
            response["usage"] = usage;
        }
        events.push(json!({"type": "response.completed", "response": response}));
        events
    }
}

fn item(kind: &str, index: u64, item: Value) -> Value {
    json!({"type": kind, "output_index": index, "item": item})
}

fn message(content: &[Value]) -> Value {
    json!({"type": "message", "id": MESSAGE, "role": "assistant", "content": content})
}

fn usage_of(usage: &Value) -> Value {
    let count = |value: &Value| value.as_u64().unwrap_or_default();
    let input = count(&usage["prompt_tokens"]);
    let output = count(&usage["completion_tokens"]);
    json!({
        "input_tokens": input,
        "input_tokens_details": {
            "cached_tokens": count(&usage["prompt_tokens_details"]["cached_tokens"]),
        },
        "output_tokens": output,
        "output_tokens_details": {
            "reasoning_tokens": count(&usage["completion_tokens_details"]["reasoning_tokens"]),
        },
        "total_tokens": input + output,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_conversation_with_tools_is_said_the_older_way() {
        let asked = json!({"model": "m", "instructions": "Be brief.", "input": [
            {"type": "message", "role": "user", "content": [{"type": "input_text", "text": "a"}]},
            {"type": "reasoning", "summary": []},
            {"type": "message", "role": "assistant",
                "content": [{"type": "output_text", "text": "b"}]},
            {"type": "function_call", "call_id": "1", "name": "run", "arguments": "{}"},
            {"type": "custom_tool_call", "call_id": "2", "name": "patch", "input": "x"},
            {"type": "function_call_output", "call_id": "1", "output": "ok"},
        ], "tools": [
            {"type": "function", "name": "run", "parameters": {"type": "object"}},
            {"type": "namespace", "name": "team", "tools": [{"type": "custom", "name": "patch"}]},
            {"type": "web_search"},
        ]});

        let (chat, names) = request(&asked);

        let roles: Vec<_> = chat["messages"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|message| message["role"].as_str().unwrap_or_default())
            .collect();
        assert_eq!(roles, ["system", "user", "assistant", "tool"]);
        assert_eq!(chat["messages"][2]["content"], "b");
        assert_eq!(
            chat["messages"][2]["tool_calls"][1]["function"]["arguments"],
            r#"{"input":"x"}"#
        );
        assert_eq!(chat["tools"].as_array().map(Vec::len), Some(2));
        assert!(names["team__patch"].free);
    }

    #[test]
    fn an_answer_is_told_as_it_arrives_and_ends_once() {
        let named = Named {
            namespace: Some("team".to_owned()),
            name: "patch".to_owned(),
            free: true,
        };
        let mut reply = Reply::new(Names::from([("team__patch".to_owned(), named)]));
        let mut events = Vec::new();
        for chunk in [
            json!({"choices": [{"delta": {"content": "Hi"}}]}),
            json!({"choices": [{"delta": {"tool_calls": [
                {"index": 0, "id": "c", "function": {"name": "team__patch", "arguments": "{\"inp"}},
            ]}}]}),
            json!({"choices": [{"delta": {"tool_calls": [
                {"index": 0, "function": {"arguments": "ut\":\"y\"}"}},
            ]}, "finish_reason": "tool_calls"}]}),
            json!({"choices": [], "usage": {"prompt_tokens": 3, "completion_tokens": 2}}),
        ] {
            events.extend(reply.chunk(&chunk.to_string()));
        }
        events.extend(reply.chunk("[DONE]"));
        events.extend(reply.end());

        let kinds: Vec<_> = events
            .iter()
            .map(|event| event["type"].as_str().unwrap_or_default())
            .collect();
        assert_eq!(
            kinds,
            [
                "response.created",
                "response.output_item.added",
                "response.output_text.delta",
                "response.output_item.done",
                "response.output_item.done",
                "response.completed",
            ]
        );
        assert_eq!(events[4]["item"]["input"], "y");
        assert_eq!(events[4]["item"]["namespace"], "team");
        assert_eq!(events[5]["response"]["usage"]["total_tokens"], 5);
    }

    #[test]
    fn an_answer_cut_short_is_left_without_an_end() {
        let mut reply = Reply::new(Names::new());
        let chunk = json!({"choices": [{"delta": {"content": "half"}}]});

        reply.chunk(&chunk.to_string());

        assert!(reply.end().is_empty());
    }
}
