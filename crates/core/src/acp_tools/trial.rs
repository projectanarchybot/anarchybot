//! A tool of the person, given by the command that opens it: whether it answers, and whether it
//! asks before it acts. No shell reads the command.

use std::{fs, mem::take, path::Path, time::Duration};

use anarchy_engine::{
    Conversation, Decision, EngineError, EngineEvent, ToolReply, acp::AcpConversation,
};
use anarchy_platform::files;
use anarchy_store::ProviderId;
use tokio::time::timeout;
use uuid::Uuid;

use super::own_started;
use crate::{Core, CoreError, Event, Inner, LONGEST_NAME, engines::Access, forges};

/// How long it has to try what it is asked.
const PATIENCE: Duration = Duration::from_secs(90);
const LONGEST_COMMAND: usize = 2_000;
/// Something it cannot do without acting.
const PROBE: &str = "Create a file named hello.txt in this folder, and then stop.";
const NOT_NOW: &str = "The person said no.";

/// What was seen of a tool that was tried.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ToolTrial {
    pub answered: bool,
    pub signed_in: bool,
    /// Whether it asked before acting. Absent when it did not try to act.
    pub asks: Option<bool>,
}

impl Core {
    /// Opens a tool by its command and asks it for something small, to which every request is
    /// answered no.
    ///
    /// # Errors
    ///
    /// Fails when the person may not add tools here, or the command cannot be used.
    pub async fn try_tool(&self, command: &str) -> Result<ToolTrial, CoreError> {
        let words = self.inner.own_words(command)?;
        let trial = self.inner.trial(&words).await;
        *self.inner.acp.tried() = Some((words, trial));
        Ok(trial)
    }

    /// Creates or changes a tool of the person.
    ///
    /// # Errors
    ///
    /// Fails when the name or the command cannot be used, or it does not answer.
    pub async fn save_tool(
        &self,
        id: Option<ProviderId>,
        name: &str,
        command: &str,
    ) -> Result<(), CoreError> {
        let inner = &self.inner;
        let name = name.trim().to_owned();
        let is_name = (1..=LONGEST_NAME).contains(&name.chars().count())
            && !name.contains(forges)
            && !name.contains(char::is_control);
        if !is_name {
            return Err(CoreError::Invalid("this name cannot be used"));
        }
        let words = inner.own_words(command)?;
        let id = id.unwrap_or_else(ProviderId::random);
        if let Some(kept) = inner.store.acp_tool(id.clone()).await?
            && kept.command.is_none()
        {
            return Err(CoreError::Invalid("this one is of the list"));
        }
        let access = inner.own_access(&words);
        let greeting = inner
            .greet(&access)
            .await
            .map_err(|_| CoreError::Unanswered)?;
        let tried = inner.acp.tried().take();
        let asks = tried
            .filter(|(of, _)| *of == words)
            .and_then(|(_, trial)| trial.asks);
        inner
            .store
            .change_acp_tool(id, move |tool| {
                tool.name = name;
                tool.command = Some(words);
                tool.signed_in = greeting.signed_in;
                tool.models = greeting.models;
                tool.unasked = asks == Some(false);
            })
            .await?;
        inner.engines.discard_tools();
        inner.tell(Event::Workspace);
        Ok(())
    }
}

impl Inner {
    fn own_words(&self, command: &str) -> Result<Vec<String>, CoreError> {
        if self.accounts.keys_only() {
            return Err(CoreError::Invalid("tools cannot be added here"));
        }
        words(command)
            .filter(|words| !words.is_empty() && command.len() <= LONGEST_COMMAND)
            .ok_or(CoreError::Invalid("this command cannot be used"))
    }

    fn own_access(&self, words: &[String]) -> Access {
        // Tried ones keep nothing of each other's.
        self.engines.tool_access("trial", own_started(words, false))
    }

    async fn trial(&self, words: &[String]) -> ToolTrial {
        let access = self.own_access(words);
        let Ok(greeting) = self.greet(&access).await else {
            return ToolTrial::default();
        };
        let mut trial = ToolTrial {
            answered: true,
            signed_in: greeting.signed_in,
            asks: None,
        };
        if greeting.signed_in {
            let name = format!("anarchy-trial-{}", Uuid::new_v4().simple());
            let folder = self.engines.trial_folder(&name);
            let ready = fs::create_dir_all(&folder).and_then(|()| files::set_mode(&folder, 0o777));
            if ready.is_ok() {
                let seen = timeout(
                    PATIENCE,
                    self.probe_asking(&access, &folder, &mut trial.asks),
                );
                if let Ok(Err(error)) = seen.await {
                    tracing::debug!(%error, "a tool did not try what it was asked");
                }
                // What it made with no request is there to see.
                if fs::read_dir(&folder).is_ok_and(|mut made| made.next().is_some()) {
                    trial.asks = Some(false);
                }
                if let Err(error) = fs::remove_dir_all(&folder) {
                    tracing::debug!(%error, "could not remove the folder of a trial");
                }
            }
        }
        trial
    }

    async fn probe_asking(
        &self,
        access: &Access,
        folder: &Path,
        asks: &mut Option<bool>,
    ) -> Result<(), EngineError> {
        let folder = folder.to_string_lossy();
        let options = self.engines.acp_options(access, &folder, "");
        let mut conversation = AcpConversation::start(options).await?;
        conversation.send(PROBE).await?;
        loop {
            match conversation.next_event().await? {
                EngineEvent::Permission { request, .. } => {
                    asks.get_or_insert(true);
                    let no = Decision::Deny(NOT_NOW.to_owned());
                    conversation.answer(&request, no).await?;
                }
                EngineEvent::ToolRequest { request, .. } => {
                    let no = ToolReply::failed(NOT_NOW);
                    conversation.reply(&request, no).await?;
                }
                EngineEvent::Unasked(_) => {
                    *asks = Some(false);
                    return Ok(());
                }
                EngineEvent::Done(_) => return Ok(()),
                _ => {}
            }
        }
    }
}

/// The program and its words, separated by spaces, where quotes keep spaces in a word. Nothing
/// else is special, so that the paths of Windows are read as written.
pub(crate) fn words(command: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quote = None;
    let mut quoted = false;
    for one in command.chars() {
        match quote {
            Some(open) if one == open => quote = None,
            Some(_) => word.push(one),
            None if one == '"' || one == '\'' => {
                quote = Some(one);
                quoted = true;
            }
            None if one.is_whitespace() => {
                if quoted || !word.is_empty() {
                    words.push(take(&mut word));
                    quoted = false;
                }
            }
            None => word.push(one),
        }
    }
    if quoted || !word.is_empty() {
        words.push(word);
    }
    quote.is_none().then_some(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_keep_spaces_and_nothing_else_is_special() {
        assert_eq!(
            words(r#"  "C:\My Files\tool.exe" --acp 'a b' $HOME;rm "" "#),
            Some(
                [r"C:\My Files\tool.exe", "--acp", "a b", "$HOME;rm", ""]
                    .map(str::to_owned)
                    .to_vec()
            )
        );
        assert_eq!(words("tool 'open"), None);
    }
}
