//! The workspaces: the projects, the team and the conversations of one project, as one person
//! sees them. Each is read once for all the tabs of that person that look at that project, and
//! only for those some tab looks at.

use std::{
    collections::HashMap,
    sync::{Arc, atomic::Ordering},
    time::{Duration, Instant},
};

use anarchy_core::{CoreError, Models, Offers, Who, now};
use anarchy_store::{
    Agent, AgentId, Arrangement, ConversationSummary, Face, Group, MailHeld, Mode, PersonId,
    ProjectId, ProjectUse, Role, Spending, StoreError, Team,
};
use tokio::{sync::watch, time::sleep};
use tokio_util::sync::CancellationToken;

use crate::{
    App,
    hub::Tab,
    listed::{self, Listing},
    pulse,
    wire::{
        Choices, LeavingMail, Member, ModelPick, Notice, Project, ProjectListing, ProviderModels,
        Spend, Summary, Visit, Workspace, frame,
    },
};

/// Changes this close together are read once.
const JOIN_CHANGES: Duration = Duration::from_millis(15);

/// What the workspaces of all projects and people have in common.
struct Common {
    projects: Vec<ProjectUse>,
    agents: Vec<Agent>,
    modes: Vec<Mode>,
    free_since: HashMap<AgentId, i64>,
    models: Models,
    providers: Vec<ProviderModels>,
    tools: Vec<ProviderModels>,
    new_bot: Option<ModelPick>,
    groups: Vec<Group>,
    teams: Vec<Team>,
    spending: Spending,
    board_rev: u32,
    calendar_of: Vec<PersonId>,
    mail_of: Vec<PersonId>,
    mail_new: Vec<PersonId>,
    held_mail: Vec<MailHeld>,
    preparing: Option<u8>,
    /// The one the person chose.
    server_name: Option<String>,
    largest_file: u64,
}

/// Held while workspaces are read, one read at a time, with what was last read of what they all
/// have in common. So the many tabs that ask at the same instant, as after a restart, wait for one
/// read and not for one each.
#[derive(Default)]
pub(crate) struct Showing(Option<(Instant, Arc<Common>)>);

impl Showing {
    /// What was read from `asked` on, and when that read began, reading it when nothing was.
    async fn common(
        &mut self,
        app: &App,
        asked: Instant,
    ) -> Result<(Instant, Arc<Common>), CoreError> {
        if let Some((began, common)) = &self.0
            && *began >= asked
        {
            return Ok((*began, Arc::clone(common)));
        }
        let began = Instant::now();
        let common = Arc::new(common(app).await?);
        self.0 = Some((began, Arc::clone(&common)));
        Ok((began, common))
    }
}

async fn common(app: &App) -> Result<Common, CoreError> {
    let (
        projects,
        agents,
        free_since,
        spending,
        providers,
        groups,
        board_rev,
        modes,
        calendar_of,
        mail_of,
        mail_new,
        held_mail,
        tools,
        new_bot,
        preparing,
        server_name,
        largest_file,
        teams,
    ) = tokio::try_join!(
        // Every project is there, whoever's the conversations are.
        app.core.project_uses(None),
        app.core.agents(),
        app.core.last_turn_ends(),
        app.core.spending(None),
        app.core.providers(),
        app.core.groups(),
        app.core.board_rev(),
        app.core.modes(),
        app.core.calendar_people(),
        app.core.mail_people(),
        app.core.mail_new_people(),
        app.core.held_mail(),
        app.core.ready_tools(),
        app.core.new_bot(),
        app.core.preparing(),
        app.core.server_name(),
        app.core.largest_file(),
        app.core.teams(),
    )?;
    let models = app.core.models();
    Ok(Common {
        projects,
        agents,
        modes,
        calendar_of,
        mail_of,
        mail_new,
        held_mail,
        preparing,
        server_name,
        largest_file,
        teams,
        free_since,
        models: models.clone(),
        new_bot: new_bot.map(|(engine, model)| ModelPick { engine, model }),
        providers: providers
            .into_iter()
            .map(|provider| ProviderModels {
                offers: models.service_offers(provider.id.as_str(), &provider.models),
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
                offers: Vec::new(),
            })
            .collect(),
        groups,
        spending,
        board_rev,
    })
}

