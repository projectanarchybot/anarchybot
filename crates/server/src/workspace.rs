//! The workspaces: the projects, the team and the conversations of one project. Each is read once
//! for all the tabs that look at that project, and only for projects some tab looks at.

use std::{
    collections::HashMap,
    sync::{Arc, atomic::Ordering},
    time::Duration,
};

use anarchy_core::{CoreError, Models};
use anarchy_store::{
    Agent, AgentId, Asked, ConversationFolder, ConversationSummary, Group, Mode, PersonId,
    ProjectId, ProjectUse, Spending, StoreError,
};
use axum::extract::ws::Utf8Bytes;
use tokio::{sync::watch, time::sleep};
use tokio_util::sync::CancellationToken;

use crate::{
    App,
    hub::Tab,
    wire::{
        Choices, Member, ModelPick, Notice, Project, ProjectListing, ProviderModels, Spend,
        Summary, Workspace, frame,
    },
};

/// Changes this close together are read once.
const JOIN_CHANGES: Duration = Duration::from_millis(15);

/// What the workspaces of all projects have in common.
struct Common {
    projects: Vec<ProjectUse>,
    agents: Vec<Agent>,
    modes: Vec<Mode>,
    free_since: HashMap<AgentId, i64>,
    models: Models,
    providers: Vec<ProviderModels>,
    tools: Vec<ProviderModels>,
    new_bot: Option<ModelPick>,
    requests: Vec<Asked>,
    groups: Vec<Group>,
    folders: Vec<ConversationFolder>,
    spending: Spending,
    skill_proposals: u32,
    board_rev: u32,
    calendar_of: Vec<PersonId>,
    mail_of: Vec<PersonId>,
    preparing: Option<u8>,
    largest_file: u64,
}

async fn common(app: &App) -> Result<Common, CoreError> {
    let (
        projects,
        agents,
        free_since,
        requests,
        spending,
        providers,
        skill_proposals,
        groups,
        folders,
        board_rev,
        modes,
        calendar_of,
        mail_of,
        tools,
        new_bot,
        preparing,
        largest_file,
    ) = tokio::try_join!(
        app.core.project_uses(),
        app.core.agents(),
        app.core.last_turn_ends(),
        app.core.requests(),
        app.core.spending(),
        app.core.providers(),
        app.core.skill_proposals_waiting(),
        app.core.groups(),
        app.core.folders(),
        app.core.board_rev(),
        app.core.modes(),
        app.core.calendar_people(),
        app.core.mail_people(),
        app.core.ready_tools(),
        app.core.new_bot(),
        app.core.preparing(),
        app.core.largest_file(),
    )?;
    Ok(Common {
        projects,
        agents,
        modes,
        calendar_of,
        mail_of,
        preparing,
        largest_file,
        free_since,
        models: app.core.models(),
        new_bot: new_bot.map(|(engine, model)| ModelPick { engine, model }),
        providers: providers
            .into_iter()
            .map(|provider| ProviderModels {
                id: provider.id,
                name: provider.name,
                models: provider.models,
            })
            .collect(),
        tools: tools
            .into_iter()
            .map(|tool| ProviderModels {
                id: tool.id,
                name: tool.name,
                models: tool.models,
            })
            .collect(),
        requests,
        groups,
        folders,
        spending,
        skill_proposals,
        board_rev,
    })
}

/// The conversations as the list shows them, the latest message said by name.
pub(crate) fn summaries(conversations: Vec<ConversationSummary>, agents: &[Agent]) -> Vec<Summary> {
    let names: HashMap<_, _> = agents
        .iter()
        .map(|agent| (&agent.id, agent.profile.name.as_str()))
        .collect();
    conversations
        .into_iter()
        .map(|summary| {
            let ConversationSummary {
                conversation,
                latest,
                waiting,
                folder_id,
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
                waiting,
                folder_id,
            }
        })
        .collect()
}

