//! The number of what an app and the server say to each other. Each side says the one it speaks and
//! the oldest one it still takes: the screen in `web/src/lib/protocol.ts`, whose types are the
//! contract, and this server here. An app says its own in `start`, the server in `welcome` and, to
//! whoever has not entered yet, at [`PATH`].

use axum::{
    http::header,
    response::{IntoResponse, Response},
};
use serde::Serialize;

/// The contract this server speaks.
const SPEAKS: u32 = 1;
/// The oldest contract of an app it still takes. Moved only when the contract it leaves behind was
/// published more than six months before.
pub(crate) const LEAST: u32 = 1;
/// The close code of an app too old for this server. It never changes: the oldest app has to know it.
/// Entered apps stay entered, so it is not the code of an ended session.
pub(crate) const TOO_OLD: u16 = 4426;
/// Answered with [`NUMBERS`] alone, with no session. It never changes.
pub(crate) const PATH: &str = "/contract";

#[derive(Debug, Clone, Copy, Serialize)]
pub(crate) struct Numbers {
    contract: u32,
    least: u32,
}

pub(crate) const NUMBERS: Numbers = Numbers {
    contract: SPEAKS,
    least: LEAST,
};

/// An app that says nothing of its contract is one of before there were numbers.
pub(crate) fn unsaid() -> u32 {
    1
}

pub(crate) async fn numbers() -> Response {
    let said = serde_json::to_string(&NUMBERS).unwrap_or_default();
    ([(header::CONTENT_TYPE, "application/json")], said).into_response()
}