/// What the tools told of their models, once they did.
fn told(models: &Models) -> Option<&Offers> {
    let offers = &models.offers;
    (!offers.claude.is_empty() || !offers.codex.is_empty()).then_some(offers)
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
                updated_at,
                first,
                photo,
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
                updated_at,
                first,
                photo,
            }
        })
        .collect()
}

async fn read(
    app: &App,
    common: &Common,
    shown: &ProjectUse,
    who: &Who,
) -> Result<Listing, CoreError> {
    // Whoever visits is in no group, and so has nothing at all.
    if matches!(who.role, Role::Guest | Role::Visitor) {
        return to_guest(app, common, shown, who).await;
    }
    let (person, project) = (Some(who.person.clone()), &shown.project.id);
    let own_spending = async {
        match who.spends() {
            Some(person) => app.core.spending(Some(person)).await.map(Some),
            None => Ok(None),
        }
    };
    let (
        conversations,
        proposals,
        runs,
        batches,
        uses,
        requests,
        folders,
        skill_proposals,
        limits,
        own,
    ) = tokio::try_join!(
        app.core.conversations(project.clone(), person.clone()),
        app.core.proposals_waiting(project.clone(), who.sight()),
        app.core.flow_runs(project.clone(), person.clone()),
        app.core.flow_batches(project.clone(), who.person.clone()),
        app.core.project_uses(person.clone()),
        app.core.requests(person.clone()),
        app.core.folders(person.clone()),
        app.core.skill_proposals_waiting(who.sight()),
        app.core.bot_limits(&who.person),
        own_spending,
    )?;
    let spending = own.as_ref().unwrap_or(&common.spending);
    let conversations = summaries(conversations, &common.agents);
    let mut live = app.hub.working();
    live.retain(|live| {
        conversations
            .iter()
            .any(|one| one.id == live.conversation_id)
    });
    // A bot they do not use is named only where something they see was said by it.
    let named = |agent: &&Agent| {
        !limits.unused.contains(&agent.id)
            || conversations
                .iter()
                .any(|one| one.agent_ids.contains(&agent.id))
    };
    let groups: Vec<Group> = common
        .groups
        .iter()
        .filter_map(|group| {
            let mut group = group.clone();
            group.agent_ids.retain(|id| !limits.unused.contains(id));
            (!group.agent_ids.is_empty()).then_some(group)
        })
        .collect();
    let teams: Vec<Team> = common
        .teams
        .iter()
        .filter(|team| {
            conversations
                .iter()
                .any(|one| one.id == team.conversation_id)
        })
        .cloned()
        .collect();
    let mine = |people: &[PersonId]| -> Vec<PersonId> {
        people
            .iter()
            .filter(|one| **one == who.person)
            .cloned()
            .collect()
    };
    let (calendar_of, mail_of) = (mine(&common.calendar_of), mine(&common.mail_of));
    let mail_new = mine(&common.mail_new);
    let at = now();
    let mail_leaving = common
        .held_mail
        .iter()
        .filter(|one| one.person_id == who.person)
        .map(|one| LeavingMail {
            id: &one.id,
            to: &one.to,
            left: one.send_at.map(|send_at| (send_at - at).max(0)),
            failed: one.failed.as_deref(),
        })
        .collect();
    // Of another's, only whether they use the advanced way: the rest is what is known of them.
    let modes: Vec<Mode> = common
        .modes
        .iter()
        .map(|mode| match mode.person_id == who.person {
            true => mode.clone(),
            false => Mode {
                person_id: mode.person_id.clone(),
                advanced: mode.advanced,
                assistant_id: None,
                calls_me: String::new(),
                later: false,
                hides_reading: false,
            },
        })
        .collect();
    let listing = |one: &ProjectUse| ProjectListing {
        project: Project {
            id: one.project.id.clone(),
            name: one.project.name.clone(),
            path: app.home.shorten(&one.project.path),
        },
        conversations: one.conversations,
    };
    let people = app.core.person_names();
    let faces = app.core.faces();
    let called = app.called(common.server_name.clone());
    let shown = uses
        .iter()
        .find(|one| one.project.id == shown.project.id)
        .unwrap_or(shown);
    let workspace = Workspace {
        people: &people,
        faces: &faces,
        browser: app.core.has_browser(),
        own_browser: app.core.own_browser().map(crate::tools::own_browser),
        voice: app.core.voice_on().map(|on| if on { "on" } else { "off" }),
        calls: app.core.calls_on(),
        loads_outside: app.loads_outside.load(Ordering::Relaxed),
        visit: visit(app),
        anywhere: app
            .anywhere
            .shown(&who.browser)
            .filter(|_| who.role == Role::Owner)
            .map(|mut shown| {
                shown.copy_asked = app.copies.asks.waiting();
                shown
            }),
        preparing: common.preparing,
        server_name: called.as_deref(),
        server_named: common.server_name.is_some(),
        bots_paused: app.core.bots_paused(),
        restarting: app.program.restarting().map(Box::new),
        was_out: pulse::was_out(app.pulse.came_back.as_ref(), app.pulse.started, now())
            .map(Box::new),
        removal: app
            .removal
            .shown()
            .filter(|_| who.role == Role::Owner)
            .map(Box::new),
        largest_file: common.largest_file,
        project: listing(shown).project,
        projects: uses.iter().map(listing).collect(),
        agents: common
            .agents
            .iter()
            .filter(named)
            .map(|agent| {
                let spent = spending
                    .agents
                    .iter()
                    .find(|spent| spent.agent_id == agent.id);
                let free_since = common.free_since.get(&agent.id).copied();
                Member::new(agent, free_since, spent, &limits, &common.models)
            })
            .collect(),
        modes: &modes,
        models: Choices {
            claude: &common.models.claude,
            codex: &common.models.codex,
            offers: told(&common.models),
            providers: &common.providers,
            tools: &common.tools,
            new_bot: common.new_bot.as_ref(),
        },
        conversations,
        rest: 0,
        cut: None,
        groups: &groups,
        teams: &teams,
        folders: &folders,
        calendar_of: &calendar_of,
        mail_of: &mail_of,
        mail_new: &mail_new,
        mail_leaving,
        runs,
        batches,
        live,
        requests: &requests,
        // What was written, and what an agent's work moved.
        items_rev: app.hub.items_rev().wrapping_add(common.board_rev),
        pages_rev: app.hub.pages_rev(),
        files_rev: app.hub.files_rev(),
        tables_rev: app.hub.tables_rev(),
        calendar_rev: app.hub.calendar_rev(),
        mail_rev: app.hub.mail_rev(),
        routines_rev: app.hub.routines_rev(),
        automations_rev: app.hub.automations_rev(),
        flows_rev: app.hub.flows_rev(),
        memory_rev: app.hub.memory_rev(),
        proposals,
        skills_rev: app.hub.skills_rev(),
        skill_proposals,
        connectors_rev: app.hub.connectors_rev(),
        spend: Spend {
            used_usd: spending.used_usd,
            estimated: spending.agents.iter().any(|one| one.estimated),
            limit_usd: spending.limit_usd,
        },
    };
    let mut unread = Vec::new();
    let marked = |order: &Arrangement| unread.clone_from(&order.unread);
    if workspace.conversations.len() > listed::FIRST {
        app.core.arrangement(who.person.clone(), marked).await?;
    }
    Ok(listed::listing(workspace, &unread))
}

