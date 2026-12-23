//! What a tab asks of the meetings of a group. None of it answers with anything: what changed is
//! told as an event.

use anarchy_core::CoreError;

use crate::{
    session::Session,
    wire::{MeetingCommand, Payload},
};

impl Session {
    pub(crate) async fn meetings(
        &self,
        command: MeetingCommand,
    ) -> Result<Option<Payload>, CoreError> {
        let core = &self.app.core;
        let by = self.who.person.clone();
        match command {
            MeetingCommand::Plan {
                conversation_id,
                zone,
            } => {
                core.plan_meeting(conversation_id, zone, by).await?;
            }
            MeetingCommand::Save { id, edit } => core.save_meeting(id, edit, by).await?,
            MeetingCommand::Start { id } => core.start_meeting(id, false, by).await?,
            MeetingCommand::Pass { id } => core.pass_meeting(id, by).await?,
            MeetingCommand::End { id } => core.end_meeting(id, by).await?,
            MeetingCommand::Keep { id, point, kept } => {
                core.keep_meeting_task(id, point, kept, by).await?;
            }
            MeetingCommand::Confirm { id } => core.confirm_meeting(id, by).await?,
        }
        Ok(None)
    }
}
