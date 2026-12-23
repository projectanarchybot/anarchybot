//! Drives the Claude Code and Codex command line tools as long-lived processes.
//!
//! Both tools are reached through the same [`Conversation`] trait. Claude Code runs one process
//! per conversation ([`claude`]); Codex runs one process that serves many ([`codex`]).

pub mod claude;
pub mod codex;
mod conversation;
mod error;
mod event;
mod lines;
mod offered;
mod pool;
mod process;
mod running;
mod tool;
mod tool_call;

pub use conversation::{Conversation, InterruptHandle};
pub use error::{EngineError, ExitInfo};
pub use event::{
    AccountLimits, EngineEvent, FailureKind, QuotaWindow, TokenUsage, TurnFailure, TurnOutcome,
    TurnStatus,
};
pub use offered::{OfferedTool, ToolReply, text_property, tool_use};
pub use pool::{ClaudePool, PoolLimits};
pub use process::{Launch, StderrTail};
pub use running::{BOT_VARIABLE, Program, programs, stop};
pub use tool::{ToolOutput, run_tool};
pub use tool_call::{Action, Decision, Deed, LineChanges, Needs, ToolCall};

use std::sync::{Mutex, MutexGuard, PoisonError};

/// The tokens of a conversation from which each tool summarizes it by itself.
const CONTEXT_CEILING: u32 = 200_000;

/// Locks a mutex whose data stays valid even if another holder panicked.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
