//! The workspace: the project, the team and the conversations. It is read once for all tabs.

use std::{collections::HashMap, sync::Arc, time::Duration};

use anarchy_core::CoreError;
use anarchy_store::ConversationSummary;
use axum::extract::ws::Utf8Bytes;
use tokio::{sync::watch, time::sleep};
use tokio_util::sync::CancellationToken;

use crate::{
    App,
    wire::{Member, Notice, Project, Summary, Workspace, frame},
};

/// Changes this close together are read once.
const JOIN_CHANGES: Duration = Duration::from_millis(15);

pub(crate) async fn read(app: &App) -> Result<Utf8Bytes, CoreError> {
    let (agents, conversations) = tokio::try_join!(
        app.core.agents(),
        app.core.conversations(app.project.id.clone()),
    )?;
    let names: HashMap<_, _> = agents
        .iter()
        .map(|agent| (&agent.id, agent.profile.name.as_str()))
        .collect();
    let conversations = conversations
        .into_iter()
        .map(|summary| {
            let ConversationSummary {
                conversation,
                latest,
                ..
            } = summary;
            let latest = match latest {
                Some((author, text)) if !text.is_empty() => {
                    match author.and_then(|id| names.get(&id)) {
                        Some(name) => format!("{name}: {text}"),
                        None => text,
                    }
                }
                _ => String::new(),
            };
            Summary {
                id: conversation.id,
                title: conversation.title,
                agent_ids: conversation.agent_ids,
                latest,
            }
        })
        .collect();
    let workspace = Workspace {
        project: Project {
            name: &app.project.name,
            path: &app.project.path,
        },
        agents: agents.iter().map(Member::from).collect(),
        conversations,
        live: app.hub.working(),
    };
    Ok(frame(&Notice::Workspace { workspace }))
}

/// Reads it again whenever it changes, one read at a time.
pub(crate) async fn keep_current(
    app: Arc<App>,
    mut changes: watch::Receiver<()>,
    stop: CancellationToken,
) {
    loop {
        tokio::select! {
            () = stop.cancelled() => break,
            changed = changes.changed() => if changed.is_err() {
                break;
            },
        }
        sleep(JOIN_CHANGES).await;
        changes.mark_unchanged();
        match read(&app).await {
            Ok(workspace) => app.hub.show_workspace(workspace),
            Err(error) => {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    "could not read the workspace"
                );
            }
        }
    }
}
