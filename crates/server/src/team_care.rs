//! The commands that look after the bots, and the line of the board.

use anarchy_core::{Change, Core, CoreError, Retiring, Who};
use anarchy_store::{AgentId, FlowRunId, ItemId, ProjectId, Role};
use serde::Deserialize;

use crate::wire::Payload;

#[derive(Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum TeamCareCommand {
    /// Without an hour, they go on.
    Pause {
        agent_ids: Vec<AgentId>,
        until: Option<i64>,
    },
    PauseRun {
        run_id: FlowRunId,
        paused: bool,
    },
    Hide {
        agent_ids: Vec<AgentId>,
        hidden: bool,
    },
    Retiring {
        agent_id: AgentId,
    },
    Retire {
        agent_id: AgentId,
        heir: Option<AgentId>,
    },
    Unretire {
        agent_id: AgentId,
    },
    ChangeBots {
        project_id: ProjectId,
        changes: Vec<Change>,
    },
    LineUp {
        project_id: ProjectId,
        ids: Vec<ItemId>,
    },
    BoardLine,
}

impl TeamCareCommand {
    /// The least who may send it: a list of one's own is anyone's, the rest gives orders.
    pub(crate) fn role(&self) -> Role {
        match self {
            Self::Hide { .. } | Self::BoardLine => Role::Viewer,
            _ => Role::Member,
        }
    }
}

pub(crate) async fn run(
    core: &Core,
    who: &Who,
    command: TeamCareCommand,
) -> Result<Option<Payload>, CoreError> {
    let person = who.person.clone();
    match command {
        TeamCareCommand::Pause { agent_ids, until } => core.pause(agent_ids, until).await?,
        TeamCareCommand::PauseRun { run_id, paused } => core.pause_run(run_id, paused).await?,
        TeamCareCommand::Hide { agent_ids, hidden } => core.hide(person, agent_ids, hidden).await?,
        TeamCareCommand::Retiring { agent_id } => {
            let retiring: Retiring = core.retiring(person, agent_id).await?;
            return Ok(Some(Payload::Retiring(retiring)));
        }
        TeamCareCommand::Retire { agent_id, heir } => core.retire(agent_id, heir).await?,
        TeamCareCommand::Unretire { agent_id } => core.unretire(agent_id).await?,
        TeamCareCommand::ChangeBots {
            project_id,
            changes,
        } => {
            let left = core.change_bots(person, project_id, changes).await?;
            return Ok(Some(Payload::Unchanged(left)));
        }
        TeamCareCommand::LineUp { project_id, ids } => {
            core.line_up(person, project_id, ids).await?
        }
        TeamCareCommand::BoardLine => {
            return Ok(Some(Payload::BoardLine(core.board_line(person).await?)));
        }
    }
    Ok(None)
}
