//! What a tab may ask, done on its behalf.

use std::{collections::HashMap, sync::Arc};

use anarchy_core::{CoreError, OpenConversation, Request};
use anarchy_store::{ConversationId, MessageId, StoreError};
use axum::extract::ws::Utf8Bytes;

use crate::{
    App,
    hub::{Moment, Tab},
    wire::{Change, Command, Conversation, Doing, Notice, Older, Shown, Stamped, Written, frame},
};

/// Messages sent at once when a conversation is opened, and in each older page. The same as `PAGE`
/// in the screen: enough to fill a tall window, few enough to open at once.
const PAGE: u32 = 15;

pub(crate) struct Session {
    app: Arc<App>,
    tab: Tab,
}

impl Session {
    pub(crate) fn new(app: Arc<App>, tab: Tab) -> Self {
        Self { app, tab }
    }

    pub(crate) fn close(&self, code: Option<u16>) {
        self.tab.close(code);
    }

    /// Catches the tab up with what it shows. `false` when that could not be done.
    pub(crate) async fn start(&self, run: Option<String>, open: Vec<Shown>) -> bool {
        // Numbers of another run mean nothing here.
        let same_run = run.is_some_and(|run| run == self.app.run);
        let seen: HashMap<_, _> = open
            .iter()
            .filter_map(|shown| Some((shown.id.clone(), shown.seq.filter(|_| same_run)?)))
            .collect();
        let lost = self.tab.resume(&seen);
        let outdated: Vec<_> = open
            .into_iter()
            .map(|shown| shown.id)
            .filter(|id| !seen.contains_key(id) || lost.contains(id))
            .collect();
        outdated.is_empty() || self.refresh(&outdated).await
    }

    /// Sends the whole state of conversations again.
    pub(crate) async fn refresh(&self, conversation_ids: &[ConversationId]) -> bool {
        match self.show(conversation_ids).await {
            // One the tab shows but has not managed to create yet: it sends it again next.
            Ok(()) => true,
            Err(error) if is_missing(&error) => true,
            Err(error) => {
                explain(&error);
                false
            }
        }
    }

    pub(crate) async fn handle(&self, request: u64, command: Command) {
        let core = &self.app.core;
        let done = match command {
            // Only comes first, and the connection sees to it.
            Command::Start { .. } => return,
            Command::Older {
                conversation_id,
                before,
            } => return self.older(request, conversation_id, before).await,
            Command::Open { conversation_id } => self.show(&[conversation_id]).await,
            Command::Create {
                conversation_id,
                agent_ids,
                message,
            } => {
                let project_id = self.app.project.id.clone();
                let created = core
                    .create_conversation(
                        conversation_id.clone(),
                        project_id,
                        agent_ids,
                        message.into(),
                    )
                    .await;
                match created {
                    Ok(()) => self.show(&[conversation_id]).await,
                    Err(error) => Err(error),
                }
            }
            Command::Send {
                conversation_id,
                message,
            } => core.send(conversation_id, message.into()).await,
            Command::Stop {
                conversation_id,
                agent_id,
            } => core.stop(conversation_id, agent_id).await,
            Command::Resume {
                conversation_id,
                agent_id,
            } => core.resume(conversation_id, agent_id).await,
            Command::CreateAgent { profile } => core.create_agent(profile).await.map(drop),
            Command::UpdateAgent { agent_id, profile } => {
                core.update_agent(agent_id, profile).await
            }
            Command::RemoveAgent { agent_id } => core.remove_agent(agent_id).await,
        };
        let error = done.err().map(|error| explain(&error));
        self.tab.send(reply(request, error.as_deref(), None));
    }

    async fn show(&self, conversation_ids: &[ConversationId]) -> Result<(), CoreError> {
        loop {
            let moment = self.tab.hold(conversation_ids);
            let mut follow = Vec::with_capacity(conversation_ids.len());
            let mut frames = Vec::with_capacity(conversation_ids.len());
            let mut failed = Ok(());
            for id in conversation_ids {
                match self.app.core.open(id.clone(), PAGE).await {
                    Ok(open) => {
                        follow.push(id.clone());
                        frames.push(snapshot(&moment, open));
                    }
                    // Anything else matters more than a conversation that is not there.
                    Err(error) => {
                        if failed.is_ok() || !is_missing(&error) {
                            failed = Err(error);
                        }
                    }
                }
            }
            if self.tab.release(moment.seq, &follow, &frames) {
                return failed;
            }
        }
    }

    /// Answers with the page before a message, followed by what changed while it was read.
    async fn older(&self, request: u64, conversation_id: ConversationId, before: MessageId) {
        loop {
            let moment = self.tab.hold(std::slice::from_ref(&conversation_id));
            let page = self
                .app
                .core
                .older(conversation_id.clone(), before.clone(), PAGE)
                .await;
            let frame = match page {
                Ok(mut page) => {
                    moment.settle(&mut page.messages);
                    let older = Older {
                        messages: page.messages,
                        has_older: page.has_older,
                    };
                    reply(request, None, Some(older))
                }
                Err(error) => reply(request, Some(&explain(&error)), None),
            };
            if self.tab.release(moment.seq, &[], &[frame]) {
                return;
            }
        }
    }
}

impl From<Written> for Request {
    fn from(Written { id, text }: Written) -> Self {
        Self { id, text }
    }
}

fn snapshot(moment: &Moment, open: OpenConversation) -> Utf8Bytes {
    let OpenConversation {
        conversation,
        mut latest,
        activities,
    } = open;
    moment.settle(&mut latest.messages);
    let change = Change::Conversation {
        conversation: Conversation {
            id: conversation.id,
            title: conversation.title,
            agent_ids: conversation.agent_ids,
            messages: latest.messages,
            has_older: latest.has_older,
            activities: activities.into_iter().map(Doing::from).collect(),
        },
    };
    frame(&Stamped {
        seq: moment.seq,
        change: &change,
    })
}

fn reply(request: u64, error: Option<&str>, older: Option<Older>) -> Utf8Bytes {
    frame(&Notice::Reply {
        request,
        error,
        older,
    })
}

fn is_missing(error: &CoreError) -> bool {
    matches!(error, CoreError::Store(StoreError::NotFound(_)))
}

/// What the person can correct is told as it is. The rest is only for the log.
fn explain(error: &CoreError) -> String {
    match error {
        CoreError::Invalid(_) | CoreError::Store(StoreError::NotFound(_) | StoreError::Taken) => {
            error.to_string()
        }
        _ => {
            tracing::error!(error = error as &dyn std::error::Error, "a request failed");
            "the server could not do this".to_owned()
        }
    }
}