async fn read(app: &App, common: &Common, shown: &ProjectUse) -> Result<Utf8Bytes, CoreError> {
    let (conversations, proposals, runs) = tokio::try_join!(
        app.core.conversations(shown.project.id.clone()),
        app.core.proposals_waiting(shown.project.id.clone()),
        app.core.flow_runs(shown.project.id.clone()),
    )?;
    let conversations = summaries(conversations, &common.agents);
    let mut live = app.hub.working();
    live.retain(|live| {
        conversations
            .iter()
            .any(|one| one.id == live.conversation_id)
    });
    let listing = |one: &ProjectUse| ProjectListing {
        project: Project {
            id: one.project.id.clone(),
            name: one.project.name.clone(),
            path: app.home.shorten(&one.project.path),
        },
        conversations: one.conversations,
    };
    let people = app.core.person_names();
    let workspace = Workspace {
        people: &people,
        browser: app.core.has_browser(),
        voice: app.core.voice_on().map(|on| if on { "on" } else { "off" }),
        calls: app.core.calls_on(),
        loads_outside: app.loads_outside.load(Ordering::Relaxed),
        preparing: common.preparing,
        largest_file: common.largest_file,
        project: listing(shown).project,
        projects: common.projects.iter().map(listing).collect(),
        agents: common
            .agents
            .iter()
            .map(|agent| {
                let spent = common
                    .spending
                    .agents
                    .iter()
                    .find(|spent| spent.agent_id == agent.id);
                Member::new(agent, common.free_since.get(&agent.id).copied(), spent)
            })
            .collect(),
        modes: &common.modes,
        models: Choices {
            claude: common.models.claude,
            codex: &common.models.codex,
            providers: &common.providers,
            tools: &common.tools,
            new_bot: common.new_bot.as_ref(),
        },
        conversations,
        groups: &common.groups,
        folders: &common.folders,
        calendar_of: &common.calendar_of,
        mail_of: &common.mail_of,
        runs,
        live,
        requests: &common.requests,
        // What was written, and what an agent's work moved.
        items_rev: app.hub.items_rev().wrapping_add(common.board_rev),
        pages_rev: app.hub.pages_rev(),
        files_rev: app.hub.files_rev(),
        calendar_rev: app.hub.calendar_rev(),
        mail_rev: app.hub.mail_rev(),
        routines_rev: app.hub.routines_rev(),
        automations_rev: app.hub.automations_rev(),
        flows_rev: app.hub.flows_rev(),
        memory_rev: app.hub.memory_rev(),
        proposals,
        skills_rev: app.hub.skills_rev(),
        skill_proposals: common.skill_proposals,
        connectors_rev: app.hub.connectors_rev(),
        spend: Spend {
            used_usd: common.spending.used_usd,
            estimated: common.spending.agents.iter().any(|one| one.estimated),
            limit_usd: common.spending.limit_usd,
        },
    };
    Ok(frame(&Notice::Workspace { workspace }))
}

/// Shows a tab the project it wants, or the most recently used one when there is no such project.
/// Returns which one it is.
pub(crate) async fn switch(
    app: &App,
    tab: &Tab,
    wanted: Option<&ProjectId>,
) -> Result<ProjectId, CoreError> {
    // So that no change is read between the choice and the tab being known to look there.
    let _showing = app.showing.lock().await;
    let common = common(app).await?;
    let shown = common
        .projects
        .iter()
        .find(|one| Some(&one.project.id) == wanted)
        .or_else(|| common.projects.iter().max_by_key(|one| one.used_at))
        .ok_or(StoreError::NotFound("project"))?;
    tab.watch(shown.project.id.clone(), read(app, &common, shown).await?);
    Ok(shown.project.id.clone())
}

async fn refresh(app: &App) -> Result<(), CoreError> {
    let _showing = app.showing.lock().await;
    let watched = app.hub.watched_projects();
    if watched.is_empty() {
        return Ok(());
    }
    let common = common(app).await?;
    for shown in &common.projects {
        if watched.contains(&shown.project.id) {
            let workspace = read(app, &common, shown).await?;
            app.hub.show_workspace(&shown.project.id, workspace);
        }
    }
    Ok(())
}

/// Reads them again whenever something changes, one read at a time.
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
        if let Err(error) = refresh(&app).await {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                "could not read the workspace"
            );
        }
    }
}