fn visit(app: &App) -> Option<Visit> {
    app.visits.until().map(|until| Visit { until })
}

/// What a guest has: their group and who is in it, and nothing else of the server. Whatever is
/// added to the workspace stays empty here until someone says a guest may have it.
async fn to_guest(
    app: &App,
    common: &Common,
    shown: &ProjectUse,
    who: &Who,
) -> Result<Listing, CoreError> {
    // A group that was removed leaves them with nothing to see.
    let theirs = match app.core.guest_of(who.person.clone()).await? {
        Some(id) => app
            .core
            .open(id, 1)
            .await
            .ok()
            .map(|open| open.conversation),
        None => None,
    };
    let agents: Vec<_> = common
        .agents
        .iter()
        .filter(|agent| {
            theirs
                .as_ref()
                .is_some_and(|one| one.agent_ids.contains(&agent.id))
        })
        .map(Member::to_guest)
        .collect();
    let conversations: Vec<_> = theirs
        .into_iter()
        .map(|one| Summary {
            id: one.id,
            title: one.title,
            agent_ids: one.agent_ids,
            latest: String::new(),
            waiting: 0,
            folder_id: None,
            updated_at: 0,
            first: false,
            photo: None,
        })
        .collect();
    let mut live = app.hub.working();
    live.retain(|live| {
        conversations
            .iter()
            .any(|one| one.id == live.conversation_id)
    });
    let people: Vec<_> = app
        .core
        .person_names()
        .iter()
        .filter(|one| one.id.is_owner() || one.id == who.person)
        .cloned()
        .collect();
    let faces: Vec<_> = app
        .core
        .faces()
        .iter()
        .filter(|one| one.id.is_owner() || one.id == who.person)
        .map(|one| Face {
            color: None,
            photo: None,
            ..one.clone()
        })
        .collect();
    // Whoever enters reads what the server is called, and who only visits does not.
    let called = match who.role {
        Role::Visitor => None,
        _ => app.called(common.server_name.clone()),
    };
    // The folder of the project is named after the group: its own name and path stay here.
    let project = || Project {
        id: shown.project.id.clone(),
        name: String::new(),
        path: String::new(),
    };
    let workspace = Workspace {
        people: &people,
        faces: &faces,
        browser: false,
        own_browser: None,
        voice: None,
        calls: false,
        loads_outside: false,
        // A guest is not of the house.
        visit: visit(app).filter(|_| who.role == Role::Visitor),
        anywhere: None,
        preparing: None,
        server_name: called.as_deref(),
        server_named: who.role != Role::Visitor && common.server_name.is_some(),
        bots_paused: app.core.bots_paused(),
        restarting: None,
        was_out: None,
        removal: None,
        largest_file: 0,
        project: project(),
        projects: vec![ProjectListing {
            project: project(),
            conversations: 0,
        }],
        agents,
        modes: &[],
        models: Choices {
            claude: &[],
            codex: &[],
            offers: None,
            providers: &[],
            tools: &[],
            new_bot: None,
        },
        conversations,
        rest: 0,
        cut: None,
        groups: &[],
        teams: &[],
        folders: &[],
        calendar_of: &[],
        mail_of: &[],
        mail_new: &[],
        mail_leaving: Vec::new(),
        runs: Vec::new(),
        batches: Vec::new(),
        live,
        requests: &[],
        items_rev: 0,
        pages_rev: 0,
        files_rev: 0,
        tables_rev: 0,
        calendar_rev: 0,
        mail_rev: 0,
        routines_rev: 0,
        automations_rev: 0,
        flows_rev: 0,
        memory_rev: 0,
        proposals: 0,
        skills_rev: 0,
        skill_proposals: 0,
        connectors_rev: 0,
        spend: Spend {
            used_usd: 0.0,
            estimated: false,
            limit_usd: None,
        },
    };
    Ok(frame(&Notice::Workspace {
        workspace: &workspace,
    })
    .into())
}

