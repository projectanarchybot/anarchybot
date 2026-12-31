//! Notes of a meeting of people: the asking to begin and to sum up, and the pieces of sound, which
//! come over HTTP one by one so that a fallen network costs none of them.

use std::sync::Arc;

use anarchy_core::{CoreError, Who};
use anarchy_store::MeetingId;
use axum::{
    Extension,
    body::{Body, to_bytes},
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};

use crate::{
    App,
    attachments::refuse,
    session::Session,
    wire::{NotingCommand, Payload},
};

/// A minute of the sound the page records, and its header.
const LARGEST_PIECE: usize = 2 * 1024 * 1024;

impl Session {
    pub(crate) async fn noting(
        &self,
        command: NotingCommand,
    ) -> Result<Option<Payload>, CoreError> {
        let core = &self.app.core;
        let by = self.who.person.clone();
        Ok(Some(match command {
            NotingCommand::Start {
                conversation_id,
                title,
            } => Payload::NotingId(core.start_noting(conversation_id, title, by).await?),
            NotingCommand::Finish { id, today } => {
                Payload::Noted(core.finish_noting(id, &today, by).await?)
            }
        }))
    }
}

/// One piece of what is noted, heard before it is answered. What can never be heard is refused as
/// such, so that the device does not send it for ever.
pub(crate) async fn piece(
    State(app): State<Arc<App>>,
    Extension(who): Extension<Who>,
    Path((id, number)): Path<(MeetingId, u32)>,
    body: Body,
) -> Response {
    let Ok(sound) = to_bytes(body, LARGEST_PIECE).await else {
        return StatusCode::PAYLOAD_TOO_LARGE.into_response();
    };
    match app
        .core
        .note_piece(id, number, sound.into(), who.person)
        .await
    {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(CoreError::Invalid(_)) => StatusCode::UNPROCESSABLE_ENTITY.into_response(),
        Err(error) => refuse(&error),
    }
}
