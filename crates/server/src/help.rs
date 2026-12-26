//! The first steps of a person, the numbers of their month and the models they keep out of
//! their lists: each of whoever asks, and of nobody else.

use anarchy_core::{Core, CoreError, Who};
use serde::Deserialize;

use crate::wire::Payload;

#[derive(Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum HelpCommand {
    CloseFirstSteps,
    /// From `from` up to `to`, the month of the one who asks by their own clock.
    Month {
        from: i64,
        to: i64,
    },
    HideModel {
        model: String,
        hidden: bool,
    },
}

pub(crate) async fn run(
    core: &Core,
    who: &Who,
    command: HelpCommand,
) -> Result<Option<Payload>, CoreError> {
    let person = who.person.clone();
    match command {
        HelpCommand::CloseFirstSteps => core.close_first_steps(person).await?,
        HelpCommand::Month { from, to } => {
            return Ok(Some(Payload::Month(core.month(person, from, to).await?)));
        }
        HelpCommand::HideModel { model, hidden } => core.hide_model(person, model, hidden).await?,
    }
    Ok(None)
}