/// Shows a tab the project it wants, or the most recently used one when there is no such project.
/// Returns which one it is.
pub(crate) async fn switch(
    app: &App,
    tab: &Tab,
    who: &Who,
    wanted: Option<&ProjectId>,
) -> Result<ProjectId, CoreError> {
    // So that no change is read between the choice and the tab being known to look there.
    let asked = Instant::now();
    let mut showing = app.showing.lock().await;
    // What was read from here on is as good as reading it again.
    let (began, common) = showing.common(app, asked).await?;
    let shown = common
        .projects
        .iter()
        .find(|one| Some(&one.project.id) == wanted)
        .or_else(|| common.projects.iter().max_by_key(|one| one.used_at))
        .ok_or(StoreError::NotFound("project"))?;
    let project = &shown.project.id;
    let (began, workspace) = match app.hub.read_since(project, &who.person, asked) {
        Some(kept) => kept,
        None => (began, read(app, &common, shown, who).await?),
    };
    tab.watch(project.clone(), began, workspace);
    Ok(project.clone())
}

async fn refresh(app: &App) -> Result<(), CoreError> {
    let mut showing = app.showing.lock().await;
    let watched = app.hub.watched();
    if watched.is_empty() {
        return Ok(());
    }
    // Read anew: what changed is what brought it here.
    let (read_from, common) = showing.common(app, Instant::now()).await?;
    for (project, who) in &watched {
        if let Some(shown) = common
            .projects
            .iter()
            .find(|one| one.project.id == *project)
        {
            let workspace = read(app, &common, shown, who).await?;
            app.hub
                .show_workspace(project, &who.person, read_from, workspace);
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
