//! The tools the server offers the agents: those of connectors, which are MCP servers, and a web
//! request that uses secrets the agent never sees. It knows nothing of where either is kept.

mod http;
mod mcp;
mod scrub;
mod secret_request;
mod service;
mod sse;
pub mod text;

pub use anarchy_engine::{OfferedTool, ToolReply};
pub use http::{Address, BadAddress, Http};
pub use mcp::{McpError, McpServer, McpTool};
pub use scrub::Scrubber;
pub use secret_request::{REQUEST_TOOL, SecretRequest, request_tool};
pub use service::{ServiceProblem, check_service, usable_model};
