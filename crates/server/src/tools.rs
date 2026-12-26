//! What the settings screen asks of the other tools.

use anarchy_core::{
    AddedTool, Core, CoreError, InstallFailure, InstallStep, Installation, ToolOffer, ToolTrial,
    ToolsStatus,
};

use crate::wire::{self, Command, InstallationInfo, NewerInfo, Payload};

pub(crate) async fn answer(core: &Core, command: Command) -> Result<Payload, CoreError> {
    let mut look = false;
    match command {
        Command::Tools { look: asked } => look = asked,
        Command::InstallTool { id } => core.install_tool(id, None)?,
        Command::UpdateTool { id } => core.update_tool(id).await?,
        Command::StopInstalling => core.stop_installing(),
        Command::RemoveTool { id } => core.remove_tool(id).await?,
        Command::TryTool { command } => {
            return Ok(Payload::ToolTrial(trial(core.try_tool(&command).await?)));
        }
        Command::SaveTool { id, name, command } => core.save_tool(id, &name, &command).await?,
        Command::SetNewBot { engine, model } => core.set_new_bot(engine, model).await?,
        // Only the ones above come here.
        _ => {}
    }
    Ok(Payload::Tools(status(core.tools_status(look).await?)))
}

fn status(status: ToolsStatus) -> wire::Tools {
    wire::Tools {
        added: status.added.into_iter().map(added).collect(),
        offers: status.offers.into_iter().map(offer).collect(),
        installing: status.installing.map(installation),
        own_allowed: status.own_allowed,
        programs: status
            .newer_programs
            .into_iter()
            .map(|(engine, newer)| wire::ProgramNewer { engine, newer })
            .collect(),
    }
}

fn added(one: AddedTool) -> wire::ToolInfo {
    let tool = one.tool;
    wire::ToolInfo {
        id: tool.id,
        name: tool.name,
        version: tool.version,
        signed_in: tool.signed_in,
        unasked: tool.unasked,
        newer: tool.newer.map(|release| NewerInfo {
            version: release.version,
            bytes: release.bytes,
            summed: release.sha256.is_some(),
        }),
        command: tool.command.map(|words| written(&words)),
        sign_in: one.sign_in,
        licence: one.licence,
        from: one.from,
    }
}

/// The words of a command as they are typed back.
pub(crate) fn written(words: &[String]) -> String {
    let quoted = |word: &String| {
        if !word.is_empty() && !word.contains(char::is_whitespace) && !word.contains(['"', '\'']) {
            word.clone()
        } else if word.contains('"') {
            format!("'{word}'")
        } else {
            format!("\"{word}\"")
        }
    };
    words.iter().map(quoted).collect::<Vec<_>>().join(" ")
}

fn offer(offer: ToolOffer) -> wire::ToolOfferInfo {
    wire::ToolOfferInfo {
        id: offer.id,
        name: offer.name,
        licence: offer.licence,
        from: offer.from,
        bytes: offer.bytes,
        lacks_node: offer.lacks_node,
    }
}

fn installation(one: Installation) -> InstallationInfo {
    InstallationInfo {
        id: one.id,
        name: one.name,
        done: one.done,
        total: one.total,
        step: match one.step {
            InstallStep::Wait => "wait",
            InstallStep::Download => "download",
            InstallStep::Check => "check",
        },
        failed: one.failed.map(|failed| match failed {
            InstallFailure::Network => "network",
            InstallFailure::Checksum => "checksum",
            InstallFailure::Disk => "disk",
            InstallFailure::Broken => "broken",
            InstallFailure::Blocked => "blocked",
        }),
    }
}

fn trial(trial: ToolTrial) -> wire::ToolTrial {
    wire::ToolTrial {
        answered: trial.answered,
        signed_in: trial.signed_in,
        asks: trial.asks,
    }
}
