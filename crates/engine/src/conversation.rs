use std::future::Future;

use crate::{
    Decision, EngineError, EngineEvent, ToolReply, acp::AcpInterrupt, claude::ClaudeInterrupt,
    codex::CodexInterrupt,
};

/// One conversation with an engine, kept open across turns.
///
/// After any [`EngineError`] from [`next_event`](Self::next_event) the conversation is unusable:
/// drop it and open a new one that resumes the same session.
pub trait Conversation: Send {
    /// Starts a turn. Run this future to completion: dropping it midway leaves the conversation
    /// without knowing whether the turn began.
    fn send(&mut self, prompt: &str) -> impl Future<Output = Result<(), EngineError>> + Send;

    /// Has the next turn see this picture, a JPEG written in base64, besides what it is asked.
    /// A tool that cannot see is only asked.
    fn show(&mut self, _picture: String) {}

    /// Says something more during the running turn, without stopping it. An
    /// [`EngineEvent::Steered`] with the same `id` tells that the turn took it in; a turn that
    /// ends without it never got it, and nothing does with it later.
    fn steer(
        &mut self,
        id: &str,
        text: &str,
    ) -> impl Future<Output = Result<(), EngineError>> + Send;

    /// Waits for the next event of the running turn. Safe to cancel: no event is lost.
    fn next_event(&mut self) -> impl Future<Output = Result<EngineEvent, EngineError>> + Send;

    /// Answers a [`EngineEvent::Permission`]. A request that no longer waits is ignored.
    fn answer(
        &mut self,
        request: &str,
        decision: Decision,
    ) -> impl Future<Output = Result<(), EngineError>> + Send;

    /// Answers a [`EngineEvent::ToolRequest`]. A request that no longer waits is ignored.
    fn reply(
        &mut self,
        request: &str,
        reply: ToolReply,
    ) -> impl Future<Output = Result<(), EngineError>> + Send;

    /// A handle that can stop the running turn while another task reads its events.
    fn interrupt_handle(&self) -> InterruptHandle;
}

/// Stops whichever turn is running when [`interrupt`](Self::interrupt) is called.
#[derive(Debug, Clone)]
pub struct InterruptHandle(pub(crate) InterruptTarget);

#[derive(Debug, Clone)]
pub(crate) enum InterruptTarget {
    Claude(ClaudeInterrupt),
    Codex(CodexInterrupt),
    Acp(AcpInterrupt),
}

impl InterruptHandle {
    /// Asks the engine to stop. The turn still ends with its own `Done` event.
    ///
    /// Returns `false` when no turn was running.
    ///
    /// # Errors
    ///
    /// Fails when the engine process is gone.
    pub async fn interrupt(&self) -> Result<bool, EngineError> {
        match &self.0 {
            InterruptTarget::Claude(target) => target.interrupt().await,
            InterruptTarget::Codex(target) => target.interrupt().await,
            InterruptTarget::Acp(target) => target.interrupt().await,
        }
    }
}
