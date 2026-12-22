//! The tools of our own that one turn offers its engine: those of the connectors of the agent, and
//! the web request with its secrets. Their use is judged like any other, and done here.

use std::{
    collections::{HashMap, HashSet},
    hash::{DefaultHasher, Hash, Hasher},
    sync::Arc,
};

use anarchy_engine::{Action, OfferedTool, ToolCall, ToolReply};
use anarchy_store::Agent;
use anarchy_tools::{Http, REQUEST_TOOL, SecretRequest, request_tool, text::slug};

use crate::{Inner, connectors::Link, log, vault::Secret};

/// The longest name a tool is offered by, leaving room for what the engine puts before it.
const LONGEST_NAME: usize = 48;
const MOST_TOOLS: usize = 128;

/// Empty for an agent without connectors or secrets, which then pays for none of this.
#[derive(Debug)]
pub(crate) struct Toolbox {
    offered: Arc<[OfferedTool]>,
    connected: HashMap<String, (Arc<Link>, String)>,
    secrets: Vec<(String, Secret)>,
    http: Http,
}

/// One use of one of these tools, ready to be done.
pub(crate) enum Use {
    Connector {
        link: Arc<Link>,
        tool: String,
        arguments: serde_json::Value,
    },
    Request {
        request: SecretRequest,
        toolbox: Arc<Toolbox>,
    },
}

impl Use {
    pub(crate) async fn run(self) -> ToolReply {
        match self {
            Self::Connector {
                link,
                tool,
                arguments,
            } => match link.server.call(&tool, &arguments).await {
                Ok(reply) => reply,
                Err(error) => ToolReply::failed(format!("{}: {error}.", link.name)),
            },
            Self::Request { request, toolbox } => {
                let secrets: Vec<_> = toolbox
                    .secrets
                    .iter()
                    .map(|(name, value)| (name.as_str(), value.expose()))
                    .collect();
                request.send(&toolbox.http, &secrets).await
            }
        }
    }
}

impl Toolbox {
    pub(crate) fn offered(&self) -> Arc<[OfferedTool]> {
        Arc::clone(&self.offered)
    }

    /// Tells one set of tools from another. Empty when there are none.
    pub(crate) fn fingerprint(&self) -> String {
        if self.offered.is_empty() {
            return String::new();
        }
        let mut hasher = DefaultHasher::new();
        for tool in &*self.offered {
            tool.name.hash(&mut hasher);
            tool.description.hash(&mut hasher);
            tool.input_schema.to_string().hash(&mut hasher);
        }
        format!("{:016x}", hasher.finish())
    }

    /// Says what a use of one of these tools does, in the words the policy judges. Any other is
    /// left as it is.
    pub(crate) fn describe(&self, call: &mut ToolCall) {
        if call.action != Action::Other {
            return;
        }
        if let Some((link, tool)) = self.connected.get(&call.tool) {
            call.action = Action::Connector {
                connector: link.name.clone(),
                tool: tool.clone(),
            };
        } else if self.is_request(&call.tool)
            && let Ok(request) = SecretRequest::parse(&call.input)
        {
            call.action = Action::SecretRequest {
                line: request.line(),
                written: request.written(),
            };
        }
    }

    fn is_request(&self, tool: &str) -> bool {
        tool == REQUEST_TOOL && !self.secrets.is_empty()
    }

    /// What a use would do, or why it cannot be done.
    pub(crate) fn prepare(self: &Arc<Self>, call: &ToolCall) -> Result<Use, ToolReply> {
        if let Some((link, tool)) = self.connected.get(&call.tool) {
            return Ok(Use::Connector {
                link: Arc::clone(link),
                tool: tool.clone(),
                arguments: call.input.clone(),
            });
        }
        if !self.is_request(&call.tool) {
            return Err(ToolReply::failed("There is no such tool."));
        }
        let request = SecretRequest::parse(&call.input).map_err(ToolReply::failed)?;
        Ok(Use::Request {
            request,
            toolbox: Arc::clone(self),
        })
    }
}

/// A name from the connector and the tool that no other has.
fn name_of(connector: &str, tool: &str, taken: &mut HashSet<String>) -> String {
    let mut name = [slug(connector), slug(tool)].join("_");
    // Ascii only, so any place is a boundary.
    name.truncate(LONGEST_NAME);
    let name = name.trim_matches('_');
    let name = if name.is_empty() { "tool" } else { name };
    let mut unique = name.to_owned();
    let mut number = 1;
    while !taken.insert(unique.clone()) {
        number += 1;
        let suffix = format!("_{number}");
        let room = LONGEST_NAME - suffix.len();
        unique = format!("{}{suffix}", &name[..name.len().min(room)]);
    }
    unique
}

impl Inner {
    /// What a turn of this agent offers. Without `wait`, only what is already known.
    pub(crate) async fn toolbox(self: &Arc<Self>, agent: &Agent, wait: bool) -> Arc<Toolbox> {
        let mut secrets = Vec::new();
        match self.store.granted(agent.id.clone()).await {
            Ok(granted) => {
                for (id, name, sealed) in granted {
                    let value = self
                        .accounts
                        .vault()
                        .and_then(|vault| vault.unseal(&format!("secret:{id}"), &sealed));
                    match value {
                        Ok(value) => secrets.push((name, value)),
                        Err(error) => log("could not read a secret", &error),
                    }
                }
            }
            Err(error) => log("could not read the secrets of an agent", &error),
        }
        let mut offered = Vec::new();
        let mut taken = HashSet::new();
        if !secrets.is_empty() {
            let names: Vec<_> = secrets.iter().map(|(name, _)| name.as_str()).collect();
            offered.push(request_tool(&names));
            taken.insert(REQUEST_TOOL.to_owned());
        }
        let mut connected = HashMap::new();
        for id in &agent.profile.tools.connectors {
            let Some((link, tools)) = self.tools_of(id, wait).await else {
                continue;
            };
            let room = MOST_TOOLS.saturating_sub(offered.len());
            for tool in tools.iter().take(room) {
                let name = name_of(&link.name, &tool.name, &mut taken);
                offered.push(OfferedTool {
                    name: name.clone(),
                    description: format!("[{}] {}", link.name, tool.description),
                    input_schema: tool.input_schema.clone(),
                });
                connected.insert(name, (Arc::clone(&link), tool.name.clone()));
            }
        }
        Arc::new(Toolbox {
            offered: offered.into(),
            connected,
            secrets,
            http: self.connectors.http.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_safe_short_and_never_repeated() {
        let mut taken = HashSet::new();
        let long = "x".repeat(80);

        let names = [
            name_of("Meu CRM", "search.pages", &mut taken),
            name_of("Meu  CRM!", "search pages", &mut taken),
            name_of(&long, "a", &mut taken),
            name_of(&long, "b", &mut taken),
            name_of("✓", "✓", &mut taken),
        ];

        assert_eq!(names[0], "meu_crm_search_pages");
        assert_eq!(names[1], "meu_crm_search_pages_2");
        assert_eq!(names[2].len(), LONGEST_NAME);
        assert!(names[3].ends_with("_2") && names[3].len() == LONGEST_NAME);
        assert_eq!(names[4], "tool");
    }
}
