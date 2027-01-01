//! Drives Claude Code, Codex and other command line tools as long-lived processes.
//!
//! All are reached through the same [`Conversation`] trait. Claude Code runs one process per
//! conversation ([`claude`]); Codex runs one process that serves many ([`codex`]); the others
//! speak the Agent Client Protocol, one process per conversation ([`acp`]).

pub mod acp;
pub mod claude;
pub mod codex;
mod conversation;
mod dialogue;
mod error;
mod event;
mod lines;
mod mcp;
mod offer;
mod offered;
mod pool;
mod process;
mod rpc;
mod running;
mod tool;
mod tool_call;

pub use conversation::{Conversation, InterruptHandle};
pub use dialogue::Dialogue;
pub use error::{EngineError, ExitInfo};
pub use event::{
    AccountLimits, EngineEvent, FailureKind, QuotaWindow, TokenUsage, TurnFailure, TurnOutcome,
    TurnStatus,
};
pub use mcp::{answer as answer_as_tools, result as tool_result};
pub use offer::ModelOffer;
pub use offered::{OfferedTool, ToolReply, text_property, tool_use};
pub use pool::{ClaudePool, PoolLimits};
pub use process::{Launch, StderrTail};
pub use running::{BOT_VARIABLE, Program, look_through, programs, stop};
pub use tool::{ToolOutput, run_tool};
pub use tool_call::{
    Action, Bill, Decision, Deed, LastPress, LineChanges, Needs, SiteAsk, SiteDeed, ToolCall,
};

use std::sync::{Mutex, MutexGuard, PoisonError};

/// The tokens of a conversation from which each tool summarizes it by itself.
const CONTEXT_CEILING: u32 = 200_000;

/// Locks a mutex whose data stays valid even if another holder panicked.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
