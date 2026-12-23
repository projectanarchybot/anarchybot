//! JSON-RPC by lines, as Codex and the tools of the Agent Client Protocol speak it. Codex leaves
//! out the field that names the version; the others require it.

use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

/// What names the version, where the other side wants it.
pub(crate) const VERSION: Option<&str> = Some("2.0");

/// The codes the protocol gives to what goes wrong.
pub(crate) const PARSE_ERROR: i64 = -32700;
pub(crate) const UNKNOWN_METHOD: i64 = -32601;
pub(crate) const BAD_PARAMS: i64 = -32602;
pub(crate) const FAILED: i64 = -32603;

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct RpcError {
    pub(crate) code: i64,
    #[serde(default)]
    pub(crate) message: String,
}

#[derive(Serialize)]
pub(crate) struct Request<'a, P> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) jsonrpc: Option<&'static str>,
    pub(crate) id: u64,
    pub(crate) method: &'static str,
    pub(crate) params: &'a P,
}

#[derive(Serialize)]
pub(crate) struct Notification<'a, P> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) jsonrpc: Option<&'static str>,
    pub(crate) method: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) params: Option<&'a P>,
}

#[derive(Serialize)]
pub(crate) struct Answer<'a, R> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) jsonrpc: Option<&'static str>,
    pub(crate) id: &'a RawValue,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) result: Option<R>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) error: Option<RpcError>,
}

/// A line that arrived: a request, a notification or a reply.
#[derive(Debug, Deserialize)]
pub(crate) struct Incoming<'a> {
    #[serde(default, borrow)]
    pub(crate) id: Option<&'a RawValue>,
    #[serde(default)]
    pub(crate) method: Option<String>,
    #[serde(default, borrow)]
    pub(crate) params: Option<&'a RawValue>,
    #[serde(default, borrow)]
    pub(crate) result: Option<&'a RawValue>,
    #[serde(default)]
    pub(crate) error: Option<RpcError>,
}
