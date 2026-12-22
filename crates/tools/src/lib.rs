//! What the server asks of the network: the tools of connectors, which are MCP servers, a web
//! request that uses secrets the agent never sees, and the notices to push services and to
//! Telegram. It knows nothing of where any of it is kept.

mod http;
mod mcp;
mod pass;
mod ports;
mod push;
mod scrub;
mod secret_request;
mod service;
mod sse;
mod telegram;
pub mod text;

pub use anarchy_engine::{OfferedTool, ToolReply};
pub use http::{Address, BadAddress, Http};
pub use mcp::{McpError, McpServer, McpTool};
pub use pass::{bridge, drop_hop_by_hop, send_over};
pub use ports::listening;
pub use push::{BadSubscription, Delivery, PushError, PushMessage, Subscription, VapidKey};
pub use scrub::Scrubber;
pub use secret_request::{REQUEST_TOOL, SecretRequest, request_tool};
pub use service::{ServiceProblem, check_service, usable_model};
pub use telegram::{
    Bot, Button, Incoming, MESSAGE_LIMIT, Press, TELEGRAM_API, TelegramError, Update, fits,
    within_limit,
};
