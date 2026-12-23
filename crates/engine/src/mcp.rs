//! Our side of the protocol of tools (MCP), whichever way an engine reaches it: Claude Code over
//! its control protocol, the tools of the Agent Client Protocol over a program that carries it.

use serde_json::{Value, json};

use crate::{OfferedTool, ToolReply};

/// The name our server of tools goes by.
pub(crate) const SERVER: &str = "team";

/// The answer to a message that needs no one else. `None` for the use of a tool, which waits for
/// what the tool answers. `more` adds to the telling of a tool what only one client reads.
pub(crate) fn answer(
    method: &str,
    params: &Value,
    offered: &[OfferedTool],
    more: impl Fn(&OfferedTool, &mut Value),
) -> Option<Value> {
    Some(match method {
        "initialize" => json!({
            "protocolVersion": params["protocolVersion"],
            "capabilities": {"tools": {}},
            "serverInfo": {"name": SERVER, "version": env!("CARGO_PKG_VERSION")},
        }),
        "tools/list" => {
            let tools: Vec<_> = offered
                .iter()
                .map(|tool| {
                    let mut told = json!({
                        "name": tool.name,
                        "description": tool.description,
                        "inputSchema": tool.input_schema,
                    });
                    more(tool, &mut told);
                    told
                })
                .collect();
            json!({"tools": tools})
        }
        "tools/call" => return None,
        _ => json!({}),
    })
}

/// What the use of a tool answered, as the protocol says it.
pub(crate) fn result(reply: ToolReply) -> Value {
    let mut content = vec![json!({"type": "text", "text": reply.text})];
    if let Some(picture) = reply.picture {
        content.push(json!({"type": "image", "data": picture, "mimeType": "image/jpeg"}));
    }
    json!({"content": content, "isError": !reply.ok})
}
