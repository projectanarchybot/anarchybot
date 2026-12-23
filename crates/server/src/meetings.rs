//! What a tab asks of the meetings of a group. Each change is told to whoever follows the
//! conversation, so none of these answers with anything.

use anarchy_core::CoreError;

use crate::{
    session::Session,
    wire::{Command, Payload},
};

impl Session {
    pub(crate) async fn meetings(&self, command: Command) -> Result<Option<Payload>, CoreError> {
        let core = &self.app.core;
        let by = self.who.person.clone();
        match command {
            Command::MeetingPlan {
                conversation_id,
                zone,
            } => {
                core.plan_meeting(conversation_id, zone, by).await?;
            }
            Command::MeetingSave { id, edit } => core.save_meeting(id, edit, by).await?,
            // By voice, the call begins it.
            Command::MeetingStart { id } => core.start_meeting(id, false, by).await?,
            Command::MeetingPass { id } => core.pass_meeting(id, by).await?,
            Command::MeetingEnd { id } => core.end_meeting(id, by).await?,
            Command::MeetingKeep { id, point, kept } => {
                core.keep_meeting_task(id, point, kept, by).await?;
            }
            Command::MeetingConfirm { id } => core.confirm_meeting(id, by).await?,
            _ => {}
        }
        Ok(None)
    }
}
